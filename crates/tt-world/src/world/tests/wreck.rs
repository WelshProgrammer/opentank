use tt_formats::era::EraNumber;
use tt_formats::liquid::Liquid;

use super::liquids::{DRY, IN_POOL, wheels_in};
use super::machine::{Made, X, Z};
use super::pull::{LOOSE, tanks_under_a_magnet};
use super::ring::flock;
use super::*;
use crate::animation::{self, shared};
use crate::effect::Sort;
use crate::liquid::record::Hit;
use crate::machine::SheepState;
use crate::shake::Shake;
use crate::sound::{Bank, Sample, Sound};

/// The objects of [`tanks_under_a_magnet`] after the crane's four numbers: each tank before
/// its wheels, engine and radar.
const TANK: usize = 4;
const WHEELS: usize = 5;
const ENGINE: usize = 6;
const RADAR: usize = 7;
const SECOND_TANK: usize = 8;

/// The samples of bank 4 the last step, or what a test has run since, started.
fn samples(world: &World) -> Vec<u8> {
    assert!(
        world
            .sounds()
            .iter()
            .all(|sound| sound.sample.bank == Bank::SHARED)
    );
    world.sounds().iter().map(|sound| sound.sample.number).collect()
}

/// `random` after `draws` more numbers.
pub(super) fn drawn(mut random: Random, draws: usize) -> Random {
    for _ in 0..draws {
        random.draw();
    }
    random
}

fn y_velocity(world: &World, index: usize) -> i32 {
    world.objects()[index].velocity()[1].0
}

#[test]
fn a_destroyed_part_sounds_by_the_map_point_under_it() {
    let pack = Pack::new(&[]);
    let cases = [
        (Liquid::Water, DRY, vec![31]),
        (Liquid::Quicksand, IN_POOL, vec![19]),
        (Liquid::Water, IN_POOL, vec![]),
    ];
    for (liquid, place, expected) in cases {
        let mut world = wheels_in(liquid, LOOSE, &[place], &pack);
        let random = world.sim.random.clone();
        world.wreck(0, &pack.trig);
        assert_eq!(samples(&world), expected, "{liquid:?}");
        assert!(world.objects()[0].flags().contains(Flags::DESTROYED));
        assert_eq!(world.sim.random, random, "a loose part throws no piece off");
        world.wreck(0, &pack.trig);
        assert_eq!(
            samples(&world),
            expected,
            "nothing happens to what is destroyed already"
        );
        world.step(&pack.tables());
        assert!(world.objects()[0].is_gone());
    }
    let mut world = wheels_in(Liquid::Water, LOOSE, &[DRY], &pack);
    world.wreck(0, &pack.trig);
    let [x, _, z] = DRY.map(Fixed);
    let heard = Sound {
        sample: Sample::EXPLODE_LOUD_1,
        at: (x, z),
        impact: None,
    };
    assert_eq!(world.sounds(), [heard]);
    world.step(&pack.tables());
    assert_eq!(
        world.sounds(),
        [heard],
        "a sample started between two steps is kept for the next"
    );
    world.step(&pack.tables());
    assert_eq!(
        world.sounds(),
        [],
        "and a step starts without the samples of the step before"
    );
}

