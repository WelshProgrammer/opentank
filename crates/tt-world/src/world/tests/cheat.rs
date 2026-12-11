use tt_formats::level::Array;

use super::tanks::{tank, tank_part};
use super::*;
use crate::armour::Shares;
use crate::object::PartBits;
use crate::world::fit::mean_velocity;

/// A pack with a model for wheels 0, engines 0 to 2 and weapon 4.
fn pack() -> Pack {
    Pack::new(&[
        (0, [-100, -20, -90], [100, 60, 90]),
        (8, [-50, -10, -50], [50, 40, 50]),
        (9, [-50, -10, -50], [50, 40, 50]),
        (10, [-50, -10, -50], [50, 40, 50]),
        (37, [-30, 5, -30], [30, 25, 30]),
    ])
}

/// A world of one tank for each list of (kind, number) parts, the first turned by
/// `angles`.
fn tanks_of(pack: &Pack, angles: [i16; 3], tanks: &[&[(u8, u8)]]) -> World {
    let records: Vec<Vec<u8>> = tanks
        .iter()
        .enumerate()
        .map(|(at, parts)| {
            let x = 3 + 4 * i32::try_from(at).unwrap();
            let turned = if at == 0 { angles } else { [0; 3] };
            tank(
                [x * ONE, ONE, 3 * ONE],
                turned,
                u8::try_from(parts.len()).unwrap(),
            )
        })
        .collect();
    let records: Vec<&[u8]> = records.iter().map(Vec::as_slice).collect();
    let parts: Vec<Vec<u8>> = tanks
        .iter()
        .flat_map(|parts| parts.iter().map(|&(kind, number)| tank_part(kind, number)))
        .collect();
    let parts: Vec<&[u8]> = parts.iter().map(Vec::as_slice).collect();
    let arrays: [(Array, &[&[u8]]); 2] = [(Array::Tanks, &records), (Array::TankParts, &parts)];
    world_of(map(|_, _| 0), &arrays, &[player(0)], pack).unwrap()
}

const ARMOUR_TANK: &[(u8, u8)] = &[(0, 0), (1, 0), (1, 1), (1, 2)];
const FLAME_TANK: &[(u8, u8)] = &[(0, 0), (1, 2), (2, 4), (2, 4), (2, 4)];

#[test]
fn the_first_stone_age_armour_tank_doubles_row_1_of_a_table_each_level_starts_afresh() {
    let pack = pack();
    let world = tanks_of(&pack, [0; 3], &[ARMOUR_TANK, ARMOUR_TANK]);
    let mut doubled = Shares::default();
    doubled.double_stone_age();
    assert_eq!(
        world.armour_shares(),
        doubled,
        "the second tank finds the record done"
    );
    assert_eq!(world.cheats_shown(), [0], "one line, for record 0");

    let world = tanks_of(&pack, [0; 3], &[ARMOUR_TANK]);
    assert_eq!(
        world.armour_shares(),
        doubled,
        "the next level's table is filled again"
    );
}

#[test]
fn a_tank_of_other_parts_or_one_more_part_makes_no_cheat() {
    let pack = pack();
    let world = tanks_of(
        &pack,
        [0; 3],
        &[&[(0, 0), (1, 0), (1, 1)], &[(0, 0), (1, 2), (1, 1), (1, 0)]],
    );
    assert_eq!(world.armour_shares(), Shares::default());
    assert_eq!(world.cheats_shown(), [0_u8; 0]);
    assert!(!world.sim.cheats.flames());
}

