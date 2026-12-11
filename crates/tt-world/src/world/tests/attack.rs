use super::weapons::{PER_TANK, TANK, WEAPON, armed, armed_on, shots};
use super::*;
use crate::drive::{DriveFlags, Half};
use crate::machine::Sheep;
use crate::object::NO_OBJECT;
use crate::order::{Action, Order};
use crate::weapon::{Target, WeaponBits};

const EAST: [i32; 3] = [5 * ONE + ONE / 2, 0, 2 * ONE + ONE / 2];

const OTHER: usize = PER_TANK;

fn flags(world: &World, tank: usize) -> DriveFlags {
    world.driver(ObjectNumber::new(tank).unwrap()).unwrap().flags
}

fn order(world: &mut World, action: Action) {
    let order = Order {
        player: Player::new(0),
        object: 0,
        action,
    };
    assert!(world.give(order));
}

/// A pack whose weapons reach from one map point to four.
fn short_ranged() -> Pack {
    let weapon = TestWeapon {
        ranges: (ONE, 4 * ONE),
        ..USUAL_WEAPON
    };
    Pack {
        weapons: WeaponTable::parse(&weapon_item(|_| weapon)).unwrap(),
        ..Pack::round(&[])
    }
}

/// How far east of the tank at `tank` the place `x` is, in 256ths of a map point.
fn east_of(world: &World, tank: usize, x: i32) -> i32 {
    (x - world.objects()[tank].position()[0].0) / 256
}

const PLACE: Action = Action::AttackPlace {
    x: 13 * 256 + 128,
    y: 0,
    z: 2 * 256 + 128,
};
const PLACE_X: i32 = 13 * ONE + ONE / 2;

/// A pack whose weapons reach seven map points, from no distance at all.
fn long_ranged() -> Pack {
    let weapon = TestWeapon {
        ranges: (0, 7 * ONE),
        ..USUAL_WEAPON
    };
    Pack {
        weapons: WeaponTable::parse(&weapon_item(|_| weapon)).unwrap(),
        ..Pack::round(&[])
    }
}

/// One tank at [`WEST`] of a map 16 points a side.
fn on_a_wide_map(pack: &Pack) -> World {
    armed_on(map_of(16, |_, _| 0), pack, &[(WEST, 3)], &[])
}
const WEST: [i32; 3] = [ONE + ONE / 2, 0, 2 * ONE + ONE / 2];

fn weapon(world: &World, weapon: usize) -> (WeaponBits, Target) {
    let state = world.objects()[weapon].weapon();
    (state.bits, state.target)
}

#[test]
fn a_tank_left_alone_looks_for_the_nearest_enemy_in_range_and_fires_on_it() {
    let pack = Pack::round(&[]);
    let tables = pack.tables();
    let mut world = armed(&pack, &[(NEAR_CORNER, 3), (EAST, 3)]);
    world.step(&tables);
    world.step(&tables);
    let settled =
        DriveFlags::HALTED | DriveFlags::HOLDING | DriveFlags::SEARCHING | DriveFlags::SEARCHES_ON_THE_WAY;
    assert_eq!(
        flags(&world, TANK),
        settled,
        "told to stand, it holds and starts its search"
    );
    let driver = world.driver(ObjectNumber::new(TANK).unwrap()).unwrap();
    assert_eq!(
        driver.ranges,
        (256, 2_048),
        "the ranges of its one weapon, in 256ths of a map point"
    );
    assert!(
        (10..=19).contains(&(driver.search_wait + 1)),
        "{}",
        driver.search_wait
    );

    let found = (3..=22).find(|_| {
        world.step(&tables);
        flags(&world, TANK).contains(DriveFlags::ENGAGING)
    });
    assert!(found.is_some(), "it looks once in 10 to 19 steps");
    assert_eq!(
        weapon(&world, WEAPON),
        (
            WeaponBits::HAS_TARGET,
            Target::Object(ObjectNumber::new(OTHER + 3).unwrap())
        ),
        "the other tank's weapon is the part it is shot at"
    );
    let fired = (0..20).find(|_| {
        world.step(&tables);
        !shots(&world).is_empty()
    });
    assert!(fired.is_some());
}

