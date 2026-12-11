use super::*;
use crate::drive::DriveFlags;
use tt_formats::pickup::PickupType;

/// A record of `Array::Tanks`: a tank of `parts` parts at `position`, turned in
/// `TurnOrder::Zxy`, with the flags a new tank has.
pub(super) fn tank(position: [i32; 3], angles: [i16; 3], parts: u8) -> Vec<u8> {
    let mut record = vec![0; 36];
    record[..4].copy_from_slice(&DriveFlags::NEW.bits().to_le_bytes());
    put_place(&mut record, 8, position, 2, angles);
    record[33] = parts;
    record
}

/// A record of `Array::TankParts`.
pub(super) fn tank_part(kind: u8, number: u8) -> Vec<u8> {
    let mut record = vec![0; 36];
    record[32] = kind;
    record[33] = number;
    record
}

/// A record of `Array::Pickups` of `kind` at `position`.
pub(super) fn placed_pickup(kind: u8, position: [i32; 3]) -> Vec<u8> {
    let mut record = vec![0; 84];
    record[0] = kind;
    put_place(&mut record, 12, position, 2, [0; 3]);
    record
}

/// Wheels with `flags` that go `speed` a step on every band.
pub(super) fn wheels(flags: tt_formats::objects::WheelFlags, speed: i32) -> tt_formats::objects::Wheel {
    tt_formats::objects::Wheel {
        flags,
        speed: Fixed(speed),
        band_multipliers: [Fixed(ONE); 5],
        unread: [0; tt_formats::objects::Wheel::UNREAD_BYTES],
    }
}

/// Models for wheels 0, engine 0, weapon 1 and the stone age radar with boxes of their own.
pub(super) fn tank_pack() -> Pack {
    Pack::new(&[
        (0, [-100, -20, -90], [100, 60, 90]),
        (8, [-50, -10, -50], [50, 40, 50]),
        (11, [-30, 5, -30], [30, 25, 30]),
        (60, [-10, -8, -10], [10, 12, 10]),
    ])
}

/// The flags of a tank that stands with no order: told to stand still, and looking for
/// targets of its own, as the stop every new tank asks for leaves it.
pub(super) const SETTLED: DriveFlags = DriveFlags::HALTED
    .union(DriveFlags::SEARCHING)
    .union(DriveFlags::SEARCHES_ON_THE_WAY);

#[test]
fn a_tank_is_a_parent_with_its_parts_stacked_on_each_others_models() {
    let pack = tank_pack();
    let position = [3 * ONE, 2 * ONE, 4 * ONE];
    let records = [
        tank_part(0, 0),
        tank_part(1, 0),
        tank_part(9, 0),
        tank_part(2, 1),
        tank_part(3, 0),
        tank_part(1, 0),
        tank_part(3, 0),
    ];
    let records: Vec<&[u8]> = records.iter().map(Vec::as_slice).collect();
    let (first, second) = (tank(position, [0, 512, 0], 5), tank([ONE; 3], [0; 3], 2));
    let world = world_of(
        map(|_, _| 5),
        &[(Array::Tanks, &[&first, &second]), (Array::TankParts, &records)],
        &[player(0)],
        &pack,
    )
    .unwrap();
    let kinds: Vec<Kind> = world.objects().iter().map(Object::kind).collect();
    assert!(matches!(
        kinds[..],
        [
            Kind::Tank,
            Kind::Part(Part::Wheels(_)),
            Kind::Part(Part::Engine(_)),
            Kind::Part(Part::Weapon(_)),
            Kind::Part(Part::Radar(0)),
            Kind::Tank,
            Kind::Part(Part::Engine(_)),
            Kind::Part(Part::Radar(0)),
        ]
    ));
    let tank = &world.objects()[0];
    assert_eq!(tank.type_number(), None);
    assert_eq!(tank.model(), None);
    assert_eq!(
        tank.flags().bits(),
        2_495_759,
        "the pattern less bits 11, 15 and 30, with bits 8 and 21"
    );
    assert_eq!(tank.position(), position.map(Fixed));
    assert_eq!(tank.turn().y, 512);
    assert_eq!(
        tank.parts().iter().map(|part| part.index()).collect::<Vec<_>>(),
        [1, 2, 3, 4]
    );
    let heights: Vec<i32> = world.objects()[1..5]
        .iter()
        .map(|part| {
            let [x, y, z] = part.position().map(|value| value.0);
            assert_eq!((x, z), (0, 0));
            assert_eq!(part.parent().map(ObjectNumber::index), Some(0));
            assert_eq!(part.flags(), Flags::PART);
            assert_eq!((part.turn().order, part.turn().y), (TurnOrder::Zxy, 0));
            y
        })
        .collect();
    assert_eq!(
        heights,
        [
            0,
            60 * 256 + 10 * 256,
            70 * 256 + 40 * 256 - 5 * 256,
            105 * 256 + 25 * 256 + 8 * 256
        ]
    );
    let radar = &world.objects()[4];
    assert_eq!(
        radar.matrix().translation(),
        [position[0], position[1] + 138 * 256, position[2]]
    );
    assert_eq!(world.objects()[7].position()[1], Fixed(40 * 256 + 8 * 256));
}