#[test]
fn a_flamethrower_upside_down_throws_flames_only_after_the_flame_thrower_cheat() {
    let pack = pack();
    let shots = |world: &World| {
        let shots = world
            .objects()
            .iter()
            .filter(|object| matches!(object.kind(), Kind::Shot(_)));
        shots.count()
    };
    let weapon = |world: &World| world.objects()[0].parts()[2].index();
    let upside_down = [2_048, 0, 0];
    let mut world = tanks_of(&pack, upside_down, &[&[(0, 0), (1, 2), (2, 4)]]);
    let strength = world.objects()[weapon(&world)].strength();
    world.step(&pack.tables());
    assert_eq!(shots(&world), 0, "the flag is clear");
    assert_eq!(world.objects()[weapon(&world)].strength(), strength);

    let mut world = tanks_of(&pack, upside_down, &[&[(0, 0), (1, 2), (2, 4)], FLAME_TANK]);
    assert!(world.sim.cheats.flames());
    assert_eq!(world.cheats_shown(), [1]);
    world.step(&pack.tables());
    assert_eq!(
        shots(&world),
        1,
        "the turned tank's weapon, and not the cheat tank's"
    );
    assert_eq!(world.objects()[weapon(&world)].strength(), strength - 1);
}

#[test]
fn a_tank_takes_the_mean_velocity_of_a_part_by_mass() {
    assert_eq!(mean_velocity((ONE, 1_000), (ONE, 3_000)), 2_000);
    assert_eq!(mean_velocity((ONE, 4_000), (3 * ONE, 0)), 1_000);
    assert_eq!(mean_velocity((ONE, 0), (ONE, 0)), 0);
}

#[test]
fn the_sum_of_the_products_is_divided_whole_and_the_mean_rounded_once() {
    assert_eq!(mean_velocity((ONE, 10_000_001), (2 * ONE, 4_999_992)), 6_666_662);
    assert_eq!(mean_velocity((ONE, 1_000), (-ONE, 3_000)), i32::MIN);
}

#[test]
fn a_refused_part_still_has_its_count_set_and_the_tank_its_shadows_shared() {
    let pack = pack();
    let mut world = tanks_of(&pack, [0; 3], &[&[(0, 0), (1, 0)]]);
    let loose = world.objects()[0].parts()[1].index();
    let engine = world.objects()[loose].clone();
    let mut part = Object {
        parent: None,
        ..engine
    };
    part.marks.bits.insert(PartBits::STEER_WAIT);
    part.marks.steps_left = 0;
    let added = world.add(part, &pack.trig).unwrap().index();
    world.sim.objects[0].pose.position[0] = Fixed(ONE);
    assert!(!world.put_on(0, added, &pack.tables()));
    assert_eq!(world.objects()[0].parts().len(), 2);
    assert_eq!(world.objects()[added].part_marks().steps_left, 600);
    assert_eq!(
        world.objects()[0].copy,
        world.objects()[0].pose,
        "the tank's pose copied"
    );
}

#[test]
fn wheels_without_bit_0_keep_a_tank_aloft_and_with_bit_1_float_it_once_a_radar_goes_on() {
    use tt_formats::objects::{Engine, WheelFlags};

    use super::tanks::wheels;

    let pack = Pack::new(&[
        (0, [-100, -20, -90], [100, 60, 90]),
        (8, [-50, -10, -50], [50, 40, 50]),
        (60, [-10, -8, -10], [10, 12, 10]),
    ]);
    let flags = |wheel_flags: WheelFlags, parts: &[(u8, u8)]| {
        let mut world = tanks_of(&pack, [0; 3], &[parts]);
        let engine = Engine {
            power: 4,
            exhaust_points: Vec::new(),
        };
        world.open_ground(&[wheels(wheel_flags, ONE / 8); 25], &[engine]);
        let flags = world.objects()[0].flags();
        (flags.contains(Flags::STAYS_ALOFT), flags.contains(Flags::FLOATS))
    };
    let amphibious = WheelFlags::GROUNDED | WheelFlags::AMPHIBIOUS;
    let with_radar: &[(u8, u8)] = &[(0, 0), (1, 0), (3, 0)];
    assert_eq!(flags(amphibious, with_radar), (false, true));
    assert_eq!(
        flags(amphibious, &[(0, 0), (1, 0)]),
        (false, false),
        "no radar, no floating"
    );
    assert_eq!(
        flags(amphibious, &[(3, 0), (0, 0)]),
        (false, false),
        "a radar before the wheels"
    );
    assert_eq!(flags(WheelFlags::GROUNDED, with_radar), (false, false));
    assert_eq!(flags(WheelFlags::AMPHIBIOUS, with_radar), (true, true));
}
