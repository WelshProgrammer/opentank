use tt_formats::liquid::Liquid;

use super::liquids::{DRY, wheels_in};
use super::pull::{LOOSE, tanks_under_a_magnet};
use super::*;
use crate::armour::{Armour, HitSlot};
use crate::liquid::record::Hit;
use crate::machine::{Sheep, SheepState};
use crate::object::{Glow, PartBits};

/// The objects of [`tanks_under_a_magnet`] that these tests look at.
const TANK: usize = 4;
const WHEELS: usize = 5;
const ENGINE: usize = 6;

/// A second dry place, four map points from [`DRY`].
const ALSO_DRY: [i32; 3] = [6 * ONE + ONE / 2, ONE / 4, 2 * ONE + ONE / 2];

/// Loose wheels at two places on dry ground beside a pool of water, as object 0 and
/// object 1.
fn wheels(pack: &Pack) -> World {
    wheels_in(Liquid::Water, LOOSE, &[DRY, ALSO_DRY], pack)
}

fn strength(world: &World, index: usize) -> i16 {
    world.objects()[index].strength()
}

fn hurt(world: &mut World, pack: &Pack, index: usize, hit: Hit) -> bool {
    world.hurt(index, hit, &pack.trig)
}

#[test]
fn a_hit_comes_off_the_strength_by_the_armour_and_lights_the_object_up() {
    let pack = Pack::new(&[]);
    let mut world = wheels(&pack);
    assert!(!hurt(&mut world, &pack, 0, Hit([100, 0, 0, 0, 0, 0, 50])));
    assert_eq!(
        strength(&world, 0),
        FULL_STRENGTH - 100,
        "class 0 takes no seventh value"
    );
    let lit = Glow {
        light: 0,
        hit: 4,
        pulse: 0,
    };
    assert_eq!(world.objects()[0].glow(), lit, "a 32nd of 100, and 1");
    assert_eq!(world.objects()[0].shade_row(), Some(6));

    world.sim.objects[1].armour = Armour { less: 0, class: 1 };
    hurt(&mut world, &pack, 1, Hit([100, 100, -40, 0, 0, 0, 0]));
    assert_eq!(
        strength(&world, 1),
        FULL_STRENGTH - 150 - 75,
        "a value below 0 takes nothing"
    );
    assert_eq!(world.objects()[1].glow().hit, 8);
    hurt(&mut world, &pack, 1, Hit::of(3, 800));
    assert_eq!(world.objects()[1].glow().hit, 31, "31 at the most");
    assert!(world.objects()[1].flags().contains(Flags::DESTROYED));

    let lights: Vec<u8> = (0..5)
        .map(|_| {
            world.step(&pack.tables());
            world.objects()[0].glow().light
        })
        .collect();
    assert_eq!(
        lights,
        [4, 3, 2, 0, 0],
        "the last step of the glow puts the light out"
    );
    assert_eq!(world.objects()[0].shade_row(), Some(0));
}

#[test]
fn a_hit_that_takes_nothing_changes_nothing() {
    let pack = Pack::new(&[]);
    let mut world = wheels(&pack);
    world.sim.objects[0].armour = Armour { less: 0, class: 6 };
    let before = world.clone();
    assert!(!hurt(
        &mut world,
        &pack,
        0,
        Hit([900, 900, 900, 900, 900, 900, 0])
    ));
    assert_eq!(world, before, "class 6 takes the seventh value alone");
    hurt(&mut world, &pack, 0, Hit::of(6, 5));
    assert_eq!(strength(&world, 0), FULL_STRENGTH - 5);

    world.sim.objects[1].flags.insert(Flags::INVULNERABLE);
    let before = world.clone();
    assert!(!hurt(&mut world, &pack, 1, Hit::of(0, 900)));
    assert_eq!(world, before, "bit 18 takes no hit");
    world.sim.objects[1].flags.insert(Flags::DESTROYED);
    assert!(
        hurt(&mut world, &pack, 1, Hit::of(0, 900)),
        "the answer is bit 4 all the same"
    );
}

