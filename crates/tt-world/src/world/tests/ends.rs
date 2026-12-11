use tt_maths::length;

use super::shots::{pack_of, record, shot_at, two_tanks};
use super::wreck::drawn;
use super::*;
use crate::effect::{Effect, EffectFlags, EffectNumber, Sort};
use crate::sound::Sample;
use crate::world::turned_about_y;

/// The effects projectile `n` leaves as it ends in the air over the first tank, with the
/// world and the random numbers as they stood before.
fn ended(pack: &Pack, n: u8, change: impl Fn(&mut World, usize)) -> (World, Random, usize) {
    let mut world = two_tanks(pack, 3);
    let shot = shot_at(&mut world, pack, n, UP);
    change(&mut world, shot);
    let before = world.sim.random.clone();
    world.end_by_number(shot, record(&world, shot), &pack.tables());
    (world, before, shot)
}

fn effects(world: &World) -> Vec<Effect> {
    since_set_up(world)
        .into_iter()
        .map(|(_, effect)| *effect)
        .collect()
}

fn of_model(world: &World, model: u16) -> Vec<Effect> {
    let all = effects(world).into_iter();
    all.filter(|effect| effect.model == model).collect()
}

fn last_sound(world: &World) -> Option<Sample> {
    world.sounds().last().map(|sound| sound.sample)
}

#[test]
fn a_mine_ends_in_a_ring_of_sixteen_explosions_one_step_short_of_even() {
    let pack = Pack::round(&[]);
    let (world, before, _) = ended(&pack, 49, |_, _| {});
    assert_eq!(world.sim.random, before, "the ring takes no random number");
    let ring = effects(&world);
    assert_eq!(ring.len(), 16);
    let mut thrown: Vec<[i32; 3]> = ring.iter().map(|effect| effect.velocity).collect();
    let mut expected: Vec<[i32; 3]> = (0..16_i16)
        .map(|place| {
            let angle = if place == 0 { 0 } else { 256 * place - 1 };
            let (x, z) = turned_about_y((0, 52_416), angle, &pack.trig);
            [x, 32_768, z]
        })
        .collect();
    thrown.sort_unstable();
    expected.sort_unstable();
    assert_eq!(thrown, expected);
    for effect in &ring {
        assert_eq!(effect.position(), UP);
        assert!(effect.flags.contains(EffectFlags::GROUND_TEST));
        assert!(!effect.flags.contains(EffectFlags::NO_GRAVITY));
    }
    assert_eq!(last_sound(&world), Some(Sample::EXPLODE_SOFT));
    let shake = world.shakes().running();
    assert_eq!(shake.len(), 1);
    assert_eq!((shake[0].x, shake[0].z), (UP[0] / ONE, UP[2] / ONE));
}