#[test]
fn a_part_destroyed_on_a_tank_pushes_the_others_apart_and_leaves_when_the_step_ends() {
    let places = [[2 * ONE, REST, 3 * ONE], [5 * ONE, REST, 5 * ONE]];
    let (pack, mut world) = tanks_under_a_magnet(&places, &[1, 0]);
    let (theirs, ours) = (
        ObjectNumber::new(TANK).unwrap(),
        ObjectNumber::new(SECOND_TANK).unwrap(),
    );
    let random = world.sim.random.clone();

    world.wreck(ENGINE, &pack.trig);
    assert_eq!(
        [WHEELS, ENGINE, RADAR].map(|part| y_velocity(&world, part)),
        [0, ONE / 2, ONE],
        "the part below is pushed down and the part above up, from the half a point a step up \
         each part gained as it was put on"
    );
    assert!(!world.driver(theirs).unwrap().part_lost);
    assert_eq!(world.sim.random, drawn(random.clone(), 9), "the piece thrown off");
    assert_eq!(
        world.score(),
        500,
        "a part of another player's tank of rank 0: 500 times 1"
    );
    let pop_up = *world.pop_ups().next().unwrap();
    let [x, _, z] = world.objects()[ENGINE].world.translation().map(Fixed);
    assert_eq!(
        (pop_up.explosion, pop_up.frame, pop_up.at, pop_up.points),
        (crate::Explosion::Large, 0, (x, z), 500)
    );
    for _ in 0..8 {
        world.advance_pop_ups();
    }
    assert_eq!(world.pop_ups().next().map(|pop_up| pop_up.frame), Some(8));
    world.advance_pop_ups();
    assert_eq!(world.pop_ups().count(), 0, "freed before its ninth frame");

    world.wreck(SECOND_TANK + 3, &pack.trig);
    assert_eq!(
        [1, 2].map(|part| y_velocity(&world, SECOND_TANK + part)),
        [0, 0],
        "both below it, each down from its half a point up"
    );
    assert!(
        world.driver(ours).unwrap().part_lost,
        "a tank of the player at the keyboard"
    );
    assert_eq!(world.sim.random, drawn(random, 18));
    assert_eq!(samples(&world), [31, 31]);

    world.step(&pack.tables());
    assert!(world.objects()[ENGINE].is_gone());
    assert!(world.objects()[SECOND_TANK + 3].is_gone());
    let left: Vec<usize> = world.objects()[SECOND_TANK]
        .parts()
        .iter()
        .map(|part| part.index())
        .collect();
    assert_eq!(
        left,
        [SECOND_TANK + 1, SECOND_TANK + 2],
        "wheels and an engine are still a tank"
    );
    let broken = &world.objects()[TANK];
    assert!(broken.parts().is_empty(), "wheels and a radar are no tank");
    assert!(broken.flags().contains(Flags::DESTROYED));
    assert_eq!(world.objects()[WHEELS].parent(), None);
    assert_eq!(world.objects()[RADAR].parent(), None);
}

/// Boulder 0 as object 0 and a tank of wheels, an engine and a weapon as objects 1 to 4.
fn boulder_and_tank() -> (Pack, World) {
    let pack = tanks::tank_pack();
    let boulder = placed(8_192, [3 * ONE, 2 * ONE, 3 * ONE], [0, 0]);
    let parts = [
        tanks::tank_part(0, 0),
        tanks::tank_part(1, 0),
        tanks::tank_part(2, 1),
    ];
    let parts: Vec<&[u8]> = parts.iter().map(Vec::as_slice).collect();
    let tank = tanks::tank([3 * ONE, ONE, 3 * ONE], [0; 3], 3);
    let world = world_of(
        map(|_, _| 0),
        &[
            (Array::BouldersAndSheep, &[&boulder]),
            (Array::Cranes, &[]),
            (Array::Tanks, &[&tank]),
            (Array::TankParts, &parts),
        ],
        &[player(0)],
        &pack,
    )
    .unwrap();
    (pack, world)
}

#[test]
fn boulder_0_on_a_tank_hits_every_part_for_its_share_and_breaks() {
    let (pack, mut world) = boulder_and_tank();
    let random = world.sim.random.clone();
    world.hand_on([(0, 0), (1, 2)], &pack.tables());
    let strengths = [2, 3, 4].map(|part| world.objects()[part].strength());
    assert_eq!(strengths, [FULL_STRENGTH - FULL_STRENGTH / 3; 3]);

    let boulder = &world.objects()[0];
    assert_eq!(boulder.strength(), FULL_STRENGTH - 4_096);
    assert!(boulder.flags().contains(Flags::DESTROYED));
    let broken = Turn {
        order: TurnOrder::Zxy,
        x: 0,
        y: 284,
        z: 0,
    };
    assert_eq!(boulder.turn(), broken);
    let pieces = samples(&world);
    assert!((2..=5).contains(&pieces.len()), "{pieces:?}");
    assert!(pieces.iter().all(|sample| *sample == 36));
    assert_eq!(
        world.sim.random,
        drawn(random, 65 * 3 + 1 + 10 * pieces.len()),
        "65 effects for the 4,096, then one draw and ten for each piece"
    );
    let shake = Shake {
        strength: 16,
        x: 3,
        z: 3,
    };
    assert_eq!(world.shakes().running(), [shake]);
    assert_eq!(world.shakes().at(3, 19), 16);
    world.step(&pack.tables());
    assert_eq!(world.shakes().at(3, 19), 0, "a step weaker, and a point shorter");
    assert_eq!(world.shakes().at(3, 18), 15);
    assert!(world.objects()[0].is_gone());
}