#[test]
fn a_flashing_object_takes_more_and_fire_ends_its_flash() {
    let pack = Pack::new(&[]);
    let mut world = wheels(&pack);
    world.flash(0, 600);
    hurt(&mut world, &pack, 0, Hit([10, 10, 0, 10, 0, 0, 0]));
    assert_eq!(strength(&world, 0), FULL_STRENGTH - 40 - 20 - 10);
    assert_eq!(world.objects()[0].flash(), 600);
    hurt(&mut world, &pack, 0, Hit::of(HitSlot::Fire.raw(), 1));
    assert_eq!(world.objects()[0].flash(), 1);
    world.step(&pack.tables());
    assert!(!world.objects()[0].flags().contains(Flags::FLASHING));

    world.flash(1, 600);
    hurt(&mut world, &pack, 1, Hit::of(0, 1));
    world.step(&pack.tables());
    assert_eq!(
        world.objects()[1].shade_row(),
        Some(1),
        "a glow that ends on an object that flashes leaves shade row 1"
    );
}

#[test]
fn a_fire_hits_in_the_slot_of_fire_each_time_its_wait_runs_out() {
    let pack = Pack::new(&[]);
    let mut world = wheels(&pack);
    world.sim.objects[0].armour = Armour { less: 0, class: 2 };
    world.sim.objects[0].flags.remove(Flags::FIREPROOF);
    world.set_burning(0, (2, 3, 20));
    let strengths: Vec<i16> = (0..7)
        .map(|_| {
            world.step(&pack.tables());
            strength(&world, 0)
        })
        .collect();
    let (once, twice) = (FULL_STRENGTH - 30, FULL_STRENGTH - 60);
    assert_eq!(
        strengths,
        [FULL_STRENGTH, FULL_STRENGTH, once, once, once, twice, twice],
        "class 2 takes fire one and a half times"
    );
    assert!(!world.objects()[0].flags().contains(Flags::BURNING));
}

#[test]
fn a_shield_takes_the_sum_of_a_hit_and_pulses() {
    let pack = Pack::round(&[]);
    let mut world = wheels(&pack);
    world.sim.objects[0].armour = Armour { less: 0, class: 6 };
    world.shield(0, 1_000, &pack.tables());
    hurt(&mut world, &pack, 0, Hit([40, 30, 0, 0, 0, 0, 30]));
    let part = &world.objects()[0];
    assert_eq!(part.part_marks().shield, 900, "whatever the armour");
    assert_eq!(part.strength(), FULL_STRENGTH);
    assert!(part.flags().contains(Flags::HIGHLIGHTED));
    assert_eq!(part.glow().pulse, 3, "a 32nd of the sum");
    assert_eq!(part.shade_row(), None, "and no glow of a hit");

    let lights: Vec<u8> = (0..4)
        .map(|_| {
            world.step(&pack.tables());
            world.objects()[0].glow().light
        })
        .collect();
    assert_eq!(
        lights,
        [0, 1, 0, 0],
        "6 times the sine of 0 on the level's first step and of 163 on the next, and nothing \
         once the count is out"
    );
    assert!(!world.objects()[0].flags().contains(Flags::HIGHLIGHTED));

    hurt(&mut world, &pack, 0, Hit::default());
    assert!(
        !world.objects()[0].flags().contains(Flags::HIGHLIGHTED),
        "a sum of 0 starts nothing"
    );
    assert!(world.objects()[0].part_marks().bits.contains(PartBits::SHIELDED));
}

#[test]
fn a_hit_on_a_part_of_a_tank_comes_off_the_part_alone() {
    let (pack, mut world) = tanks_under_a_magnet(&[[3 * ONE, 3 * ONE, 3 * ONE]], &[0]);
    hurt(&mut world, &pack, WHEELS, Hit::of(0, 100));
    hurt(&mut world, &pack, ENGINE, Hit::of(1, 20));
    assert_eq!(strength(&world, WHEELS), FULL_STRENGTH - 100);
    assert_eq!(strength(&world, TANK), 0, "the tank itself takes nothing");
}