/// What a tank of era 0 that stands alone asks for within 22 steps, among objects put
/// down a point apart to its east: a sheep nearest when there is to be one, then an engine
/// of `eras.0`, then one of `eras.1`. The answer counts the objects from the nearest, 0.
fn found_alone(wide: bool, sheep: bool, eras: (u8, u8)) -> Option<usize> {
    let mut pack = Pack::round(&[]);
    pack.eras = Eras::parse(&eras_item(|kind, number| match (kind, number) {
        (1, 1) => eras.0,
        (1, 2) => eras.1,
        _ => 0,
    }))
    .unwrap();
    let tables = pack.tables();
    let mut world = armed_on(map_of(16, |_, _| 0), &pack, &[(NEAR_CORNER, 3)], &[]);
    let first = world.objects().len();
    let engine = |number: u8| Kind::Part(Part::new(1, number).unwrap());
    let kinds = [Kind::Sheep(Sheep::default()), engine(1), engine(2)];
    for (kind, east) in kinds.into_iter().zip(2..).skip(usize::from(!sheep)) {
        let pose = Pose {
            position: [NEAR_CORNER[0] + east * ONE, 0, NEAR_CORNER[2]].map(Fixed),
            ..Pose::NEW
        };
        world.add(Object::new(kind, pose), tables.trig).unwrap();
    }
    let tank = ObjectNumber::new(TANK).unwrap();
    assert_eq!(world.driver(tank).unwrap().era, Some(EraSet::StoneAge));
    world.step(&tables);
    if wide {
        let driver = world.driver_at(TANK).unwrap();
        driver.flags.insert(DriveFlags::WIDE_SEARCH);
    }
    (0..22).find_map(|_| {
        world.step(&tables);
        match world.driver(tank).unwrap().wanted.first {
            Half::Object(NO_OBJECT) | Half::Place(_) => None,
            Half::Object(number) => Some(usize::from(number) - first + usize::from(!sheep)),
        }
    })
}

#[test]
fn a_tank_whose_search_is_wide_takes_a_sheep_or_else_a_loose_part_of_another_era() {
    assert_eq!(
        found_alone(false, true, (1, 2)),
        None,
        "only tanks with bit 31 clear"
    );
    assert_eq!(
        found_alone(true, true, (1, 2)),
        Some(0),
        "a sheep comes before any part"
    );
    assert_eq!(
        found_alone(true, false, (1, 2)),
        Some(1),
        "the nearer part of another era"
    );
    assert_eq!(
        found_alone(true, false, (0, 2)),
        Some(2),
        "its own era is passed over"
    );
    assert_eq!(found_alone(true, false, (4, 0)), None, "and so is the shared one");
}

#[test]
fn a_tank_is_shot_at_its_weakest_weapon_then_engine_then_its_wheels() {
    let pack = Pack::round(&[]);
    let mut world = armed(&pack, &[(NEAR_CORNER, 3)]);
    assert_eq!(world.part_to_shoot(TANK), Some(WEAPON));
    world.sim.objects[WEAPON].strength = 1_025;
    assert_eq!(
        world.part_to_shoot(TANK),
        Some(TANK + 2),
        "a weapon above 1,024 is passed over"
    );
    world.sim.objects[TANK + 2].strength = 1_025;
    assert_eq!(world.part_to_shoot(TANK), Some(TANK + 1));
}

