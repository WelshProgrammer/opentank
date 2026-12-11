use insta::assert_debug_snapshot;

use super::*;
use crate::raw::Unknown;
use crate::record::size_of;

/// A table of `count` records of `R`: `first` as its first records and zeros after.
fn table<R: Record>(first: &[u8], count: usize) -> Vec<u8> {
    let mut data = first.to_vec();
    data.resize(count * size_of::<R>(), 0);
    data
}

/// One in 16.16 fixed point.
const ONE: i32 = Fixed::ONE.0;

fn le32(values: &[i32]) -> Vec<u8> {
    values.iter().flat_map(|value| value.to_le_bytes()).collect()
}

fn type_number(number: u16) -> TypeNumber {
    TypeNumber::try_from(number).unwrap()
}

#[test]
fn the_tables_by_type_number_read_one_record_a_type() {
    let hits = HitPointTable::parse(&table::<HitPoints>(&[0, 4, 255, 255], TypeNumber::COUNT)).unwrap();
    assert_eq!(hits.records().len(), 982);
    assert_eq!(*hits.get(type_number(0)), HitPoints(1024));
    assert_eq!(*hits.get(type_number(1)), HitPoints(-1));

    let armour = ArmourTable::parse(&table::<Armour>(&[0, 0, 0, 0, 6, 0, 0, 0], TypeNumber::COUNT)).unwrap();
    assert_eq!(*armour.get(type_number(0)), Armour([0, 6]));
    let classed = Armour([3, 2 * 256 + 5]);
    assert_eq!(
        (classed.resistance(), classed.class()),
        (3, 5),
        "the class is the low byte"
    );

    let mass = MassTable::parse(&table::<Mass>(&le32(&[65_536, 32_768]), TypeNumber::COUNT)).unwrap();
    assert_eq!(*mass.get(type_number(1)), Mass(Fixed(32_768)));
    assert_eq!(*mass.get(type_number(981)), Mass(Fixed::ZERO));
}

#[test]
fn a_wheel_record_reads_field_by_field() {
    let mut record = le32(&[3, 2 * ONE, 0, 58_982, ONE, 72_090, 0]);
    record.extend(1..=12);
    let wheels = WheelTable::parse(&table::<Wheel>(&record, WheelNumber::COUNT)).unwrap();
    assert_eq!(wheels.records().len(), 25);
    assert_debug_snapshot!(wheels.get(WheelNumber::try_from(0).unwrap()));
    assert!(wheels.records()[1].flags.is_empty());
}

#[test]
fn an_engine_keeps_its_power_and_the_exhaust_points_in_use() {
    let mut first = le32(&[1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12]);
    first.resize(104, 77);
    first[96] = 2;
    first[100] = 4;
    let mut junk = vec![200; 104];
    junk[96] = 9;
    let engines = EngineTable::parse(&table::<Engine>(&[first, junk].concat(), EngineNumber::COUNT)).unwrap();
    assert_debug_snapshot!(&engines.records()[..3]);
    assert_eq!(engines.records()[1].exhaust_points.len(), Engine::EXHAUST_POINTS);
}

#[test]
fn a_weapon_record_reads_field_by_field() {
    let mut record = le32(&[ONE, 18 * ONE]);
    record.extend([100, 0, 20, 0, 0, 2, 7, 16, 9, 32, 3, 4, 1, 0b0110_0111, 5, 2]);
    let mut silent = vec![0; 24];
    silent[22] = WeaponRecord::NO_SOUND;
    let weapons = WeaponTable::parse(&table::<WeaponRecord>(
        &[record, silent].concat(),
        WeaponNumber::COUNT,
    ))
    .unwrap();
    assert_eq!(weapons.records().len(), 80);
    assert_debug_snapshot!(weapons.records()[0]);
    assert_eq!(weapons.records()[0].sound(), Some((2, 5)));
    assert_eq!(weapons.records()[1].sound(), None);
}