#[test]
fn a_new_tank_is_in_the_air_and_falls_onto_the_lowest_y_of_its_first_parts_box() {
    use tt_formats::objects::WheelFlags;

    const FALL: i32 = 8_192;
    let pack = tank_pack();
    let position = [3 * ONE, 2 * ONE, 4 * ONE];
    let records = [
        tank_part(0, 0),
        tank_part(1, 0),
        tank_part(2, 1),
        tank_part(3, 0),
        tank_part(1, 0),
        tank_part(3, 0),
    ];
    let records: Vec<&[u8]> = records.iter().map(Vec::as_slice).collect();
    let (first, second) = (tank(position, [0, 512, 0], 4), tank([ONE; 3], [0; 3], 2));
    let mut world = world_of(
        map(|_, _| 5),
        &[(Array::Tanks, &[&first, &second]), (Array::TankParts, &records)],
        &[player(0)],
        &pack,
    )
    .unwrap();
    still_stacks(&mut world);
    world.open_ground(&[wheels(WheelFlags::GROUNDED, ONE); 25], &[]);
    let tank = &world.objects()[0];
    assert!(tank.is_aloft());
    assert_eq!(tank.bounds(), Bounds::default(), "no box until its first step");

    let tables = pack.tables();
    let ground = 5 * 12_612;
    let rest = ground + 20 * 256;
    for step in 1..=7 {
        world.step(&tables);
        let tank = &world.objects()[0];
        assert_eq!(tank.position()[1], Fixed(position[1] - step * FALL));
        assert_eq!(
            tank.velocity().map(|part| part.0),
            [0, -FALL, 0],
            "a tank told to stand still falls at one speed"
        );
        assert!(tank.is_aloft() && !tank.flags().contains(Flags::PLACE_AGAIN));
        assert_eq!(
            tank.bounds().lowest[1],
            Fixed(-20 * 256),
            "the box is filled from its parts"
        );
    }
    let bare = &world.objects()[5];
    assert_eq!(
        bare.position()[1],
        Fixed(ground + 10 * 256),
        "an engine at the bottom rests on its own box"
    );
    assert!(
        !bare.is_aloft(),
        "the tank that started on the ground landed at once"
    );

    world.step(&tables);
    let tank = &world.objects()[0];
    assert_eq!(
        tank.position(),
        [position[0], rest, position[2]].map(Fixed),
        "landed with the lowest y of the wheels' box on the ground"
    );
    assert_eq!(
        tank.velocity().map(|part| part.0),
        [0, FALL / 2, 0],
        "the surface gives back half"
    );
    assert!(!tank.is_aloft() && tank.flags().contains(Flags::TOUCHED | Flags::PLACE_AGAIN));
    assert_eq!((tank.turn().x, tank.turn().y, tank.turn().z), (0, 512, 0));
    assert_eq!(world.objects()[4].matrix().translation()[1], rest + 138 * 256);

    world.step(&tables);
    let tank = &world.objects()[0];
    assert_eq!(tank.position()[1], Fixed(rest));
    assert_eq!(tank.velocity(), [Fixed::ZERO; 3]);
    assert!(!tank.flags().contains(Flags::PLACE_AGAIN));
    assert!(tank.flags().contains(Flags::MOVED | Flags::PLACED));
    world.step(&tables);
    assert!(!world.objects()[0].flags().contains(Flags::PLACED));
    assert_eq!(world.objects()[0].position()[1], Fixed(rest));
}

