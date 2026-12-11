use tt_maths::length;

use super::shots::{pack_of, record, shot_at, step, two_tanks};
use super::weapons::{PER_TANK, TANK};
use super::wreck::drawn;
use super::*;
use crate::effect::{Effect, EffectFlags};
use crate::object::Fire;
use crate::sound::Sample;
use crate::weapon::Target;

const SPARK_MODEL: u16 = 725;

fn sparks(world: &World) -> Vec<Effect> {
    let all = since_set_up(world).into_iter();
    all.filter(|(_, effect)| effect.model == SPARK_MODEL)
        .map(|(_, effect)| *effect)
        .collect()
}

/// Projectile `n` in the air over the first tank with `velocity`, its count stopped.
fn flying(world: &mut World, pack: &Pack, n: u8, velocity: [i32; 3]) -> usize {
    let shot = shot_at(world, pack, n, UP);
    world.sim.objects[shot].velocity = velocity.map(Fixed);
    world.change_shot(shot, |shot| shot.timed = false);
    shot
}

#[test]
fn a_homing_rock_homes_in_on_its_target_and_ends_without_one() {
    let pack = Pack::round(&[]);
    let mut world = two_tanks(&pack, 3);
    let shot = flying(&mut world, &pack, 7, [0; 3]);
    let target = [UP[0] + ONE, UP[1] + ONE, UP[2] - ONE].map(Fixed);
    world.change_shot(shot, |shot| shot.target = Target::Place(target));
    step(&mut world, &pack, shot);
    assert_eq!(velocity(&world, shot), [4_096, 4_096, -4_096]);
    world.sim.objects[shot].aloft = false;
    step(&mut world, &pack, shot);
    assert_eq!(
        velocity(&world, shot),
        [8_192, 8_192 + 32_768, -8_192],
        "on the ground below its target it climbs by 32,768 more"
    );
    let nothing = ObjectNumber::new(400).unwrap();
    world.change_shot(shot, |shot| shot.target = Target::Object(nothing));
    step(&mut world, &pack, shot);
    assert!(world.objects()[shot].flags().contains(Flags::DESTROYED));
}

#[test]
fn the_catapult_shots_puff_and_light_themselves_and_a_ballista_shot_leaves_a_copy_as_it_falls() {
    let pack = Pack::round(&[]);
    let mut world = two_tanks(&pack, 3);
    let shot = flying(&mut world, &pack, 2, [0, -5_000, 0]);
    let puff = (0..40).find_map(|_| {
        step(&mut world, &pack, shot);
        since_set_up(&world).into_iter().map(|(_, effect)| *effect).next()
    });
    let puff = puff.expect("six steps in ten make one");
    assert_eq!(puff.velocity, [0, 5_000, 0], "it rises as fast as the shot falls");
    assert_eq!(puff.position(), UP);
    assert!(
        puff.flags
            .contains(EffectFlags::GROUND_TEST | EffectFlags::ENDS_ON_LANDING)
    );
    assert!(
        !puff
            .flags
            .intersects(EffectFlags::NO_GRAVITY | EffectFlags::NO_DRAG)
    );

    let mut world = two_tanks(&pack, 3);
    let shot = flying(&mut world, &pack, 16, [ONE / 4, 0, 0]);
    step(&mut world, &pack, shot);
    let copies: Vec<Effect> = since_set_up(&world)
        .into_iter()
        .map(|(_, effect)| *effect)
        .collect();
    let [copy] = copies[..] else {
        panic!("one copy a step: {copies:?}");
    };
    assert_eq!(
        Some(copy.model),
        world.objects()[shot].model().map(TypeNumber::get)
    );
    assert_eq!(copy.position(), [UP[0] + ONE / 4, UP[1], UP[2]], "a step ahead");
    assert_eq!(copy.drawing, 8_201);

    let mut world = two_tanks(&pack, 3);
    let shot = flying(&mut world, &pack, 17, [0, 100, 0]);
    step(&mut world, &pack, shot);
    assert!(
        !world.objects()[shot].flags().contains(Flags::BURNING),
        "not while it rises"
    );
    world.sim.objects[shot].velocity[1] = Fixed(-100);
    step(&mut world, &pack, shot);
    let object = &world.objects()[shot];
    assert!(object.flags().contains(Flags::BURNING) && !object.flags().contains(Flags::FIREPROOF));
    let fire = Fire {
        amount: 0,
        hits: 2,
        between: 40,
        wait: 40,
    };
    assert_eq!(object.fire, fire);
}