#[test]
fn the_pieces_of_four_shots_take_the_random_numbers_of_their_routines() {
    let pack = pack_of(|n| (ONE, if n == 27 { 2 * ONE } else { 0 }, [0; 7]));

    let (world, before, shot) = ended(&pack, 1, |_, _| {});
    assert_eq!(world.sim.random, drawn(before, 3 * 4));
    let pieces = of_model(&world, 54);
    assert_eq!(pieces.len(), 3);
    let thrown = EffectFlags::UNUSED_0 | EffectFlags::GROUND_TEST;
    let kept = EffectFlags::NO_GRAVITY | EffectFlags::NO_DRAG | EffectFlags::ENDS_ON_LANDING;
    for piece in &pieces {
        assert!(piece.flags.contains(thrown) && !piece.flags.intersects(kept));
        let speed = length(piece.velocity);
        assert!(
            piece.velocity[1] == 0 && (6_400..=13_312).contains(&speed),
            "{speed}"
        );
        assert!(matches!(piece.sort, Sort::Model(model) if (15..=20).contains(&model.life)));
    }
    let turn = world.objects()[shot].turn();
    assert_eq!(
        (turn.x, turn.z),
        (0, 0),
        "the projectile itself is turned for each piece"
    );
    assert_eq!(last_sound(&world), Some(Sample::ROCK_CRASH));

    let (world, before, _) = ended(&pack, 13, |_, _| {});
    assert_eq!(world.sim.random, drawn(before, 3 * 6));
    assert_eq!(effects(&world).len(), 4);
    assert_eq!(last_sound(&world), Some(Sample::EXPLODE_LOUD_2));
    assert_eq!(world.shakes().running().len(), 1);

    let (world, before, _) = ended(&pack, 27, |world, shot| world.sim.objects[shot].aloft = true);
    assert_eq!(
        world.sim.random,
        drawn(before, 5),
        "in the air it leaves no scorch mark"
    );
    let mut thrown: Vec<[i32; 3]> = of_model(&world, 328).iter().map(|piece| piece.velocity).collect();
    let mut expected: Vec<[i32; 3]> = [0, 819, 1_638, 2_457, 3_276]
        .map(|angle| {
            let (x, z) = turned_about_y((0, ONE / 4), angle, &pack.trig);
            [x, 0, z]
        })
        .to_vec();
    thrown.sort_unstable();
    expected.sort_unstable();
    assert_eq!(
        thrown, expected,
        "an eighth of the blast radius a step, a fifth of a turn apart"
    );
    assert_eq!(last_sound(&world), Some(Sample::EXPLODE_LOUD_1));
    let (world, before, _) = ended(&pack, 27, |world, shot| world.sim.objects[shot].aloft = false);
    assert_eq!(
        world.sim.random,
        drawn(before, 2 + 5),
        "on the ground a scorch mark comes first"
    );

    let (world, before, _) = ended(&pack, 53, |_, _| {});
    assert_eq!(world.sim.random, drawn(before, 8 * 6));
    let pieces = of_model(&world, 574);
    assert_eq!(pieces.len(), 8);
    assert!(
        pieces
            .iter()
            .all(|piece| piece.velocity[1] == 0 && piece.drawing == 16_393)
    );
    assert_eq!(last_sound(&world), Some(Sample::EXPLOSION));
}

#[test]
fn an_incendiary_cannon_shot_breaks_into_eight_fragments_unless_its_value_at_13_is_0() {
    let pack = Pack::round(&[]);
    let thirties = |world: &World| {
        let all = world.objects().iter().filter(|object| !object.is_gone());
        all.filter_map(|object| match object.kind() {
            Kind::Shot(shot) if shot.number.get() == 30 => {
                assert_eq!(
                    object.added_flags().bits(),
                    24_584,
                    "drawn as its maker leaves it"
                );
                Some((shot, object.velocity()[1].0))
            }
            _ => None,
        })
        .collect::<Vec<_>>()
    };
    let (world, before, _) = ended(&pack, 29, |_, _| {});
    assert_eq!(world.sim.random, before);
    assert_eq!(thirties(&world).len(), 0);
    assert_eq!(effects(&world).len(), 1);

    let (world, before, shot) = ended(&pack, 29, |world, shot| {
        world.change_shot(shot, |shot| shot.extra = 8);
        world.sim.objects[shot].velocity = [ONE, -ONE / 2, 0].map(Fixed);
    });
    assert_eq!(world.sim.random, drawn(before, 8 * 2));
    let made = thirties(&world);
    assert_eq!(made.len(), 8);
    for (piece, rise) in &made {
        assert!(piece.timed && piece.steps_left == 40 && piece.extra == 0);
        assert_eq!(piece.thrower, record(&world, shot).thrower);
        assert_eq!(*rise, -ONE / 2, "the y velocity is the 29's as it is");
    }
    assert_eq!(last_sound(&world), Some(Sample::FLAMETHROWER_FIRES));
}