#[test]
fn a_ceasefire_and_a_tank_out_of_range_leave_the_weapons_without_a_target() {
    let pack = short_ranged();
    let tables = pack.tables();
    let run = |ceasefire: bool, other: [i32; 3]| {
        let mut world = armed(&pack, &[(WEST, 3), (other, 3)]);
        if ceasefire {
            world
                .driver_at(TANK)
                .unwrap()
                .power
                .start(crate::drive::power::Timed::Ceasefire);
        }
        (0..45).any(|_| {
            world.step(&tables);
            weapon(&world, WEAPON).0.contains(WeaponBits::HAS_TARGET)
        })
    };
    let near = [4 * ONE + ONE / 2, 0, 2 * ONE + ONE / 2];
    assert!(run(false, near), "three map points off");
    assert!(!run(true, near));
    assert!(
        !run(false, EAST),
        "four off: the search wants it nearer than the longest range"
    );
}

#[test]
fn an_attack_on_a_place_drives_into_range_fires_on_the_way_and_stops_well_inside() {
    let pack = long_ranged();
    let tables = pack.tables();
    let mut world = on_a_wide_map(&pack);
    order(&mut world, PLACE);
    world.step(&tables);
    world.step(&tables);
    let flags_now = flags(&world, TANK);
    assert!(flags_now.contains(DriveFlags::ATTACKING | DriveFlags::ENGAGING | DriveFlags::DRIVING));
    assert!(!flags_now.intersects(DriveFlags::HOLDING | DriveFlags::ATTACK_ASKED | DriveFlags::TARGET_SET));
    let place = Target::Place([PLACE_X, 0, 2 * ONE + ONE / 2].map(Fixed));
    assert_eq!(
        weapon(&world, WEAPON),
        (WeaponBits::HAS_TARGET, place),
        "given to the weapon at once"
    );
    assert_eq!(east_of(&world, TANK, PLACE_X), 12 * 256, "twelve map points off");
    let ring = world.route(ObjectNumber::new(TANK).unwrap()).unwrap().ring;
    assert_eq!(
        (ring.nearest, ring.farthest),
        (0, (49 - 25) * ONE),
        "the drive may end where the place is five squares inside the longest range"
    );

    let mut first_shot = None;
    let arrived = (3..160).find(|_| {
        world.step(&tables);
        if first_shot.is_none() && !shots(&world).is_empty() {
            first_shot = Some(east_of(&world, TANK, PLACE_X));
        }
        flags(&world, TANK).contains(DriveFlags::ARRIVED)
    });
    assert!(arrived.is_some());
    let first_shot = first_shot.expect("it fires before it stops");
    assert!((5 * 256..=7 * 256).contains(&first_shot), "{first_shot}");
    let apart = east_of(&world, TANK, PLACE_X);
    assert!(
        (4 * 256..5 * 256).contains(&apart),
        "under its longest range less two map points: {apart}"
    );
    assert!(
        !flags(&world, TANK).contains(DriveFlags::SEARCHING),
        "its own search is called off"
    );
}

#[test]
fn a_stop_ends_an_attack_and_a_target_that_is_gone_gives_it_up() {
    let pack = long_ranged();
    let tables = pack.tables();
    let mut world = on_a_wide_map(&pack);
    order(&mut world, PLACE);
    for _ in 0..6 {
        world.step(&tables);
    }
    assert!(flags(&world, TANK).contains(DriveFlags::ATTACKING | DriveFlags::DRIVING));
    order(&mut world, Action::Stop);
    world.step(&tables);
    world.step(&tables);
    let stopped = flags(&world, TANK);
    assert!(!stopped.intersects(DriveFlags::ATTACKING | DriveFlags::ENGAGING | DriveFlags::DRIVING));
    assert!(
        stopped.contains(DriveFlags::HOLD_ASKED),
        "a stop leads into the hold: {stopped:?}"
    );
    assert!(!weapon(&world, WEAPON).0.contains(WeaponBits::HAS_TARGET));

    let attack = Action::AttackObject {
        target: 300,
        ownerless: 0,
    };
    order(&mut world, attack);
    world.step(&tables);
    world.step(&tables);
    let given_up = flags(&world, TANK);
    assert!(
        !given_up.contains(DriveFlags::ATTACKING),
        "no such object: {given_up:?}"
    );
    world.step(&tables);
    assert!(flags(&world, TANK).contains(DriveFlags::HOLDING));
}