#[test]
fn a_tank_tilts_to_the_slope_under_its_first_parts_box() {
    let pack = tank_pack();
    let position = [3 * ONE + ONE / 2, 0, 3 * ONE + ONE / 2];
    let records = [tank_part(0, 0), tank_part(3, 0)];
    let records: Vec<&[u8]> = records.iter().map(Vec::as_slice).collect();
    let record = tank(position, [0; 3], 2);
    let mut world = world_of(
        map(|x, _| x),
        &[(Array::Tanks, &[&record]), (Array::TankParts, &records)],
        &[player(0)],
        &pack,
    )
    .unwrap();
    let ground = world
        .map()
        .ground_at(Fixed(position[0]), Fixed(position[2]))
        .height;
    world.step(&pack.tables());
    let landed = &world.objects()[0];
    assert_eq!(
        (landed.turn().x, landed.turn().z, landed.position()[1]),
        (0, 0, Fixed(ground.0 + 20 * 256)),
        "the first step lands it level"
    );
    world.step(&pack.tables());
    let tilted = &world.objects()[0];
    assert_eq!(
        (tilted.turn().x, tilted.turn().z),
        (0, 24),
        "a rise of 12,612 a point is entry 24 of 127"
    );
    assert_eq!(tilted.position()[1], Fixed(ground.0 + 20 * 256));

    let none: &[&[u8]] = &[];
    let empty = tank(position, [0; 3], 0);
    let mut world = world_of(
        map(|_, _| 3),
        &[(Array::Tanks, &[&empty]), (Array::TankParts, none)],
        &[player(0)],
        &pack,
    )
    .unwrap();
    world.step(&pack.tables());
    assert_eq!(
        world.objects()[0].position()[1],
        Fixed(3 * 12_612),
        "a tank with no parts lands on its box of zeros"
    );
    world.step(&pack.tables());
    assert_eq!(
        world.objects()[0].position()[1],
        Fixed(3 * 12_612 + ONE),
        "and is rested a map point above the ground"
    );
}

#[test]
fn a_tank_the_original_makes_nothing_sound_of_is_an_error() {
    let pack = tank_pack();
    let make = |parts: u8, records: &[Vec<u8>]| {
        let records: Vec<&[u8]> = records.iter().map(Vec::as_slice).collect();
        let record = tank([ONE; 3], [0; 3], parts);
        world_of(
            map(|_, _| 0),
            &[(Array::Tanks, &[&record]), (Array::TankParts, &records)],
            &[player(0)],
            &pack,
        )
        .map(|world| world.objects().len())
        .map_err(|error| error.to_string())
    };
    let engines = |count: usize| vec![tank_part(1, 0); count];
    assert_eq!(make(10, &engines(10)), Ok(11));
    assert_eq!(
        make(11, &engines(11)).unwrap_err(),
        "record 0 of object array 5 has 11 parts; a tank takes 10"
    );
    assert_eq!(
        make(3, &engines(2)).unwrap_err(),
        "record 0 of object array 5 counts parts past the last of the level's 2"
    );
    assert!(
        make(1, &[tank_part(0, 25)])
            .unwrap_err()
            .starts_with("record 0 of object array 6: ")
    );
    assert_eq!(
        make(1, &[tank_part(1, 13)]).unwrap_err(),
        "record 0 of object array 6 names a thing that has no object type"
    );
    assert_eq!(
        make(1, &[tank_part(3, 4)]).unwrap_err(),
        "record 0 of object array 6 belongs to player 4; the level has 1 players"
    );
}