#[test]
fn a_part_that_boulder_0_destroys_is_flattened() {
    let (pack, mut world) = boulder_and_tank();
    world.sim.objects[0].strength = 3 * 600;
    world.hand_on([(0, 0), (1, 2)], &pack.tables());
    for part in 2..=4 {
        let part = &world.objects()[part];
        assert_eq!(part.strength(), FULL_STRENGTH - 600);
        assert!(part.flags().contains(Flags::DESTROYED));
    }
    assert_eq!(samples(&world)[..3], [31; 3]);
    world.step(&pack.tables());
    world.step(&pack.tables());
    assert!(
        (0..=4).all(|index| world.objects()[index].is_gone()),
        "and the tank with them"
    );
}

#[test]
fn a_sheep_whose_strength_goes_below_0_waits_24_steps_and_dies_on_the_25th() {
    let pack = Pack::new(&[]);
    let sheep = placed(8_192, [3 * ONE, ONE, 3 * ONE], [0, 4]);
    let mut world = world_of(
        map(|_, _| 0),
        &[(Array::BouldersAndSheep, &[&sheep]), (Array::Cranes, &[])],
        &[],
        &pack,
    )
    .unwrap();
    let record = |world: &World| match world.objects()[0].kind() {
        Kind::Sheep(record) => record,
        other => panic!("a sheep, and it is {other:?}"),
    };
    world.hurt(0, Hit::of(0, 2_000), &pack.trig);
    assert_eq!((record(&world).dying, record(&world).count), (true, 24));
    assert_eq!(world.objects()[0].animation.number(), Some(shared::SHEEP_DIES));
    assert!(!world.objects()[0].flags().contains(Flags::DESTROYED));
    world.step(&pack.tables());
    world.hurt(0, Hit::of(0, 2_000), &pack.trig);
    assert_eq!(record(&world).count, 23, "a dying sheep is left to it");
    for _ in 1..23 {
        world.step(&pack.tables());
    }
    assert_eq!((record(&world).dying, record(&world).count), (true, 1));
    world.step(&pack.tables());
    assert_eq!((record(&world).dying, record(&world).count), (true, 0));
    assert!(
        !world.objects()[0].is_gone(),
        "the count is tested before it drops"
    );
    world.step(&pack.tables());
    assert!(!record(&world).dying);
    assert!(world.objects()[0].is_gone());
    assert_eq!(record(&world).state, SheepState::Hit, "from the hits");
    let left: Vec<_> = since_set_up(&world)
        .into_iter()
        .filter(|(_, effect)| effect.model == 975)
        .map(|(_, effect)| {
            (
                effect.picture.map(|picture| picture.number),
                effect.frame().is_some(),
            )
        })
        .collect();
    assert_eq!(
        left,
        [(Some(93), true)],
        "the model left starts picture animation 93"
    );
}

/// A part-o-matic with a sheep, object 0, on its ring.
fn machine_with_a_rider() -> Made {
    let mut made = flock(&[(2 * ONE, 0)]);
    made.touch(0, made.ring);
    assert_eq!(made.world.objects()[0].parent(), ObjectNumber::new(made.ring));
    made
}

#[test]
fn the_pieces_of_a_part_o_matic_share_the_least_strength_of_the_three() {
    let mut made = machine_with_a_rider();
    let pieces = [made.hopper, made.ring, made.funnel];
    let strengths = |made: &Made| pieces.map(|piece| made.world.objects()[piece].strength());
    made.world.sim.objects[made.ring].strength = 400;
    made.world.sim.objects[made.funnel].strength = 300;
    made.world.sim.objects[made.hopper].strength = 500;
    made.world.hurt(made.hopper, Hit::of(0, 50), &made.pack.trig);
    assert_eq!(
        strengths(&made),
        [300; 3],
        "the funnel's, which the hit left alone"
    );
    made.world.hurt(made.funnel, Hit::of(0, 50), &made.pack.trig);
    assert_eq!(strengths(&made), [250; 3]);
    assert_eq!(made.world.sounds(), []);
}