#[test]
fn a_fire_envelope_keeps_the_steps_in_use() {
    let mut record = vec![0, 2, 1, 1, 0, 77, 1, 9];
    record.resize(48, 0);
    record[44] = 3;
    let mut junk = vec![1; 48];
    junk[44] = 255;
    let envelopes = FireEnvelopeTable::parse(&table::<FireEnvelope>(
        &[record, junk].concat(),
        WeaponNumber::COUNT,
    ))
    .unwrap();
    assert_debug_snapshot!(envelopes.records()[0]);
    assert_eq!(envelopes.records()[1].steps.len(), FireEnvelope::STEPS);
    assert_eq!(envelopes.records()[2].steps.len(), 0);
}

#[test]
fn a_projectile_record_reads_field_by_field() {
    let mut record = le32(&[3 * ONE, ONE / 2]);
    record.extend([10, 0, 255, 255, 3, 0, 4, 0, 5, 0, 6, 0, 45, 0, 9, 0]);
    let projectiles =
        ProjectileTable::parse(&table::<ProjectileRecord>(&record, ProjectileNumber::COUNT)).unwrap();
    assert_eq!(projectiles.records().len(), 61);
    assert_debug_snapshot!(projectiles.records()[0]);
}

#[test]
fn a_surface_is_two_values() {
    let surfaces =
        SurfaceTable::parse(&table::<Surface>(&le32(&[58_982, 6_554]), SurfaceNumber::COUNT)).unwrap();
    assert_eq!(surfaces.records().len(), 7);
    assert_eq!(surfaces.records()[0], Surface([Fixed(58_982), Fixed(6_554)]));
}

#[test]
fn a_table_of_any_other_size_is_an_error() {
    let wheels = table::<Wheel>(&[], WheelNumber::COUNT);
    let wrong = |actual| WrongSize {
        what: "wheel table",
        expected: 1000,
        actual,
    };
    assert_eq!(WheelTable::parse(&wheels[..999]), Err(wrong(999)));
    assert_eq!(WheelTable::parse(&wheels[..960]), Err(wrong(960)));
    assert_eq!(WheelTable::parse(&[]), Err(wrong(0)));
    assert!(HitPointTable::parse(&[0; 1962]).is_err());
    assert!(ArmourTable::parse(&[0; 7848]).is_err());
    assert!(MassTable::parse(&[0; 3932]).is_err());
    assert!(EngineTable::parse(&[0; 1352]).is_err());
    assert!(WeaponTable::parse(&[0; 1944]).is_err());
    assert!(FireEnvelopeTable::parse(&[0; 3888]).is_err());
    assert!(ProjectileTable::parse(&[0; 1488]).is_err());
    assert!(SurfaceTable::parse(&[0; 48]).is_err());
}

fn era_table(records: &[[u8; 4]]) -> Vec<u8> {
    table::<EraRecord>(records.as_flattened(), Eras::RECORDS)
}

#[test]
fn the_era_table_is_searched_by_part() {
    let eras = Eras::parse(&era_table(&[
        [0, 5, 1, 0],
        [1, 12, 4, 0],
        [2, 19, 1, 0],
        [2, 19, 3, 0],
    ]))
    .unwrap();
    assert_eq!(eras.records().len(), 119);
    let set = |kind, number| eras.set_of(Part::new(kind, number).unwrap());
    assert_eq!(set(0, 5), Some(EraSet::Medieval));
    assert_eq!(set(1, 12), Some(EraSet::Shared));
    assert_eq!(set(2, 19), Some(EraSet::Medieval));
    assert_eq!(set(0, 0), Some(EraSet::StoneAge));
    assert_eq!(set(1, 3), Some(EraSet::Shared));
    assert_eq!(set(3, 0), None);
}

#[test]
fn era_records_outside_their_sets_are_errors() {
    let error = |record| match Eras::parse(&era_table(&[[0, 0, 0, 0], record])) {
        Err(ErasError::Record { index: 1, source }) => source,
        other => panic!("{other:?}"),
    };
    assert!(matches!(
        error([4, 0, 0, 0]),
        EraRecordError::Part(PartError::Kind(Unknown { value: 4, .. }))
    ));
    assert!(matches!(
        error([0, 25, 0, 0]),
        EraRecordError::Part(PartError::Number(_))
    ));
    assert!(matches!(error([1, 0, 5, 0]), EraRecordError::Era(_)));
    assert_eq!(error([1, 0, 4, 1]), EraRecordError::LastByte(1));
    assert!(matches!(Eras::parse(&[0; 472]), Err(ErasError::Size(_))));
}