#[test]
fn a_placed_pickup_starts_from_the_pattern_and_rests_on_the_ground() {
    let pack = Pack::new(&[]);
    let position = [2 * ONE, 9 * ONE, 3 * ONE];
    let apart = |squares: i32| [position[0] + squares * ONE, position[1], position[2]];
    let records = [
        placed_pickup(0, position),
        placed_pickup(7, apart(2)),
        placed_pickup(11, apart(4)),
    ];
    let records: Vec<&[u8]> = records.iter().map(Vec::as_slice).collect();
    let mut world = world_of(map(|_, _| 4), &[(Array::Pickups, &records)], &[], &pack).unwrap();
    let types: Vec<Option<u16>> = world
        .objects()
        .iter()
        .map(|object| object.type_number().map(TypeNumber::get))
        .collect();
    assert_eq!(types, [Some(880), Some(886), Some(890)]);
    let thing = &world.objects()[0];
    let pickup = crate::Pickup {
        kind: PickupType::SlowDown,
        steps_left: None,
        armed: false,
    };
    assert_eq!(thing.kind(), Kind::Pickup(pickup));
    assert!(thing.is_aloft(), "a pickup is made in the air");
    assert_eq!(thing.flags().bits(), 1_074_183_439);
    assert_eq!(thing.position(), position.map(Fixed));
    assert_eq!(thing.bounds().lowest[1], Fixed(-PICTURE_REACH.1));

    let tables = pack.tables();
    let landed = (0..200).find(|_| {
        world.step(&tables);
        !world.objects()[0].is_aloft()
    });
    assert!(landed.is_some(), "it falls, bounces and comes to rest");
    world.step(&tables);
    let thing = &world.objects()[0];
    assert_eq!(thing.position()[1], Fixed(4 * 12_612 + PICTURE_REACH.1));
    world.step(&tables);
    let settled = Flags::PICKUP - Flags::MOVED - Flags::PLACE_AGAIN - Flags::PLACED;
    assert_eq!(world.objects()[0].flags(), settled);

    let none = world_of(
        map(|_, _| 4),
        &[(Array::Pickups, &[&placed_pickup(12, position)])],
        &[],
        &pack,
    );
    assert_eq!(
        none.unwrap_err().to_string(),
        "record 0 of object array 7 names a thing that has no object type"
    );
}

#[test]
fn a_tank_of_a_level_takes_the_flags_of_its_record_and_then_bits_31_and_30() {
    use DriveFlags as F;
    let pack = tank_pack();
    let made = |flags: F, radar: Option<u8>| {
        let mut record = tank([ONE; 3], [0; 3], 1 + u8::from(radar.is_some()));
        record[..4].copy_from_slice(&flags.bits().to_le_bytes());
        let parts: Vec<Vec<u8>> = std::iter::once(tank_part(0, 0))
            .chain(radar.map(|player| tank_part(3, player)))
            .collect();
        let parts: Vec<&[u8]> = parts.iter().map(Vec::as_slice).collect();
        let world = world_of(
            map(|_, _| 0),
            &[(Array::Tanks, &[&record]), (Array::TankParts, &parts)],
            &[player(0), player(0)],
            &pack,
        )
        .unwrap();
        world.driver(ObjectNumber::new(0).unwrap()).unwrap().flags
    };
    let stored = F::HALTED | F::HOLDING | F::SEARCHING;
    assert_eq!(
        made(stored, Some(0)),
        stored | F::SEARCHES_ON_THE_WAY,
        "the record's bits in place of a new tank's, and bit 30"
    );
    assert_eq!(
        made(stored, Some(1)),
        stored | F::SEARCHES_ON_THE_WAY | F::WIDE_SEARCH,
        "bit 31 for a player away from the keyboard"
    );
    assert_eq!(
        made(stored, None),
        stored | F::SEARCHES_ON_THE_WAY,
        "nobody's tank"
    );
    assert_eq!(
        made(F::WIDE_SEARCH, Some(0)),
        F::WIDE_SEARCH | F::SEARCHES_ON_THE_WAY,
        "a bit 31 the record has stays"
    );
}