#[test]
fn the_sparks_of_four_shots_take_the_random_numbers_of_their_routines() {
    let pack = Pack::round(&[]);
    let thrown = |n: u8| {
        let mut world = two_tanks(&pack, 3);
        let shot = flying(&mut world, &pack, n, [ONE, 0, 0]);
        let before = world.sim.random.clone();
        step(&mut world, &pack, shot);
        (world, before)
    };

    let (world, before) = thrown(36);
    assert_eq!(world.sim.random, drawn(before, 12 + 12 * 3));
    let made = sparks(&world);
    assert_eq!(made.len(), 24);
    let ring: Vec<&Effect> = made.iter().filter(|spark| spark.shade_row == 1).collect();
    assert_eq!(ring.len(), 12);
    assert!(
        ring.iter()
            .all(|spark| !spark.flags.contains(EffectFlags::NO_DRAG))
    );
    let first = ring.iter().find(|spark| spark.velocity == [13_107 >> 3, 0, 0]);
    let first = first.expect("the first is an eighth of its place on the ring");
    assert_eq!(first.position(), [UP[0] + 13_107, UP[1], UP[2]]);
    let fourth = ring.iter().find(|spark| spark.velocity == [2, 1_638, 0]);
    let fourth = fourth.expect("the fourth is 1,023 round, just short of a quarter turn");
    assert_eq!(
        fourth.position(),
        [UP[0] + 3 * (ONE / 12) + 20, UP[1] + 13_107, UP[2]],
        "at the fourth of twelve points along the step"
    );

    let (world, before) = thrown(45);
    assert_eq!(world.sim.random, drawn(before, 16 + 16 + 16 * 3));
    let made = sparks(&world);
    assert_eq!(made.iter().filter(|spark| spark.shade_row == 3).count(), 16);
    assert_eq!(made.iter().filter(|spark| spark.shade_row == 5).count(), 16);

    let (world, before) = thrown(53);
    assert_eq!(world.sim.random, drawn(before, 16 + 16 * 4));
    let made = sparks(&world);
    assert_eq!(made.len(), 16);
    assert!(
        made.iter()
            .all(|spark| matches!(spark.shade_row, 3 | 5) && spark.velocity == [0; 3])
    );

    let (world, before) = thrown(59);
    assert_eq!(world.sim.random, drawn(before, 16 + 16 * 3));
    let made = sparks(&world);
    assert_eq!(made.len(), 16);
    let line = UP[0] + ONE - 6_553..=UP[0] + ONE + 15 * (ONE / 16) + 6_553;
    for spark in &made {
        let speed = length(spark.velocity);
        assert!(
            (5_000..=8_500).contains(&speed),
            "drawn in at about 6,553 a step: {speed}"
        );
        assert!(line.contains(&spark.position()[0]), "along the next step's path");
        assert!(!spark.flags.contains(EffectFlags::NO_DRAG) && spark.shade_row == 2);
    }
}

#[test]
fn a_ripple_rocket_speeds_up_along_its_nose_and_shows_a_flame_behind() {
    let pack = Pack::round(&[]);
    let mut world = two_tanks(&pack, 3);
    let shot = flying(&mut world, &pack, 41, [0; 3]);
    step(&mut world, &pack, shot);
    assert_eq!(
        velocity(&world, shot),
        [0, 0, 3_276],
        "about a twentieth of the nose"
    );
    let flames: Vec<Effect> = since_set_up(&world)
        .into_iter()
        .map(|(_, effect)| *effect)
        .collect();
    let [flame] = flames[..] else {
        panic!("one flame a step: {flames:?}");
    };
    let back = world.objects()[shot].model_bounds.lowest[2].0;
    assert_eq!((flame.model, flame.drawing), (978, 16_393));
    assert_eq!(
        flame.position(),
        [UP[0], UP[1] + 7_864, UP[2] + back + 3_276 + 4_587]
    );
    world.sim.objects[shot].velocity = [0, 0, ONE].map(Fixed);
    step(&mut world, &pack, shot);
    assert_eq!(
        velocity(&world, shot),
        [0, 0, ONE],
        "at a map point a step it gains nothing"
    );
}

