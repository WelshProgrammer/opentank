use tt_formats::era::EraNumber;
use tt_formats::objects::ProjectileNumber;

use super::weapons::{PER_TANK, TANK, WEAPON, aim_at, armed, armed_among, shots};
use super::*;
use crate::drive::DriveFlags;
use crate::machine::Machine;
use crate::object::{Receiver, Side};
use crate::shot::{Facts, Make, Shot, Thrown};
use crate::sound::Sample;
use crate::world::handlers::Hit;

const EAST: [i32; 3] = [5 * ONE + ONE / 2, 0, 2 * ONE + ONE / 2];

/// The second tank [`armed`] makes and its parts.
const OTHER: usize = PER_TANK;
const OTHER_WHEELS: usize = PER_TANK + 1;
const OTHER_WEAPON: usize = PER_TANK + 3;

fn number(n: u8) -> ProjectileNumber {
    ProjectileNumber::new(n).unwrap()
}

/// One step of the shot `shot` alone.
pub(super) fn step(world: &mut World, pack: &Pack, shot: usize) {
    world.step_shot(shot, record(world, shot), &pack.tables());
}

/// A pack in which projectile `n` has what `of` gives it.
pub(super) fn pack_of(of: impl Fn(u8) -> (i32, i32, [i16; 7])) -> Pack {
    Pack {
        projectiles: ProjectileTable::parse(&projectile_item(of)).unwrap(),
        ..Pack::round(&[])
    }
}

/// Two tanks three map points apart, of players 0 and 1, settled on the ground.
pub(super) fn two_tanks(pack: &Pack, weapon: u8) -> World {
    let mut world = armed(pack, &[(NEAR_CORNER, weapon), (EAST, weapon)]);
    for tank in [TANK, OTHER] {
        world.beam_in(ObjectNumber::new(tank).unwrap());
    }
    world
}

/// Projectile `n` thrown by the first tank's weapon, at rest at `position`.
pub(super) fn shot_at(world: &mut World, pack: &Pack, n: u8, position: [i32; 3]) -> usize {
    let shot = world.make_shot(WEAPON, number(n), &pack.tables()).unwrap();
    let thrown = Thrown {
        position,
        velocity: [0; 3],
        flight: 20,
    };
    world.launch(shot, thrown, false, &pack.trig);
    shot
}

pub(super) fn record(world: &World, shot: usize) -> Shot {
    match world.objects()[shot].kind() {
        Kind::Shot(shot) => shot,
        other => panic!("{other:?} is no shot"),
    }
}

/// The projectile's hit on the part at `part` of the object at `object`.
fn strike(world: &mut World, pack: &Pack, shot: usize, object: usize, part: usize) {
    let hit = Hit {
        a: shot,
        b: object,
        part_a: shot,
        part_b: part,
    };
    world.shot_hit(hit, &pack.tables());
}

/// What a projectile's number fixes, a line for each of the 61: how it is made, the picture
/// animation, animation and turn order of its maker, the scorch mark of its landing as spread,
/// least and size, whether the ground lands it, with a sound, and destroys it, and the flags
/// set and cleared, whether it is in the air and the side of its set-up record.
fn rows() -> String {
    let dash = |value: Option<String>| value.unwrap_or_else(|| String::from("-"));
    let mut rows = String::new();
    for number in ProjectileNumber::all() {
        let n = number.get();
        let facts = Facts::of(number.into());
        let make = match facts.make {
            Make::Model => "model",
            Make::Cube => "cube",
            Make::Slab => "slab",
        };
        let landing = facts.landing;
        let scorch = landing
            .scorch
            .map(|scorch| format!("{}+{}/{}", scorch.spread, scorch.least, scorch.size));
        let setup = facts.setup;
        writeln!(
            rows,
            "{n:02} {make:<5} picture {:>2} animation {:>5} turn {:<3} scorch {:<11} lands {} sounds {} \
             ends {} set {:08x} clear {:08x} aloft {} side {:?}",
            dash(facts.picture.map(|picture| picture.to_string())),
            dash(facts.animation.map(|animation| animation.get().to_string())),
            dash(facts.turn_order.map(|order| format!("{order:?}"))),
            dash(scorch),
            u8::from(landing.lands),
            u8::from(landing.sounds),
            u8::from(landing.ends),
            setup.set.bits(),
            setup.clear.bits(),
            u8::from(setup.aloft),
            setup.side,
        )
        .unwrap();
    }
    rows
}