#[test]
fn a_tank_belongs_to_the_player_of_its_radar_which_shows_the_owners_colour() {
    let pack = tank_pack();
    let records = [
        tank_part(0, 0),
        tank_part(3, 0),
        tank_part(0, 0),
        tank_part(3, 1),
        tank_part(0, 0),
    ];
    let records: Vec<&[u8]> = records.iter().map(Vec::as_slice).collect();
    let tanks = [
        tank([ONE; 3], [0; 3], 2),
        tank([2 * ONE; 3], [0; 3], 2),
        tank([3 * ONE; 3], [0; 3], 1),
    ];
    let tanks: Vec<&[u8]> = tanks.iter().map(Vec::as_slice).collect();
    let mut second = player(0);
    second.record[38] = 2;
    let world = world_of(
        map(|_, _| 0),
        &[(Array::Tanks, &tanks), (Array::TankParts, &records)],
        &[player(0), second],
        &pack,
    )
    .unwrap();
    let owners: Vec<Option<u8>> = world
        .objects()
        .iter()
        .map(|object| object.owner().map(Player::raw))
        .collect();
    assert_eq!(
        owners,
        [Some(0), None, Some(0), Some(1), None, Some(1), None, None]
    );
    let colours: Vec<Option<TeamColour>> = world.objects().iter().map(Object::colour).collect();
    assert_eq!(
        colours[2],
        Some(TeamColour::Entry(0)),
        "the keyboard player's radar"
    );
    assert_eq!(colours[5], Some(TeamColour::Player(Player::new(1))));
    assert_eq!(colours.iter().flatten().count(), 2);
    assert_eq!(
        [0, 1, 2].map(|player| world.colour_number(Player::new(player))),
        [Some(0), Some(2), None]
    );
}

/// A world with a tank of wheels 0 and engine 0 at each of `places`, the first owned by
/// player 0, on a map with the height `at(x, z)` at each point: wheels with `flags` that
/// go an eighth of a map point a step and an engine of power 4.
pub(super) fn driving_world_of(
    flags: tt_formats::objects::WheelFlags,
    at: impl Fn(u8, u8) -> u8,
    places: &[[i32; 3]],
) -> (Pack, World) {
    use tt_formats::objects::Engine;

    let pack = Pack::round(&[
        (0, [-100, -20, -90], [100, 60, 90]),
        (8, [-50, -10, -50], [50, 40, 50]),
    ]);
    let parts: Vec<Vec<u8>> = places
        .iter()
        .flat_map(|_| [tank_part(0, 0), tank_part(1, 0)])
        .collect();
    let parts: Vec<&[u8]> = parts.iter().map(Vec::as_slice).collect();
    let tanks: Vec<Vec<u8>> = places.iter().map(|place| tank(*place, [0; 3], 2)).collect();
    let tanks: Vec<&[u8]> = tanks.iter().map(Vec::as_slice).collect();
    let mut world = world_of(
        map(at),
        &[(Array::Tanks, &tanks), (Array::TankParts, &parts)],
        &[player(0)],
        &pack,
    )
    .unwrap();
    still_stacks(&mut world);
    let engine = Engine {
        power: 4,
        exhaust_points: Vec::new(),
    };
    world.open_ground(&[wheels(flags, ONE / 8); 25], &[engine]);
    world.own(ObjectNumber::new(0).unwrap(), Player::new(0));
    (pack, world)
}