#[test]
fn a_rubber_dart_blinks_through_its_last_20_steps() {
    let pack = Pack::round(&[]);
    let mut world = two_tanks(&pack, 3);
    let shot = shot_at(&mut world, &pack, 46, UP);
    world.sim.objects[shot].velocity = [ONE / 2, 0, 0].map(Fixed);
    world.change_shot(shot, |shot| shot.steps_left = 21);
    step(&mut world, &pack, shot);
    assert_eq!(world.objects()[shot].shade_row(), None, "20 steps are left");
    step(&mut world, &pack, shot);
    assert_eq!(world.objects()[shot].shade_row(), Some(2), "19, an odd count");
    step(&mut world, &pack, shot);
    assert_eq!(world.objects()[shot].shade_row(), Some(0));
    assert_eq!(
        world.objects()[shot].turn().y,
        1_024,
        "pointed along its velocity"
    );
}

#[test]
fn a_mine_starts_its_count_when_a_tank_is_within_its_blast_radius() {
    let pack = pack_of(|n| (ONE, if n == 49 { 2 * ONE } else { 0 }, [0; 7]));
    let mut world = two_tanks(&pack, 3);
    let [x, y, z] = world.objects()[TANK].world.translation();
    let shot = shot_at(&mut world, &pack, 49, [x - 9 * ONE / 4, y, z]);
    world.change_shot(shot, |shot| shot.timed = false);
    step(&mut world, &pack, shot);
    assert!(
        !record(&world, shot).timed,
        "2.25 map points off is within 1.25 radii only"
    );
    let nearer = Pose {
        position: [x - 3 * ONE / 2, y, z].map(Fixed),
        ..world.objects()[shot].pose
    };
    world.place(shot, nearer, &pack.trig);
    step(&mut world, &pack, shot);
    let armed = record(&world, shot);
    assert!(armed.timed && armed.steps_left == 20);
    assert_eq!(
        world.sounds().last().map(|sound| sound.sample),
        Some(Sample::PART_FITTED)
    );
    step(&mut world, &pack, shot);
    assert_eq!(record(&world, shot).steps_left, 19, "and then only counts");
}

#[test]
fn a_roton_shot_flies_at_its_target_and_a_turret_side_shot_runs_at_the_keyboard_players_tank() {
    let speed = ONE / 2;
    let pack = pack_of(|n| (if n == 57 || n == 60 { speed } else { ONE }, 0, [0; 7]));
    let mut world = two_tanks(&pack, 3);
    let shot = flying(&mut world, &pack, 57, [0; 3]);
    let target = [UP[0], UP[1], UP[2] + 4 * ONE].map(Fixed);
    world.change_shot(shot, |shot| shot.target = Target::Place(target));
    let turned = world.objects()[shot].turn().y;
    step(&mut world, &pack, shot);
    assert_eq!(velocity(&world, shot), [0, 0, speed]);
    let turn = world.objects()[shot].turn();
    assert_eq!(
        (turn.x, turn.y.wrapping_sub(turned), turn.z),
        (91, 193, 0),
        "8 degrees for half a map point a step along z"
    );

    let mut world = two_tanks(&pack, 3);
    let [x, y, z] = world.objects()[TANK].world.translation();
    let shot = shot_at(&mut world, &pack, 60, [x + 2 * ONE, y, z]);
    world.change_shot(shot, |shot| shot.timed = false);
    world.sim.objects[shot].aloft = true;
    step(&mut world, &pack, shot);
    assert_eq!(velocity(&world, shot), [0; 3], "nothing while it is in the air");
    world.sim.objects[shot].aloft = false;
    step(&mut world, &pack, shot);
    assert_eq!(velocity(&world, shot), [-speed, 0, 0]);
    assert!(!world.objects()[shot].flags().contains(Flags::DESTROYED));
    for tank in [TANK, PER_TANK] {
        world.sim.objects[tank].owner = Some(Player::new(1));
    }
    step(&mut world, &pack, shot);
    assert!(
        world.objects()[shot].flags().contains(Flags::DESTROYED),
        "with no tank of the keyboard player's within 12 map points it ends"
    );
}