#[test]
fn each_projectile_number_keeps_its_row() {
    assert_snapshot!(rows(), @"
    00 model picture  - animation     - turn -   scorch -           lands 0 sounds 0 ends 1 set 00200000 clear 00000040 aloft 1 side Nobody
    01 model picture  - animation     - turn Zyx scorch 30+15/39321 lands 1 sounds 0 ends 1 set 00000000 clear 00008040 aloft 1 side Nobody
    02 model picture  - animation     - turn -   scorch -           lands 1 sounds 0 ends 1 set 00000080 clear 00008040 aloft 1 side Nobody
    03 model picture 18 animation     - turn -   scorch 60+30/58982 lands 1 sounds 0 ends 1 set 00000000 clear 00000040 aloft 1 side Nobody
    04 cube  picture  - animation     - turn -   scorch -           lands 1 sounds 0 ends 1 set 00200000 clear 00000040 aloft 1 side Nobody
    05 model picture  - animation     - turn -   scorch -           lands 0 sounds 0 ends 1 set 00000040 clear 00280000 aloft 1 side Nobody
    06 model picture  - animation     - turn -   scorch -           lands 0 sounds 0 ends 1 set 00200000 clear 00000040 aloft 1 side Nobody
    07 model picture  - animation     - turn -   scorch -           lands 1 sounds 0 ends 0 set 000000c0 clear 00080800 aloft 1 side Nobody
    08 model picture  - animation     - turn -   scorch -           lands 0 sounds 0 ends 1 set 00200080 clear 00000040 aloft 1 side Nobody
    09 model picture  - animation     - turn Zyx scorch -           lands 0 sounds 0 ends 1 set 00000000 clear 00008040 aloft 1 side Nobody
    10 model picture  - animation     - turn -   scorch -           lands 0 sounds 0 ends 1 set 00200040 clear 00008000 aloft 1 side Nobody
    11 model picture  - animation     - turn -   scorch 30+15/39321 lands 1 sounds 0 ends 1 set 00000000 clear 00000040 aloft 1 side Nobody
    12 model picture  - animation     - turn -   scorch -           lands 0 sounds 0 ends 1 set 00000000 clear 00000040 aloft 1 side Nobody
    13 model picture  - animation     - turn -   scorch 90+45/78643 lands 1 sounds 0 ends 1 set 00000000 clear 00000040 aloft 1 side Nobody
    14 slab  picture  - animation     - turn -   scorch -           lands 1 sounds 0 ends 1 set 00200000 clear 00008040 aloft 1 side Nobody
    15 model picture  - animation     - turn Yxz scorch -           lands 0 sounds 0 ends 1 set 00200000 clear 00008040 aloft 1 side Nobody
    16 model picture  - animation     - turn Zyx scorch 60+30/58982 lands 1 sounds 0 ends 1 set 00000000 clear 00008040 aloft 1 side Nobody
    17 model picture  - animation     - turn -   scorch 60+30/58982 lands 1 sounds 0 ends 1 set 00000080 clear 00008040 aloft 1 side Nobody
    18 model picture  - animation     - turn -   scorch -           lands 0 sounds 0 ends 1 set 00000000 clear 00000040 aloft 1 side Nobody
    19 model picture  - animation     - turn -   scorch -           lands 0 sounds 0 ends 1 set 00200000 clear 00000040 aloft 1 side Nobody
    20 model picture  - animation     - turn -   scorch -           lands 0 sounds 0 ends 1 set 00200000 clear 00000040 aloft 1 side Nobody
    21 model picture  - animation     - turn -   scorch -           lands 0 sounds 0 ends 1 set 00200000 clear 00008040 aloft 1 side Nobody
    22 cube  picture  - animation     - turn -   scorch 30+15/39321 lands 1 sounds 0 ends 1 set 00200000 clear 00008040 aloft 1 side Nobody
    23 slab  picture  - animation     - turn -   scorch -           lands 1 sounds 0 ends 1 set 00200000 clear 00008040 aloft 1 side Nobody
    24 model picture  - animation     - turn -   scorch -           lands 0 sounds 0 ends 1 set 00000000 clear 00000000 aloft 0 side Player(0)
    25 model picture  - animation     - turn Zyx scorch -           lands 0 sounds 0 ends 1 set 00200000 clear 00008040 aloft 1 side Nobody
    26 model picture  - animation     - turn -   scorch -           lands 0 sounds 0 ends 1 set 00000000 clear 00000040 aloft 1 side Nobody
    27 model picture 21 animation     - turn -   scorch -           lands 1 sounds 1 ends 0 set 40002000 clear 00088040 aloft 1 side Anyone
    28 model picture  - animation     - turn Zyx scorch 60+30/58982 lands 1 sounds 0 ends 1 set 00000000 clear 00000040 aloft 1 side Nobody
    29 model picture 19 animation     - turn -   scorch 90+45/78643 lands 1 sounds 0 ends 1 set 0000a000 clear 00080040 aloft 1 side Anyone
    30 model picture  - animation  8208 turn -   scorch 60+30/58982 lands 0 sounds 0 ends 1 set 0000a000 clear 00080040 aloft 1 side Nobody
    31 model picture  - animation     - turn Zyx scorch 60+30/58982 lands 1 sounds 0 ends 1 set 00000000 clear 00000040 aloft 1 side Nobody
    32 model picture  - animation     - turn -   scorch -           lands 0 sounds 0 ends 1 set 00000000 clear 00000000 aloft 0 side Player(0)
    33 model picture  - animation     - turn Zyx scorch -           lands 0 sounds 0 ends 1 set 00200000 clear 00008040 aloft 1 side Nobody
    34 slab  picture  - animation     - turn -   scorch -           lands 1 sounds 0 ends 1 set 00200000 clear 00008040 aloft 1 side Nobody
    35 model picture  - animation     - turn -   scorch -           lands 0 sounds 0 ends 1 set 00200000 clear 00000040 aloft 1 side Nobody
    36 model picture  - animation     - turn Yxz scorch 60+30/58982 lands 0 sounds 0 ends 1 set 00200000 clear 00040040 aloft 1 side Nobody
    37 model picture 17 animation     - turn -   scorch 60+30/58982 lands 0 sounds 0 ends 1 set 00200000 clear 00000040 aloft 1 side Nobody
    38 model picture  - animation     - turn Yxz scorch -           lands 0 sounds 0 ends 1 set 00200000 clear 00008040 aloft 1 side Nobody
    39 model picture  - animation     - turn -   scorch -           lands 0 sounds 0 ends 1 set 00200000 clear 00008040 aloft 1 side Anyone
    40 model picture  - animation     - turn Zyx scorch 60+30/58982 lands 1 sounds 0 ends 1 set 00200000 clear 00000040 aloft 1 side Nobody
    41 model picture  - animation     - turn Zyx scorch 30+15/39321 lands 0 sounds 0 ends 1 set 00200000 clear 00000000 aloft 1 side Nobody
    42 model picture  - animation     - turn -   scorch -           lands 0 sounds 0 ends 1 set 00000000 clear 00000000 aloft 0 side Player(0)
    43 model picture  - animation     - turn -   scorch -           lands 0 sounds 0 ends 1 set 00000000 clear 00000000 aloft 0 side Player(0)
    44 model picture  - animation     - turn -   scorch -           lands 0 sounds 0 ends 1 set 00000000 clear 00000000 aloft 0 side Player(0)
    45 cube  picture  - animation     - turn Zyx scorch 60+30/58982 lands 0 sounds 0 ends 1 set 00200000 clear 00000000 aloft 1 side Nobody
    46 model picture  - animation     - turn Zyx scorch -           lands 0 sounds 0 ends 1 set 0000a000 clear 000808c0 aloft 1 side Nobody
    47 model picture 70 animation     - turn -   scorch 30+15/39321 lands 0 sounds 0 ends 1 set 0000a080 clear 000808c0 aloft 1 side Nobody
    48 model picture  - animation     - turn -   scorch -           lands 0 sounds 0 ends 1 set 00000000 clear 00000000 aloft 0 side Player(0)
    49 model picture 49 animation     - turn -   scorch -           lands 1 sounds 0 ends 0 set 00208000 clear 00080040 aloft 1 side Anyone
    50 model picture 50 animation     - turn -   scorch -           lands 1 sounds 0 ends 0 set 00008100 clear 002c0040 aloft 1 side Nobody
    51 model picture  - animation     - turn -   scorch -           lands 1 sounds 0 ends 0 set 00008080 clear 002c0840 aloft 1 side Anyone
    52 model picture  - animation     - turn -   scorch -           lands 1 sounds 0 ends 0 set 00080000 clear 002028c0 aloft 1 side Anyone
    53 cube  picture  - animation     - turn -   scorch -           lands 0 sounds 0 ends 1 set 00200000 clear 00000040 aloft 1 side Nobody
    54 model picture  - animation     - turn -   scorch -           lands 0 sounds 0 ends 1 set 00200000 clear 00000040 aloft 1 side Nobody
    55 model picture  - animation     - turn Yxz scorch -           lands 1 sounds 1 ends 0 set 00200000 clear 40008000 aloft 1 side Anyone
    56 model picture 54 animation     - turn -   scorch 30+15/39321 lands 0 sounds 0 ends 1 set 00200000 clear 00000040 aloft 1 side Nobody
    57 model picture  - animation     - turn Zxy scorch -           lands 0 sounds 0 ends 1 set 00280040 clear 00000880 aloft 1 side Nobody
    58 model picture 71 animation     - turn -   scorch -           lands 0 sounds 0 ends 1 set 00200000 clear 00000040 aloft 1 side Nobody
    59 model picture  - animation     - turn Zyx scorch -           lands 0 sounds 0 ends 1 set 00200000 clear 00008040 aloft 1 side Nobody
    60 model picture  - animation 16408 turn Zyx scorch -           lands 1 sounds 0 ends 0 set 00000000 clear 00088040 aloft 1 side Nobody
    ");
}

#[test]
fn a_projectile_takes_its_flags_side_weight_and_box_from_its_number() {
    let pack = Pack::round(&[(54, [-20, -10, -40], [20, 10, 0])]);
    let tables = pack.tables();
    let mut world = armed(&pack, &[(NEAR_CORNER, 1)]);
    let bits = |bits: &[u32]| {
        bits.iter().fold(Flags::empty(), |flags, bit| {
            flags | Flags::from_bits_retain(1 << bit)
        })
    };

    let rock = world.make_shot(WEAPON, number(1), &tables).unwrap();
    let object = &world.objects()[rock];
    assert_eq!(object.flags(), bits(&[0, 1, 2, 3, 10, 11, 12, 17, 18, 19]));
    assert_eq!(
        (object.weight(), object.side(), object.is_aloft()),
        (Fixed(655), Side::Nobody, true)
    );
    assert_eq!(object.type_number(), TypeNumber::new(54));
    assert_eq!(
        object.model_bounds(),
        Bounds {
            lowest: [-20 * 256, -10 * 256, -40 * 256].map(Fixed),
            highest: [20 * 256, 10 * 256, 65_536].map(Fixed),
        },
        "the model's box, with 65,536 for the highest z of 0"
    );
    assert_eq!(
        record(&world, rock),
        Shot {
            number: number(1),
            multiplier: ONE,
            thrower: ObjectNumber::new(WEAPON),
            steps_left: 0,
            timed: false,
            extra: 0,
            hung: false,
            ..Shot::new(number(1))
        }
    );

    let flame = world.make_shot(WEAPON, number(4), &tables).unwrap();
    let object = &world.objects()[flame];
    assert_eq!(object.flags(), bits(&[0, 1, 2, 3, 10, 11, 12, 17, 18, 19, 21]));
    assert_eq!(object.type_number(), None, "no model");
    assert_eq!(object.model_bounds().highest, [Fixed(32_768); 3]);
    let slab = world.make_shot(WEAPON, number(14), &tables).unwrap();
    assert_eq!(
        world.objects()[slab].model_bounds().highest,
        [65_536, 6_553, 65_536].map(Fixed)
    );
    let sticky = world.make_shot(WEAPON, number(27), &tables).unwrap();
    assert_eq!(world.objects()[sticky].side(), Side::Anyone);
    assert_eq!(
        world.make_shot(WEAPON, number(5), &tables),
        None,
        "a number with no type and no box"
    );

    world.driver_at(TANK).unwrap().rank.set(5);
    let strong = world.make_shot(WEAPON, number(1), &tables).unwrap();
    assert_eq!(
        record(&world, strong).multiplier,
        85_196,
        "the shot strength of the thrower's tank"
    );
    while world.make_shot(WEAPON, number(1), &tables).is_some() {}
    assert_eq!(shots(&world).len(), 256, "the list of projectiles is full");
}

#[test]
fn a_projectile_lives_for_its_count_and_one_step_more() {
    let pack = Pack::round(&[]);
    let tables = pack.tables();
    let mut world = armed(&pack, &[(NEAR_CORNER, 1)]);
    let shot = shot_at(&mut world, &pack, 15, [2 * ONE, 4 * ONE, 2 * ONE]);
    world.change_shot(shot, |shot| shot.steps_left = 2);
    world.step(&tables);
    assert_eq!(record(&world, shot).steps_left, 1);
    assert_eq!(world.objects()[shot].turn().z, 534, "projectile 15 spins");
    assert_eq!(
        world.objects()[shot].position()[1],
        Fixed(4 * ONE),
        "and does not fall"
    );
    world.step(&tables);
    assert_eq!(record(&world, shot).steps_left, 0);
    assert!(!world.objects()[shot].is_gone());
    world.step(&tables);
    assert!(
        world.objects()[shot].is_gone(),
        "destroyed on the step after its count runs out"
    );
}

#[test]
fn a_lobbed_rock_points_along_its_way_and_ends_on_the_ground() {
    let pack = Pack::round(&[]);
    let tables = pack.tables();
    let mut world = armed(&pack, &[(NEAR_CORNER, 1)]);
    world.hold_still(ObjectNumber::new(TANK).unwrap());
    aim_at(&mut world, WEAPON, EAST);
    let made = (0..20).find_map(|_| {
        world.step(&tables);
        shots(&world).first().map(|(shot, _)| *shot)
    });
    let shot = made.expect("the weapon fires");
    let random = world.sim.random.clone();
    let mut heights = Vec::new();
    let mut last = [Fixed::ZERO; 3];
    while !world.objects()[shot].is_gone() {
        last = world.objects()[shot].position();
        heights.push(last[1].0);
        world.sim.objects[WEAPON].weapon.bits = crate::weapon::WeaponBits::empty();
        world.step(&tables);
    }
    assert!(
        heights.len() > 3 && heights.is_sorted_by(|a, b| a > b),
        "thrown from the top of the tank, it falls faster each step: {heights:?}"
    );
    assert!(
        (last[0].0 - EAST[0]).abs() < ONE,
        "and lands within a map point of its target: {last:?}"
    );
    assert_eq!(
        world.sim.random,
        super::wreck::drawn(random, 2 + 3 * 4),
        "two for the scorch mark's life and model, and four for each of its three pieces"
    );
    let left: Vec<_> = since_set_up(&world)
        .into_iter()
        .map(|(_, effect)| (effect.model, effect.drawing))
        .collect();
    let marks = left.iter().filter(|mark| matches!(mark, (896 | 897, 32_777)));
    assert_eq!(
        marks.count(),
        1,
        "one of the two scorch models, drawn darkened: {left:?}"
    );
    let pieces = left.iter().filter(|(model, _)| *model == 54);
    assert_eq!(pieces.count(), 3, "and the three pieces of its end: {left:?}");
    assert_eq!(left.len(), 6, "with an explosion and smoke");
}

#[test]
fn a_projectile_laid_by_the_level_takes_its_records_flags_and_place() {
    let pack = Pack::round(&[]);
    let flags = Flags::HITS | Flags::NO_SLOPE_PUSH | Flags::TILTS;
    let at = [3 * ONE, 2 * ONE + 77, 3 * ONE];
    let laid = placed(flags.bits(), at, [1, b'2']);
    let other = placed(flags.bits(), at, [1, b'7']);
    let world = world_of(
        map(|_, _| 2),
        &[(Array::LaidShots, &[&other, &laid])],
        &[player(2), player(2)],
        &pack,
    )
    .unwrap();
    let [shot] = world.objects() else {
        panic!("a record whose byte 29 is no maker's makes nothing");
    };
    let expected = Shot {
        number: number(50),
        multiplier: ONE,
        thrower: None,
        steps_left: 0,
        timed: false,
        extra: 1,
        hung: true,
        ..Shot::new(number(50))
    };
    assert_eq!(shot.kind(), Kind::Shot(expected));
    assert_eq!(
        shot.flags(),
        flags | Flags::PLACED,
        "the record's in place of the maker's, and the bit the placing sets"
    );
    assert_eq!(
        shot.position().map(|part| part.0),
        at,
        "the height is the record's as it is"
    );
    assert_eq!(shot.turn().y, 100);
    assert_eq!((shot.strength(), shot.side()), (10, Side::Player(Player::new(1))));
    assert!(shot.hidden, "the keyboard player does not see player 1's");
    assert!(shot.has_no_shadow(), "and it casts no shadow");
    assert_eq!(shot.picture().map(|picture| picture.number), Some(50));
    assert_eq!(shot.bounds().lowest.map(|part| part.0), [-ONE / 2; 3]);
    assert_eq!(shot.bounds().highest.map(|part| part.0), [ONE / 2; 3]);
}

#[test]
fn a_hidden_mine_or_a_bomb_that_has_hung_from_a_carrier_ends_on_what_it_meets_and_a_bomb_burns() {
    let pack = Pack::round(&[]);
    let mut world = two_tanks(&pack, 3);
    let shot = shot_at(&mut world, &pack, 50, EAST);
    strike(&mut world, &pack, shot, OTHER, OTHER_WHEELS);
    assert!(
        !world.objects()[shot].flags().contains(Flags::DESTROYED),
        "one that has not hung bounces"
    );
    world.step_shot(shot, record(&world, shot), &pack.tables());
    assert!(
        !record(&world, shot).hung,
        "with no carrier over it nothing changes"
    );
    world.change_shot(shot, |shot| shot.hung = true);
    strike(&mut world, &pack, shot, OTHER, OTHER_WHEELS);
    assert!(world.objects()[shot].flags().contains(Flags::DESTROYED));

    let (pack, mut world) = super::crane::crane_in(Pack::round(&[]), 0);
    let carrier = ObjectNumber::new(0).unwrap();
    let pose = Pose {
        position: NEAR_CORNER.map(Fixed),
        ..Pose::NEW
    };
    let made = world
        .lay_shot(
            number(51),
            Player::new(4),
            Some((Flags::NEW - Flags::INVULNERABLE, pose)),
            &pack.tables(),
        )
        .unwrap();
    let shot = made.index();
    assert_eq!(world.objects()[shot].strength(), 1_024);
    world.step_shot(shot, record(&world, shot), &pack.tables());
    assert!(!record(&world, shot).hung);
    world.attach(made, carrier);
    world.step_shot(shot, record(&world, shot), &pack.tables());
    assert!(record(&world, shot).hung, "its parent is a carrier");
    assert_eq!(world.objects()[shot].strength(), 1_024);
    world.step_shot(shot, record(&world, shot), &pack.tables());
    assert_eq!(world.objects()[shot].strength(), 1_014, "10 of fire a step");
}

#[test]
fn a_rubber_dart_sticks_to_the_part_it_hits_and_goes_where_the_part_goes() {
    let pack = Pack::round(&[]);
    let mut world = two_tanks(&pack, 3);
    let wheels = world.objects()[OTHER_WHEELS].world.translation();
    let beside = [wheels[0] - 2 * ONE, wheels[1], wheels[2]];
    let shot = shot_at(&mut world, &pack, 46, beside);
    world.sim.objects[shot].velocity = [ONE / 2, 0, 0].map(Fixed);
    let part_box = world.objects()[OTHER_WHEELS].bounds();
    strike(&mut world, &pack, shot, OTHER, OTHER_WHEELS);

    let stuck = &world.objects()[shot];
    assert!(!stuck.flags().contains(Flags::DESTROYED));
    assert_eq!(stuck.parent(), ObjectNumber::new(OTHER_WHEELS));
    assert_eq!(
        record(&world, shot).stuck,
        Some((ObjectNumber::new(OTHER_WHEELS).unwrap(), part_box))
    );
    let reach = Reaches::of(&world.objects()[OTHER_WHEELS].model_bounds())
        .sphere
        .0
        / 2
        + stuck.model_bounds().highest[2].0;
    let at = stuck.world.translation();
    assert!(
        (at[0] - (wheels[0] - reach)).abs() <= 2 && at[1] == wheels[1] && at[2] == wheels[2],
        "out from the part toward where it was: {at:?}"
    );
    assert_eq!(
        stuck.velocity().map(|part| part.0),
        [ONE / 2, 0, 0],
        "it keeps its velocity"
    );
    let sound = world.sounds().last().unwrap();
    assert_eq!(sound.sample, Sample::STUCK);

    let tank = world.objects()[OTHER].pose;
    let moved = Pose {
        position: [tank.position[0].0 + ONE, tank.position[1].0, tank.position[2].0].map(Fixed),
        ..tank
    };
    world.place(OTHER, moved, &pack.trig);
    let carried = world.objects()[shot].world.translation();
    assert_eq!(carried, [at[0] + ONE, at[1], at[2]]);

    let magnet_kind = shot_at(&mut world, &pack, 46, beside);
    world.sim.objects[OTHER_WHEELS].kind = Kind::Magnet;
    strike(&mut world, &pack, magnet_kind, OTHER, OTHER_WHEELS);
    assert_eq!(
        world.objects()[magnet_kind].parent(),
        None,
        "it bounces off a magnet"
    );
}

#[test]
fn a_shot_hurts_the_part_it_hits_by_its_multiplier_and_ends() {
    let pack = Pack::round(&[]);
    let mut world = two_tanks(&pack, 3);
    let shot = shot_at(&mut world, &pack, 3, EAST);
    world.change_shot(shot, |shot| shot.multiplier = 3 * ONE / 2);
    strike(&mut world, &pack, shot, OTHER, OTHER_WHEELS);
    assert_eq!(
        world.objects()[OTHER_WHEELS].strength(),
        FULL_STRENGTH - 150,
        "100, half as much again"
    );
    assert!(world.objects()[shot].flags().contains(Flags::DESTROYED));
    assert_eq!(
        world.objects()[OTHER_WEAPON].strength(),
        FULL_STRENGTH,
        "the part that was touched alone"
    );
}

#[test]
fn a_shot_passes_the_tank_that_fired_it_and_hits_another_owners() {
    let pack = Pack::round(&[]);
    let tables = pack.tables();
    let mut world = two_tanks(&pack, 3);
    let own = world.objects()[WEAPON].world.translation();
    let shot = shot_at(&mut world, &pack, 3, own);
    assert_eq!(world.shot_owner(shot), Player::new(0));
    assert!(world.own_shot(TANK, shot) && !world.own_shot(OTHER, shot));
    assert_eq!(
        world.touch(TANK, shot, &pack.trig),
        None,
        "inside its own tank, and no hit"
    );

    let theirs = world.objects()[OTHER_WEAPON].world.translation();
    world.launch(
        shot,
        Thrown {
            position: [theirs[0] - ONE, theirs[1], theirs[2]],
            velocity: [ONE / 2, 0, 0],
            flight: 20,
        },
        false,
        &pack.trig,
    );
    let hit = (0..6).find(|_| {
        world.step(&tables);
        world.objects()[shot].is_gone()
    });
    assert!(hit.is_some(), "it meets the other tank and ends");
    let strengths = [1, 2, 3].map(|part| world.objects()[OTHER + part].strength());
    assert_eq!(
        strengths,
        [FULL_STRENGTH, FULL_STRENGTH, FULL_STRENGTH - 200],
        "the part put on last is the first one tried"
    );
    assert_eq!(
        [1, 2, 3].map(|part| world.objects()[TANK + part].strength()),
        [FULL_STRENGTH; 3]
    );
}

#[test]
fn a_kill_counts_for_the_tank_whose_weapon_threw_the_shot() {
    let pack = Pack::round(&[]);
    let mut world = two_tanks(&pack, 3);
    let rank = |world: &World| {
        let rank = world.driver(ObjectNumber::new(TANK).unwrap()).unwrap().rank;
        (rank.rank, rank.kills)
    };
    world.sim.objects[OTHER_WHEELS].strength = 100;
    let shot = shot_at(&mut world, &pack, 3, EAST);
    strike(&mut world, &pack, shot, OTHER, OTHER_WHEELS);
    assert_eq!(rank(&world), (0, 1), "a part of another owner's tank, destroyed");
    let shot = shot_at(&mut world, &pack, 3, EAST);
    strike(&mut world, &pack, shot, OTHER, OTHER_WEAPON);
    assert_eq!(
        rank(&world),
        (0, 1),
        "a part that is only hurt counts for nothing"
    );

    world.sim.objects[OTHER].owner = Some(Player::new(0));
    world.sim.objects[OTHER_WEAPON].strength = 50;
    let shot = shot_at(&mut world, &pack, 3, EAST);
    strike(&mut world, &pack, shot, OTHER, OTHER_WEAPON);
    assert_eq!(
        rank(&world),
        (0, 0),
        "a part of a tank of its own owner counts against it"
    );

    world.sim.objects[OTHER].owner = Some(Player::new(1));
    world.driver_at(TANK).unwrap().rank.kills = 3;
    world.sim.objects[OTHER + 2].strength = 50;
    let shot = shot_at(&mut world, &pack, 3, EAST);
    strike(&mut world, &pack, shot, OTHER, OTHER + 2);
    assert_eq!(rank(&world), (1, 0), "the fourth enemy part is a rank");
    let [x, _, z] = world.objects()[TANK].world.translation();
    let up = world
        .sounds()
        .iter()
        .any(|sound| (sound.sample, sound.at) == (Sample::RANK_UP, (Fixed(x), Fixed(z))));
    assert_eq!(world.objects()[TANK].owner, Some(LOCAL_PLAYER));
    assert!(up, "a keyboard player's tank hears its rank go up");
}

#[test]
fn some_projectiles_hold_a_tank_up_and_some_go_on_through() {
    let pack = Pack::round(&[]);
    let mut world = two_tanks(&pack, 3);
    let wait = |world: &World| world.driver(ObjectNumber::new(OTHER).unwrap()).unwrap().wait;
    let ended = |world: &World, shot: usize| world.objects()[shot].flags().contains(Flags::DESTROYED);

    let stun = shot_at(&mut world, &pack, 9, EAST);
    strike(&mut world, &pack, stun, OTHER, OTHER_WHEELS);
    assert_eq!(wait(&world), 60);
    assert!((1..=3).all(|part| world.objects()[OTHER + part].flags().contains(Flags::FLASHING)));
    assert!(ended(&world, stun));
    assert_eq!(
        world.sounds().last().map(|sound| sound.sample),
        Some(Sample::ICE_BLASTER_HIT)
    );

    let slow = shot_at(&mut world, &pack, 3, EAST);
    world.change_shot(slow, |shot| shot.number = number(19));
    strike(&mut world, &pack, slow, OTHER, OTHER_WHEELS);
    assert_eq!(wait(&world), 72, "12 steps more");
    assert!(!ended(&world, slow), "and the shot goes on");

    let through = shot_at(&mut world, &pack, 36, EAST);
    world.sim.objects[through].velocity = [Fixed(ONE / 4), Fixed::ZERO, Fixed::ZERO];
    strike(&mut world, &pack, through, OTHER, OTHER_WHEELS);
    assert!(!ended(&world, through), "36 ends on a part-o-matic alone");
    assert_eq!(
        world.objects()[through].position()[0],
        Fixed(EAST[0] + ONE / 4),
        "and moves on"
    );

    let counted = shot_at(&mut world, &pack, 3, EAST);
    world.change_shot(counted, |shot| {
        shot.number = number(10);
        shot.extra = 1;
        shot.timed = false;
    });
    strike(&mut world, &pack, counted, OTHER, OTHER_WHEELS);
    assert_eq!(
        (record(&world, counted).timed, record(&world, counted).steps_left),
        (true, 50),
        "its last counted hit starts its count"
    );
    assert!(
        world
            .driver(ObjectNumber::new(OTHER).unwrap())
            .unwrap()
            .flags
            .contains(DriveFlags::WAITING)
    );
}

#[test]
fn a_flame_sets_what_it_hits_burning_unless_it_burns_or_is_fireproof() {
    let pack = pack_of(|_| (ONE / 2, 0, [0, 0, 40, 0, 0, 0, 100]));
    let mut world = two_tanks(&pack, 4);
    let flame = shot_at(&mut world, &pack, 4, EAST);
    strike(&mut world, &pack, flame, OTHER, OTHER_WHEELS);
    let wheels = &world.objects()[OTHER_WHEELS];
    assert!(wheels.flags().contains(Flags::BURNING));
    assert_eq!(
        wheels.strength(),
        FULL_STRENGTH,
        "the fire does the harm, a quarter of 40 at a time"
    );
    assert_eq!(wheels.fire().amount, 10);
    let again = shot_at(&mut world, &pack, 4, EAST);
    strike(&mut world, &pack, again, OTHER, OTHER_WHEELS);
    assert_eq!(
        world.objects()[OTHER_WHEELS].strength(),
        FULL_STRENGTH - 40,
        "burning already: the hit itself"
    );
}

#[test]
fn a_blast_pushes_and_harms_everything_in_reach_and_the_sprites_by_the_seventh_value() {
    let pack = pack_of(|n| match n {
        3 => (ONE / 2, ONE, [30, 0, 0, 20, 0, 0, 600]),
        _ => USUAL_PROJECTILE,
    });
    let tables = pack.tables();
    let mut world = armed_among(
        &pack,
        &[(NEAR_CORNER, 3), (EAST, 3)],
        &[(4, 2, 50), (4, 3, 82), (0, 7, 50)],
    );
    for tank in [TANK, OTHER] {
        world.beam_in(ObjectNumber::new(tank).unwrap());
    }
    world.step(&tables);
    let near = world.objects()[OTHER_WHEELS].world.translation();
    let shot = shot_at(&mut world, &pack, 3, [near[0] - ONE / 2, near[1], near[2]]);
    strike(&mut world, &pack, shot, OTHER, OTHER_WHEELS);
    assert_eq!(
        world.objects()[OTHER_WHEELS].strength(),
        FULL_STRENGTH,
        "a projectile with a blast does no harm by its hit"
    );
    world.step(&tables);
    assert!(world.objects()[shot].is_gone());
    let wheels = &world.objects()[OTHER_WHEELS];
    assert_eq!(
        wheels.strength(),
        FULL_STRENGTH - 50,
        "the full damage, whatever the distance"
    );
    assert!(
        wheels.velocity()[0].0 > 0 && wheels.velocity()[0].0 <= 16_384,
        "pushed away, {:?}",
        wheels.velocity()
    );
    assert_eq!(
        world.objects()[TANK + 1].strength(),
        FULL_STRENGTH,
        "out of reach"
    );
    let sprites: Vec<_> = world
        .sprites()
        .iter()
        .map(|sprite| (sprite.strength(), sprite.in_use()))
        .collect();
    assert_eq!(
        sprites,
        [(424, true), (1_024, true), (1_024, true)],
        "one hurt, one of a type hits do nothing to"
    );
    assert!(world.sprites()[0].is_see_through());
    let added: Vec<_> = world
        .sprites()
        .iter()
        .map(|sprite| sprite.added_flags().bits())
        .collect();
    assert_eq!(
        added,
        [16_393, 0, 0],
        "the hit one is drawn through the shaded blend"
    );

    let near = world.objects()[OTHER_WHEELS].world.translation();
    let shot = shot_at(&mut world, &pack, 3, [near[0] - ONE / 2, near[1], near[2]]);
    world.destroy(shot);
    world.step(&tables);
    assert_eq!(world.sprites()[0].strength(), -176);
    assert!(!world.sprites()[0].in_use(), "destroyed, and freed by its step");
}

#[test]
fn the_kind_rule_keeps_a_shot_from_its_own_flyer_its_own_funnel_and_a_receiver_by_its_owner() {
    let pack = Pack::round(&[]);
    let mut world = two_tanks(&pack, 3);
    let mine = shot_at(&mut world, &pack, 3, EAST);
    let theirs = world.make_shot(OTHER_WEAPON, number(3), &pack.tables()).unwrap();
    assert_eq!(
        (world.shot_owner(mine), world.shot_owner(theirs)),
        (Player::new(0), Player::new(1))
    );
    let (target, holder) = (TANK + 1, OTHER + 1);
    let keeps = |world: &World| {
        (
            world.kind_keeps_shot(mine, target),
            world.kind_keeps_shot(theirs, target),
        )
    };

    world.sim.objects[target].kind = Kind::Flyer;
    world.sim.objects[target].owner = Some(Player::new(1));
    assert_eq!(keeps(&world), (false, true), "a flyer of the shot's own player");

    world.sim.objects[target].kind = Kind::Receiver(Receiver {
        era: EraNumber::from(0),
        raised: false,
        middle: None,
    });
    assert_eq!(keeps(&world), (false, true), "every player but the keyboard's");

    world.sim.objects[target].kind = Kind::Funnel;
    assert_eq!(
        keeps(&world),
        (false, false),
        "a funnel with no holder lets shots through"
    );
    world.sim.objects[holder].kind = Kind::Machine(Machine {
        funnel: ObjectNumber::new(target),
        owner: CAMPAIGN_PLAYER,
        ..Machine::default()
    });
    assert_eq!(
        keeps(&world),
        (true, false),
        "the keyboard player's own part-o-matic"
    );
    world.sim.objects[holder].kind = Kind::Machine(Machine {
        funnel: ObjectNumber::new(target),
        owner: Player::new(1),
        ..Machine::default()
    });
    assert_eq!(
        keeps(&world),
        (false, false),
        "another player's, even to its own shots"
    );
    assert!(!world.kind_keeps_shot(target, mine), "the shot is the lower kind");
}