#[test]
fn parts_are_checked_against_their_tables() {
    assert_eq!(Part::new(0, 24).unwrap().kind(), PartKind::Wheels);
    assert_eq!(Part::new(1, 13).unwrap().number(), 13);
    assert_eq!(Part::new(3, 200).unwrap(), Part::Radar(200));
    let out_of_range = |kind, number| match Part::new(kind, number) {
        Err(PartError::Number(error)) => (error.what, error.count),
        other => panic!("{other:?}"),
    };
    assert_eq!(out_of_range(0, 25), ("wheel", 25));
    assert_eq!(out_of_range(1, 14), ("engine", 14));
    assert_eq!(out_of_range(2, 80), ("weapon", 80));
    assert!(matches!(
        Part::new(4, 0),
        Err(PartError::Kind(Unknown {
            what: "part kind",
            value: 4
        }))
    ));
    assert_eq!(WheelNumber::all().count(), 25);
    assert_eq!(TypeNumber::all().last().map(TypeNumber::get), Some(981));
}

#[test]
fn parts_have_the_type_numbers_of_the_executables_tables() {
    let part_type = |kind, number| {
        Part::new(kind, number)
            .unwrap()
            .type_number()
            .map(TypeNumber::get)
    };
    assert_eq!(part_type(0, 0), Some(0));
    assert_eq!(part_type(0, 24), Some(564));
    assert_eq!(part_type(1, 12), Some(565));
    assert_eq!(part_type(1, 13), None);
    assert_eq!(part_type(2, 0), None);
    assert_eq!(part_type(2, 19), Some(158));
    assert_eq!(part_type(2, 70), Some(876));
    assert_eq!(part_type(3, 0), None);
    assert_eq!(
        WeaponNumber::all()
            .filter(|weapon| weapon.type_number().is_some())
            .count(),
        35
    );
    let radars: Vec<u16> = EraSet::ALL
        .into_iter()
        .filter_map(radar_type_number)
        .map(TypeNumber::get)
        .collect();
    assert_eq!(radars, [60, 199, 337, 475, 566]);
}

#[test]
fn every_projectile_number_has_a_member_that_gives_the_number_back() {
    for number in ProjectileNumber::all() {
        let projectile = Projectile::from(number);
        assert_eq!(projectile.number(), number);
        assert_eq!(ProjectileNumber::from(projectile), number);
        assert_eq!(projectile.raw(), number.get());
    }
    let ballista = ProjectileNumber::new(16).unwrap();
    assert_eq!(Projectile::from(ballista), Projectile::Ballista);
    assert_eq!(Projectile::Bomb.number().get(), 51);
    let untyped = Projectile::ALL
        .into_iter()
        .filter(|projectile| ObjectClass::Projectile.type_number(projectile.raw(), 0).is_none())
        .count();
    assert_eq!(untyped, 25, "the 19 nothing makes and the 6 made with no model");
}

#[test]
fn the_named_weapons_are_the_ones_with_an_object_type() {
    let typed: Vec<Weapon> = WeaponNumber::all()
        .filter(|weapon| weapon.type_number().is_some())
        .map(|weapon| Weapon::try_from(weapon).unwrap())
        .collect();
    assert_eq!(typed, Weapon::ALL);
    let unnamed = WeaponNumber::all()
        .filter(|weapon| Weapon::try_from(*weapon).is_err())
        .count();
    assert_eq!(unnamed, 45);
    let error = Weapon::try_from(WeaponNumber::new(17).unwrap()).unwrap_err();
    assert_eq!(error.to_string(), "named weapon 17 does not exist");
    assert_eq!(Weapon::Ballista.number().get(), 21);
    assert_eq!(WeaponNumber::from(Weapon::PinballGun).get(), 70);
}