#[test]
fn a_part_o_matic_blows_up_and_is_freed_on_the_sweep_that_finds_its_ring() {
    let mut made = machine_with_a_rider();
    let (ring, holder) = (made.ring, made.machine);
    let random = made.world.sim.random.clone();
    let turned = made.world.objects()[ring].turn().y;
    made.world.hurt(ring, Hit::of(0, 5_000), &made.pack.trig);
    let world = &made.world;
    assert!(world.objects()[ring].flags().contains(Flags::DESTROYED));
    assert!(!world.objects()[holder].flags().contains(Flags::DESTROYED));
    assert_eq!(
        world.sim.random,
        drawn(random, 16 * 4 + 2 + 7 + 24 * 3 + 2),
        "four for each explosion, two for each scorch mark, seven for the hopper's piece and three for \
         each of the ring's"
    );
    let of_model = |model: u16| {
        world
            .effects()
            .iter()
            .filter(|(_, effect)| effect.model == model)
            .count()
    };
    assert_eq!([127, 128, 133].map(of_model), [1, 1, 24], "the models of era 0");
    let over_funnel = since_set_up(world)
        .into_iter()
        .find(|(_, effect)| effect.model == 128);
    assert_eq!(
        over_funnel.and_then(|(_, effect)| effect.animation.number()),
        animation::funnel_wreck(EraNumber::from(0)),
        "the animation of era 0"
    );
    let explosions = world
        .effects()
        .iter()
        .filter(|(_, effect)| matches!(effect.sort, Sort::Explosion(_)));
    assert_eq!(explosions.count(), 16);
    assert_eq!(
        of_model(896) + of_model(897),
        2,
        "a scorch mark under the funnel and one under the ring"
    );
    assert_eq!(world.objects()[ring].turn().y, turned.wrapping_add(24 * 170));
    assert_eq!(samples(world), [32]);
    let shake = Shake {
        strength: 32,
        x: X / ONE,
        z: Z / ONE,
    };
    assert_eq!(world.shakes().running(), [shake]);
    let below = world.objects()[ring].strength();
    assert!(below < 0);
    assert_eq!(world.objects()[made.hopper].strength(), below);
    assert_eq!(world.objects()[made.funnel].strength(), below);

    assert!(ring < holder, "the holder has the last of the four numbers");
    made.world.sweep(&made.pack.tables());
    let world = &made.world;
    assert!(
        [ring, holder].map(|piece| world.was_freed(ObjectNumber::new(piece).unwrap())) == [true; 2],
        "the ring marks its holder, which the same sweep comes to after it"
    );
    for piece in [made.hopper, ring, made.funnel, holder] {
        assert!(world.objects()[piece].is_gone());
    }
    let numbers = [made.hopper, ring, made.funnel, holder].map(|piece| ObjectNumber::new(piece).unwrap());
    assert_eq!(
        world.sim.free_numbers[world.sim.free_numbers.len() - 4..],
        numbers
    );
    assert_eq!(world.part_o_matic(Player::new(0)), None);
    let rider = &world.objects()[0];
    assert!(!rider.is_gone(), "nothing below the ring is freed");
    assert_eq!(
        rider.parent(),
        ObjectNumber::new(ring),
        "and the sheep keeps the number"
    );

    let stood = *made.world.objects()[0].matrix();
    made.world.step(&made.pack.tables());
    made.world.step(&made.pack.tables());
    assert_eq!(
        *made.world.objects()[0].matrix(),
        stood,
        "with a parent's number it is not moved"
    );
}

#[test]
fn a_destroyed_funnel_frees_its_part_o_matic_on_the_next_sweep() {
    let mut made = machine_with_a_rider();
    made.world.wreck(made.funnel, &made.pack.trig);
    assert_eq!(samples(&made.world), [32]);
    made.world.sweep(&made.pack.tables());
    for piece in [made.hopper, made.ring, made.funnel, made.machine] {
        assert!(made.world.objects()[piece].is_gone());
    }
    assert!(!made.world.objects()[0].is_gone());
}