#[test]
fn the_ends_of_a_flame_and_a_hidden_mine_and_the_plain_ones() {
    let pack = Pack::round(&[]);
    let (world, before, _) = ended(&pack, 4, |_, _| {});
    assert_eq!(world.sim.random, drawn(before, 6 * 6));
    let hazes = effects(&world);
    assert_eq!(hazes.len(), 6);
    assert!(hazes.iter().all(|haze| (0..=8_191).contains(&haze.velocity[1])));

    let (world, before, _) = ended(&pack, 50, |world, shot| world.sim.objects[shot].aloft = true);
    assert_eq!(world.sim.random, before);
    let mut thrown: Vec<[i32; 3]> = effects(&world).iter().map(|effect| effect.velocity).collect();
    let mut expected: Vec<[i32; 3]> = (0..7_i16)
        .map(|place| {
            let (x, z) = turned_about_y((0, 32_768), 580 * place, &pack.trig);
            [x, 52_428, z]
        })
        .collect();
    thrown.sort_unstable();
    expected.sort_unstable();
    assert_eq!(thrown, expected);
    assert!(
        world.shakes().running().is_empty(),
        "the shake is for one on the ground"
    );
    let (world, before, _) = ended(&pack, 50, |world, shot| world.sim.objects[shot].aloft = false);
    assert_eq!(world.sim.random, drawn(before, 2));
    assert_eq!(world.shakes().running().len(), 1);

    for (n, made, sample) in [
        (3, 2, Some(Sample::BURN)),
        (8, 1, None),
        (16, 1, Some(Sample::BALLISTA_SHOT_END)),
        (30, 1, Some(Sample::BURN)),
        (31, 1, Some(Sample::HEAP_SHOT_END)),
        (41, 2, Some(Sample::EXPLODE_SOFT)),
        (47, 1, Some(Sample::EXPLODE_LOUD_2)),
        (57, 1, Some(Sample::EXPLODE_SOFT)),
        (58, 0, None),
    ] {
        let (world, before, _) = ended(&pack, n, |_, _| {});
        assert_eq!(world.sim.random, before, "projectile {n}");
        assert_eq!(effects(&world).len(), made, "projectile {n}");
        assert_eq!(last_sound(&world), sample, "projectile {n}");
    }
}

#[test]
fn the_shots_of_the_two_catapults_break_into_pieces_that_shrink_and_tumble() {
    let pack = pack_of(|n| (ONE, if n == 17 { 196_608 } else { 0 }, [0; 7]));
    let flown = [4 * 16_384, -8 * 16_384, 0];
    let (world, before, _) = ended(&pack, 2, |world, shot| {
        world.sim.objects[shot].velocity = flown.map(Fixed);
    });
    assert_eq!(world.sim.random, drawn(before, 5 * 5));
    let pieces = of_model(&world, 55);
    assert_eq!((pieces.len(), effects(&world).len()), (5, 7));
    let thrown = EffectFlags::UNUSED_0 | EffectFlags::GROUND_TEST;
    for piece in &pieces {
        let [x, y, z] = piece.velocity;
        assert!(
            (0..32_768).contains(&x),
            "a quarter of its x velocity is added: {x}"
        );
        assert!(
            (16_384..49_152).contains(&y),
            "and of its y velocity taken off: {y}"
        );
        assert!((-16_384..16_384).contains(&z), "{z}");
        assert_eq!(piece.flags, thrown);
        let Sort::Model(model) = piece.sort else {
            panic!("a model");
        };
        let grows = model.growth.unwrap();
        assert_eq!(grows.rate, 62_259);
        let turned = grows.matrix.rows()[0][1] != 0;
        assert_eq!(turned, x != 0, "the speed along x turns it about z each step");
    }
    assert_eq!(last_sound(&world), Some(Sample::ROCK_CRASH));

    let (world, before, _) = ended(&pack, 17, |_, _| {});
    assert_eq!(world.sim.random, before, "the seven take no random number");
    let mut thrown: Vec<[i32; 3]> = of_model(&world, 196).iter().map(|piece| piece.velocity).collect();
    let mut expected: Vec<[i32; 3]> = [0, 580, 1_160, 1_752, 2_332, 2_924, 3_504]
        .map(|angle| {
            let (x, z) = turned_about_y((0, 24_576), angle, &pack.trig);
            [x, 0, z]
        })
        .to_vec();
    thrown.sort_unstable();
    expected.sort_unstable();
    assert_eq!(thrown, expected, "an eighth of the blast radius a step");
    for piece in of_model(&world, 196) {
        assert_eq!(piece.flags, EffectFlags::NO_GRAVITY | EffectFlags::NO_DRAG);
        assert!(matches!(piece.sort, Sort::Model(model) if model.life == 8 && model.growth.is_some()));
    }
    assert_eq!(last_sound(&world), Some(Sample::EXPLODE_LOUD_1));
    assert_eq!(world.shakes().running().len(), 1);
}