#[test]
fn a_hit_sheep_goes_to_state_4_096_until_its_step_ends() {
    let pack = Pack::new(&[]);
    let at = [3 * ONE, ONE, 3 * ONE];
    let (sheep, marked) = (placed(8_192, at, [0, 4]), placed(8_192, at, [0, 4]));
    let mut world = world_of(
        map(|_, _| 0),
        &[
            (Array::BouldersAndSheep, &[&sheep, &marked]),
            (Array::Cranes, &[]),
        ],
        &[],
        &pack,
    )
    .unwrap();
    world.change_sheep(1, |record| record.blackness = Sheep::BLACK);
    let record = |world: &World, index: usize| match world.objects()[index].kind() {
        Kind::Sheep(record) => record,
        other => panic!("a sheep, and it is {other:?}"),
    };
    hurt(&mut world, &pack, 0, Hit::of(0, 10));
    hurt(&mut world, &pack, 1, Hit::of(0, 10));
    assert_eq!(strength(&world, 0), 1_024 - 10);
    assert_eq!(
        (record(&world, 0).state, record(&world, 0).just_hit),
        (SheepState::Hit, true)
    );
    assert_eq!(
        (record(&world, 1).state, record(&world, 1).just_hit),
        (SheepState::Chosen, false),
        "a sheep with 32,767 at offset 38 keeps its state"
    );
    world.step(&pack.tables());
    assert_eq!(
        (record(&world, 0).state, record(&world, 0).just_hit),
        (SheepState::Hit, false)
    );
}

#[test]
fn a_harmed_boulder_throws_off_an_effect_for_every_64_and_one_more() {
    let pack = Pack::new(&[]);
    let at = [3 * ONE, ONE, 3 * ONE];
    let (boulder, other) = (placed(8_192, at, [0, 0]), placed(8_192, at, [0, 1]));
    let mut world = world_of(
        map(|_, _| 0),
        &[
            (Array::BouldersAndSheep, &[&boulder, &other]),
            (Array::Cranes, &[]),
        ],
        &[],
        &pack,
    )
    .unwrap();
    let mut random = world.sim.random.clone();
    hurt(&mut world, &pack, 1, Hit::of(0, 130));
    assert_eq!(world.sim.random, random, "only boulder 0 throws them off");
    hurt(&mut world, &pack, 0, Hit::of(0, 130));
    for _ in 0..3 * 3 {
        random.draw();
    }
    assert_eq!(
        world.sim.random, random,
        "three effects, each with a velocity of three draws"
    );
    assert_eq!(strength(&world, 0), FULL_STRENGTH - 130);
}

#[test]
fn a_pulse_on_a_child_of_a_freed_parent_reaches_its_later_siblings_until_the_number_is_made_again() {
    let pack = Pack::round(&[]);
    let mut world = wheels(&pack);
    let make = |world: &mut World| {
        world
            .add(Object::new(Kind::Crate, Pose::NEW), &pack.trig)
            .unwrap()
    };
    let parent = make(&mut world);
    let [a, b, c, below_b] = [(); 4].map(|()| make(&mut world));
    for child in [c, b, a] {
        world.attach(child, parent);
    }
    world.attach(below_b, b);
    let index = |numbers: &[ObjectNumber]| numbers.iter().map(|number| number.index()).collect::<Vec<_>>();
    assert_eq!(
        index(world.objects()[parent.index()].children()),
        index(&[a, b, c])
    );
    assert_eq!(
        world.pulse_walk(a.index()),
        index(&[a]),
        "a live parent: no siblings"
    );

    world.free(parent.index(), &pack.tables());
    assert_eq!(
        world.objects()[a.index()].parent(),
        Some(parent),
        "an orphan keeps its parent"
    );
    assert_eq!(world.pulse_walk(a.index()), index(&[a, b, below_b, c]));
    assert_eq!(world.pulse_walk(b.index()), index(&[b, below_b, c]));
    assert_eq!(world.pulse_walk(c.index()), index(&[c]));

    world.pulse(a.index(), 1);
    world.sim.objects[c.index()].glow.light = 9;
    world.run_pulse(a.index(), &pack.trig);
    assert_eq!(
        world.objects()[c.index()].glow().light,
        0,
        "the end clears a later sibling"
    );

    let again = make(&mut world);
    assert_eq!(again, parent, "the freed number is the next made");
    assert_eq!(
        world.pulse_walk(a.index()),
        index(&[a]),
        "a live parent once more"
    );
}