#[test]
fn type_numbers_count_through_the_model_sets() {
    let set = |number| type_number(number).model_set();
    assert_eq!(set(0), Some(EraSet::StoneAge));
    assert_eq!(set(133), Some(EraSet::StoneAge));
    assert_eq!(set(134), Some(EraSet::Medieval));
    assert_eq!(set(421), Some(EraSet::Modern));
    assert_eq!(set(558), Some(EraSet::Future));
    assert_eq!(set(559), Some(EraSet::Shared));
    assert_eq!(set(979), Some(EraSet::Shared));
    assert_eq!(set(980), None);
    assert_eq!(set(981), None);
    assert!(TypeNumber::try_from(982).is_err());

    let model = |number| type_number(number).model();
    assert_eq!(model(0), Some((EraSet::StoneAge, 0)));
    assert_eq!(model(133), Some((EraSet::StoneAge, 133)));
    assert_eq!(model(134), Some((EraSet::Medieval, 0)));
    assert_eq!(model(283), Some((EraSet::Modern, 0)));
    assert_eq!(model(558), Some((EraSet::Future, 136)));
    assert_eq!(model(575), Some((EraSet::Shared, 16)));
    assert_eq!(model(979), Some((EraSet::Shared, 420)));
    assert_eq!(model(980), None);
}

#[test]
fn the_other_classes_follow_their_rules() {
    let of = |class: u8, kind, number| {
        ObjectClass::try_from(class)
            .unwrap()
            .type_number(kind, number)
            .map(TypeNumber::get)
    };
    assert_eq!(of(0, 0, 4), Some(134));
    assert_eq!(of(0, 3, 0), None);
    assert_eq!(of(0, 9, 0), None);
    assert_eq!(
        [of(1, 1, 0), of(1, 7, 0), of(1, 0, 0), of(1, 4, 0)],
        [Some(54), Some(57), None, None]
    );
    assert_eq!(of(2, 9, 9), Some(980));
    assert_eq!(
        [of(3, 0, 0), of(3, 3, 0), of(3, 4, 0)],
        [Some(71), Some(486), None]
    );
    assert_eq!(
        [of(9, 0, 0), of(9, 0, 4), of(9, 0, 2), of(9, 1, 0)],
        [Some(575), Some(593), None, None]
    );
    assert_eq!(of(13, 0, 0), Some(981));
    assert_eq!(
        [of(19, 7, 0), of(19, 7, 6), of(19, 7, 7), of(19, 0, 0)],
        [Some(646), Some(652), None, None]
    );
    assert_eq!(
        [
            of(20, 5, 0),
            of(20, 6, 0),
            of(20, 7, 0),
            of(20, 8, 0),
            of(20, 11, 0)
        ],
        [Some(885), Some(886), Some(886), Some(887), Some(890)]
    );
    assert_eq!(of(20, 12, 0), None);
    assert_eq!([of(21, 1, 0), of(21, 1, 3)], [Some(220), Some(219)]);
    assert_eq!([of(23, 2, 0), of(23, 2, 1)], [Some(345), Some(346)]);
    assert_eq!([of(24, 3, 0), of(24, 3, 9)], [Some(479), Some(480)]);
    assert_eq!(
        [of(25, 0, 0), of(25, 4, 0), of(25, 5, 0)],
        [Some(70), Some(895), None]
    );
    assert_eq!(
        [of(28, 0, 0), of(28, 5, 0), of(28, 6, 0)],
        [Some(691), Some(696), None]
    );
    assert_eq!(
        [of(31, 4, 0), of(32, 4, 0), of(33, 4, 0)],
        [Some(898), Some(899), Some(909)]
    );
    assert_eq!(
        [
            of(27, 0, 0),
            of(29, 0, 0),
            of(35, 0, 0),
            of(36, 0, 0),
            of(37, 0, 0)
        ],
        [Some(680), Some(72), Some(974), Some(973), Some(942)]
    );
    for no_model in [11, 22, 26, 30, 34] {
        assert_eq!(of(no_model, 0, 0), None, "class {no_model}");
    }
    assert_eq!(ObjectClass::ALL.len(), 31);
    for missing in [4, 5, 6, 7, 8, 12, 18, 38, 255] {
        assert!(ObjectClass::try_from(missing).is_err(), "class {missing}");
    }
}