#[test]
fn a_lightning_rod_shot_ends_in_a_bolt_from_the_front_of_its_thrower() {
    let pack = Pack::round(&[]);
    let (world, before, _) = ended(&pack, 22, |_, _| {});
    let thrower = &world.objects()[super::weapons::WEAPON];
    let front = thrower.model_bounds().highest[2].0;
    let muzzle = thrower
        .world
        .rows()
        .map(|[_, _, forward, at]| at + tt_maths::float_term(forward, front));
    let crate::shot::Stretch([first, second, _]) = world.bolts()[0];
    assert_eq!((first, second), (muzzle, muzzle));
    assert!(world.bolts().len() >= 8);
    assert_ne!(world.sim.random, before);
    let made = effects(&world);
    assert_eq!(made.len(), 2, "smoke where it ends and a spark at the muzzle");
    assert!(made.iter().any(|effect| effect.position() == muzzle));

    let (world, before, _) = ended(&pack, 22, |world, shot| {
        world.change_shot(shot, |shot| shot.thrower = None);
    });
    assert_eq!((&world.sim.random, world.bolts().len()), (&before, 0));
    assert_eq!(effects(&world).len(), 1);
}

#[test]
fn a_blast_cannon_shot_throws_36_flames_that_each_leave_an_explosion_and_a_scorch_mark_where_they_land() {
    let pack = Pack::round(&[]);
    let (mut world, before, _) = ended(&pack, 37, |_, _| {});
    assert_eq!(world.sim.random, drawn(before, 36));
    let flames = of_model(&world, 978);
    assert_eq!(flames.len(), 36);
    for flame in &flames {
        let out: Vec<i32> = (0..3).map(|axis| flame.position()[axis] - UP[axis]).collect();
        let far = length([out[0], out[1], out[2]]);
        assert!((ONE - 512..=ONE + 512).contains(&far), "a map point out: {far}");
        assert_eq!(flame.velocity[1], out[1], "thrown outward, x and z at half speed");
        assert!((flame.velocity[0] * 2 - out[0]).abs() <= 1);
        assert_eq!(
            flame.flags,
            EffectFlags::UNUSED_0 | EffectFlags::GROUND_TEST | EffectFlags::ENDS_ON_LANDING
        );
        assert!(flame.no_shadow && flame.drawing == 24_585);
        assert!(
            matches!(flame.sort, Sort::Model(model) if model.fade == -3 && (20..40).contains(&model.life))
        );
    }
    assert_eq!(last_sound(&world), Some(Sample::EXPLODE_LOUD_2));

    let (number, _) = world
        .effects()
        .iter()
        .find(|(_, effect)| effect.model == 978)
        .unwrap();
    let below = [NEAR_CORNER[0], -ONE, NEAR_CORNER[2]];
    world.change_effect(number, |effect| effect.place(below));
    let (before, count) = (world.sim.random.clone(), effects(&world).len());
    world.step_effects(&pack.tables());
    assert_eq!(
        world.sim.random,
        drawn(before, 2),
        "the mark's life and its model"
    );
    assert_eq!(
        effects(&world).len(),
        count + 1,
        "the flame is gone and an explosion and a mark are there"
    );
    assert_eq!(of_model(&world, 978).len(), 35);
    let marks: Vec<u16> = [896, 897]
        .into_iter()
        .flat_map(|model| of_model(&world, model))
        .map(|mark| mark.drawing)
        .collect();
    assert_eq!(marks, [32_777], "the mark an effect leaves is drawn darkened");
}

#[test]
fn a_rubber_dart_gives_the_part_it_stuck_to_its_box_back() {
    let pack = Pack::round(&[]);
    let part = super::weapons::PER_TANK + 1;
    let (world, before, _) = ended(&pack, 46, |_, _| {});
    assert_eq!((&world.sim.random, effects(&world).len()), (&before, 1));
    assert_eq!(last_sound(&world), Some(Sample::EXPLODE_LOUD_1));

    let saved = Bounds {
        lowest: [-7, -8, -9].map(Fixed),
        highest: [7, 8, 9].map(Fixed),
    };
    let (world, _, _) = ended(&pack, 46, |world, shot| {
        let number = ObjectNumber::new(part).unwrap();
        world.change_shot(shot, |shot| shot.stuck = Some((number, saved)));
    });
    assert_eq!(world.objects()[part].bounds(), saved);
    assert_eq!(world.objects()[part].reaches(), Reaches::of(&saved));
}

#[test]
fn a_hunter_killer_that_did_not_come_home_ends_in_explosions_thrown_on_its_way() {
    let pack = Pack::round(&[]);
    let flown = [ONE, 0, -ONE];
    let (world, before, _) = ended(&pack, 55, |world, shot| {
        world.sim.objects[shot].velocity = flown.map(Fixed);
    });
    assert_eq!(world.sim.random, drawn(before, 4 * 3));
    let made = effects(&world);
    assert_eq!(made.len(), 5);
    let thrown = made.iter().filter(|effect| effect.velocity != [0; 3]);
    for effect in thrown.clone() {
        for axis in 0..3 {
            let off = effect.velocity[axis] - flown[axis];
            assert!((-6_553..6_554).contains(&off), "{off}");
        }
        assert!(effect.flags.contains(EffectFlags::GROUND_TEST));
        assert!(
            !effect
                .flags
                .intersects(EffectFlags::NO_GRAVITY | EffectFlags::NO_DRAG)
        );
    }
    assert_eq!(thrown.count(), 4);
    assert_eq!(last_sound(&world), Some(Sample::EXPLODE_LOUD_1));
}

#[test]
fn the_wide_scorch_mark_of_a_turret_main_shot_gives_off_a_flame_a_step() {
    let pack = Pack::round(&[]);
    let (mut world, before, _) = ended(&pack, 59, |world, shot| world.sim.objects[shot].aloft = false);
    assert_eq!(world.sim.random, drawn(before, 4));
    let marks: Vec<Effect> = effects(&world)
        .into_iter()
        .filter(|effect| effect.each_step == Some(crate::effect::Routine::Flames))
        .collect();
    let [mark] = marks[..] else {
        panic!("one mark with the routine");
    };
    assert!(
        effects(&world)
            .iter()
            .any(|effect| effect.no_shadow && matches!(effect.sort, Sort::Explosion(_)))
    );
    let (before, count) = (world.sim.random.clone(), effects(&world).len());
    world.step_effects(&pack.tables());
    assert_eq!(world.sim.random, drawn(before, 4));
    let made = effects(&world);
    assert!(made.len() <= count + 1);
    let flame = made
        .iter()
        .find(|effect| effect.picture.is_some_and(|picture| picture.number == 54))
        .expect("a flame");
    assert!(flame.no_shadow && flame.shade_row == 1);
    assert!((0..32_768).contains(&flame.velocity[1]) && flame.velocity[0] == 0);
    assert!((flame.position()[0] - mark.position()[0]).abs() <= ONE + flame.velocity[0].abs());
}

#[test]
fn a_bomb_laid_by_the_level_has_two_models_that_follow_it_until_it_ends() {
    let pack = Pack::round(&[]);
    let at = [3 * ONE, 2 * ONE, 3 * ONE];
    let laid = placed(Flags::NEW.bits(), at, [1, b'3']);
    let mut world = world_of(
        map(|_, _| 2),
        &[(Array::LaidShots, &[&laid])],
        &[player(2), player(2)],
        &pack,
    )
    .unwrap();
    let shot = record(&world, 0);
    let [Some(first), Some(second)] = shot.followers else {
        panic!("two effects");
    };
    let effect = |world: &World, number: EffectNumber| *world.effects().get(number).unwrap();
    for (number, model) in [(first, 685), (second, 891)] {
        let follower = effect(&world, number);
        assert_eq!(follower.model, model);
        assert!(follower.flags.contains(EffectFlags::KEPT_OUT_OF_VIEW));
        assert!(
            matches!(follower.sort, Sort::Model(model) if model.follows == ObjectNumber::new(0) && model.life == 65_535)
        );
    }
    assert_eq!(
        effect(&world, second).picture.map(|picture| picture.number),
        Some(67)
    );
    assert!(matches!(
        effect(&world, second).sort,
        Sort::Model(model) if model.growth.is_some_and(|growth| {
            growth.rate == 0 && growth.matrix.translation() == [0, ONE, 0]
        })
    ));
    assert_eq!(
        (world.objects()[0].strength(), world.objects()[0].armour().class),
        (1_024, 0)
    );

    world.step_effects(&pack.tables());
    assert_eq!(
        effect(&world, first).position(),
        at,
        "each takes the projectile's matrix"
    );
    assert_eq!(effect(&world, second).position(), [at[0], at[1] + ONE, at[2]]);
    world.sim.objects[0].aloft = true;
    world.end_by_number(0, shot, &pack.tables());
    world.step_effects(&pack.tables());
    assert!(world.effects().get(first).is_none() && world.effects().get(second).is_none());
}
