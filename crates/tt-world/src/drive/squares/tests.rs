use tt_formats::Fixed;
use tt_formats::objects::{ObjectClass, WheelFlags};

use super::*;

fn wheels(multipliers: [i32; 5]) -> Wheel {
    Wheel {
        flags: WheelFlags::empty(),
        speed: Fixed(65_536),
        band_multipliers: multipliers.map(Fixed),
        unread: [0; Wheel::UNREAD_BYTES],
    }
}

fn bits(numbers: &[u32]) -> SquareBits {
    SquareBits::from_bits_retain(numbers.iter().map(|number| 1 << number).sum())
}

#[test]
fn a_class_is_shut_out_of_a_band_its_wheels_have_no_multiplier_for() {
    let mut all = vec![wheels([1; 5]); 15];
    all[9] = wheels([0, 1, 1, 1, 0]);
    all[11] = wheels([1, 0, 1, 1, 1]);
    all[14] = wheels([1, 1, 1, 1, 0]);
    let mut table = SquareTable::default();
    table.set_sprite((1, 0));
    table.set_bands((3, 2), &all, |(x, z)| [0, 1, 4][usize::from(x)] + z * 9);
    assert_eq!(table.at((0, 0)), bits(&[0]));
    assert_eq!(table.at((1, 0)), bits(&[2]), "the whole entry is written");
    assert_eq!(table.at((2, 0)), bits(&[0, 5]));
    assert_eq!(table.at((0, 1)), SquareBits::empty(), "a band past the fifth");
    assert_eq!(table.at((3, 0)), SquareBits::empty(), "past the map");
}

#[test]
fn a_liquid_shuts_out_classes_by_its_kind_and_players_by_its_system() {
    let mut table = SquareTable::default();
    let liquid = |kind: u8, shut_out: u8| Crossing {
        liquid: Liquid::try_from(kind).ok(),
        shut_out,
    };
    table.set_liquid((0, 0), liquid(0, 0));
    assert_eq!(table.at((0, 0)), bits(&[6, 7, 8, 9, 10]));
    table.set_liquid((1, 0), liquid(1, 0));
    assert_eq!(table.at((1, 0)), bits(&[6, 7, 8, 9]));
    table.set_liquid((2, 0), liquid(3, 3));
    assert_eq!(table.at((2, 0)), SquareBits::empty());
    table.set_liquid((3, 0), liquid(6, 2));
    assert_eq!(table.at((3, 0)), bits(&[13]));
    table.set_liquid((3, 0), liquid(6, 1));
    assert_eq!(table.at((3, 0)), bits(&[12]), "the player bits are cleared first");
    table.set_liquid((4, 0), liquid(7, 3));
    assert_eq!(table.at((4, 0)), bits(&[6, 7, 8, 9]));
}

#[test]
fn objects_mark_the_squares_under_their_boxes_until_they_are_cleared() {
    let mut table = SquareTable::default();
    table.set_sprite((2, 2));
    table.add_object(bits(&[24, 17]), (1, 2), (2, 3));
    table.add_object(SquareBits::empty(), (0, 0), (5, 5));
    assert_eq!(table.at((1, 2)), bits(&[24, 17]));
    assert_eq!(table.at((2, 3)), bits(&[24, 17]));
    assert_eq!(table.at((2, 2)), bits(&[14, 24, 17]));
    assert_eq!(table.at((3, 3)), SquareBits::empty());
    table.clear_objects();
    assert_eq!(table.at((2, 2)), bits(&[14]));
    table.clear_sprite((2, 2));
    assert_eq!(table.at((2, 2)), SquareBits::empty());
}

#[test]
fn the_two_tests_go_by_an_objects_kind() {
    let object = |kind: ObjectClass, loaded_by_tanks: bool, record_value: u32| Standing {
        kind,
        loaded_by_tanks,
        record_value,
        shot_owner: Player::new(1),
    };
    let away = |player: Player| player == Player::new(1);
    let both = |object: Standing, player: u8| {
        let player = Player::new(player);
        (object.first_test(player, away), object.second_test(player, away))
    };
    assert_eq!(both(object(ObjectClass::TankPart, true, 0), 0), (true, false));
    assert_eq!(both(object(ObjectClass::Projectile, false, 51), 0), (true, true));
    assert_eq!(both(object(ObjectClass::Projectile, false, 50), 1), (true, true));
    assert_eq!(
        both(object(ObjectClass::Projectile, false, 50), 0),
        (false, false)
    );
    assert_eq!(both(object(ObjectClass::Projectile, false, 7), 1), (false, false));
    assert_eq!(both(object(ObjectClass::Tank, false, 0), 0), (true, false));
    assert_eq!(both(object(ObjectClass::Tank, true, 0), 0), (false, false));
    assert_eq!(both(object(ObjectClass::Tank, true, 0), 1), (true, false));
    assert_eq!(
        both(object(ObjectClass::BoulderOrSheep, true, 0), 0),
        (true, false)
    );
    assert_eq!(
        both(object(ObjectClass::BoulderOrSheep, true, 256), 0),
        (true, false)
    );
    assert_eq!(
        both(object(ObjectClass::BoulderOrSheep, true, 3), 0),
        (true, true)
    );
    assert_eq!(both(object(ObjectClass::Carrier, false, 0), 0), (false, false));
    assert_eq!(both(object(ObjectClass::Machine, false, 0), 0), (true, false));
    assert_eq!(both(object(ObjectClass::GateHolder, false, 16), 0), (true, false));
    assert_eq!(
        both(object(ObjectClass::GateHolder, false, 15), 0),
        (false, false)
    );
    assert_eq!(both(object(ObjectClass::Transmitter, false, 0), 4), (true, true));
    assert_eq!(both(object(ObjectClass::Transmitter, true, 0), 4), (false, false));
}

#[test]
fn an_objects_bits_go_by_the_word_at_481_and_its_load_by_bit_31() {
    let away = |player: Player| player == Player::new(1);
    let crate_ = Standing {
        kind: ObjectClass::Transmitter,
        loaded_by_tanks: true,
        record_value: 0,
        shot_owner: Player::new(0),
    };
    assert_eq!(crate_.bits(0, away), SquareBits::empty());
    assert_eq!(crate_.bits(2, away), bits(&[28, 29, 16]));
    assert_eq!(crate_.bits(3, away), bits(&[28, 29, 16]));
    assert_eq!(crate_.bits(1, away), bits(&[30, 31, 16]));
    let wall = Standing {
        kind: ObjectClass::TankPart,
        loaded_by_tanks: false,
        ..crate_
    };
    assert_eq!(wall.bits(2, away), bits(&[24, 28]));
    let heavy = Standing {
        kind: ObjectClass::Crate,
        ..crate_
    };
    assert_eq!(heavy.bits(1, away), bits(&[30, 31, 16, 17]));
}

#[test]
fn a_mask_has_the_bits_of_the_wheels_class_and_of_the_owner() {
    assert_eq!(mask(0, Player::new(0), true), bits(&[14, 0, 6, 12, 24, 26]));
    assert_eq!(mask(2, Player::new(0), false), bits(&[14, 2, 8, 12, 25, 27]));
    assert_eq!(mask(5, Player::new(1), true), bits(&[14, 5, 11, 28, 30]));
    assert_eq!(mask(4, Player::new(1), false), bits(&[14, 4, 10, 13, 29, 31]));
    assert_eq!(mask(3, Player::new(2), true), bits(&[14, 3, 9]));
    let classes: Vec<u8> = (0..26).filter_map(wheel_class).collect();
    assert_eq!(classes.len(), 25);
    assert_eq!(classes[..5], [0, 1, 3, 4, 0]);
    assert_eq!([14, 20, 24].map(|wheels| classes[wheels]), [5, 5, 5]);
}

#[test]
fn a_tank_holds_the_free_squares_of_its_block_and_gives_all_four_up() {
    let mut held = Held::default();
    let [third, fourth, seventh] = [3, 4, 7].map(TankNumber::new);
    held.claim(third, (5, 9));
    held.claim(fourth, (6, 9));
    let holders = |held: &Held| {
        [(4, 8), (5, 8), (4, 9), (5, 9), (6, 8), (6, 9)]
            .map(|square| held.holder(square).map(TankNumber::raw))
    };
    assert_eq!(holders(&held), [3, 3, 3, 3, 4, 4].map(Some));
    assert_eq!(
        (held.claim_of(third), held.claim_of(fourth)),
        (Some((5, 9)), Some((6, 9)))
    );
    held.free(fourth);
    assert_eq!(
        holders(&held),
        [Some(3), None, Some(3), None, None, None],
        "whoever holds them"
    );
    held.free(fourth);
    assert_eq!(held.claim_of(fourth), None);
    held.claim(seventh, (0, 0));
    assert_eq!(held.holder((0, 0)), Some(seventh));
    held.free(seventh);
    assert_eq!(held.holder((0, 0)), None);
}

#[test]
fn a_square_is_shut_by_the_mask_by_another_tank_or_by_too_much_load() {
    let mut table = SquareTable::default();
    let mut held = Held::default();
    table.set_sprite((1, 1));
    table.add_object(bits(&[16]), (2, 2), (2, 2));
    table.add_object(bits(&[16, 17]), (3, 3), (3, 3));
    held.claim(TankNumber::new(9), (5, 5));
    let ours = mask(0, Player::new(2), true);
    let light = Load::default();
    let is_shut = |square: Square, number: u8, load: Load| {
        shut(&table, &held, square, TankNumber::new(number), ours, load)
    };
    assert!(is_shut((1, 1), 0, light));
    assert!(!is_shut((0, 1), 0, light));
    assert!(is_shut((5, 5), 0, light));
    assert!(!is_shut((5, 5), 9, light));
    assert!(!is_shut((2, 2), 0, light));
    assert!(!is_shut((3, 3), 0, light));
    let carrying = |carried: u32| Load { away: false, carried };
    assert!(!is_shut((2, 2), 0, carrying(2)));
    assert!(is_shut((2, 2), 0, carrying(3)));
    assert!(is_shut((3, 3), 0, carrying(1)));
    let away = Load {
        away: true,
        carried: 0,
    };
    assert!(is_shut((2, 2), 0, away));
    assert!(!is_shut((0, 0), 0, away), "a square with no load");
}

#[test]
fn the_squares_between_way_points_are_those_ahead_and_only_shut_ones_refuse() {
    let mut table = SquareTable::default();
    let held = Held::default();
    let entrant = Some(Entrant {
        number: TankNumber::new(0),
        mask: SquareBits::SPRITE,
        load: Load::default(),
    });
    let size = (20, 20);
    let between = |table: &SquareTable, from, to| shut_between(table, &held, entrant, from, to, size);
    assert_eq!(between(&table, (5, 5), (4, 4)), Ok(()));
    for square in [(3, 5), (3, 3), (5, 3), (6, 3)] {
        table.set_sprite(square);
    }
    assert_eq!(
        between(&table, (5, 5), (4, 4)),
        Err(vec![(3, 5), (3, 3), (5, 3)]),
        "toward −x −z: from 2 behind in x along to 2 behind in z, in that order"
    );
    assert_eq!(
        between(&table, (5, 5), (5, 4)),
        Err(vec![(5, 3)]),
        "toward −z: (4, 3) and (5, 3)"
    );
    assert_eq!(
        between(&table, (5, 5), (6, 5)),
        Ok(()),
        "toward +x: one point ahead"
    );
    assert_eq!(between(&table, (5, 4), (6, 3)), Err(vec![(6, 3)]));
    assert_eq!(
        between(&table, (1, 5), (1, 4)),
        Ok(()),
        "x must be 1 or more toward −z"
    );
    assert_eq!(between(&table, (0, 5), (0, 4)), Ok(()));
    table.set_sprite((19, 4));
    assert_eq!(
        between(&table, (18, 4), (19, 4)),
        Ok(()),
        "x must be under the width less 2"
    );
    assert_eq!(
        between(&table, (17, 4), (18, 4)),
        Ok(()),
        "(18, 3) and (18, 4) are open"
    );
    assert_eq!(
        shut_between(&table, &held, None, (5, 5), (5, 4), size),
        Err(Vec::new()),
        "no wheels"
    );
}

#[test]
fn the_squares_ahead_of_a_way_point_add_one_beside_the_route_s_in_directions_1_to_5() {
    use crate::drive::route::{CLEAR, CLEAR_BACK};
    let sorted = |offsets: &[(i8, i8)]| {
        let mut offsets = offsets.to_vec();
        offsets.sort_unstable();
        offsets
    };
    let beside: [&[(i8, i8)]; 8] = [
        &[],
        &[(1, -1)],
        &[(1, 0)],
        &[(1, 1)],
        &[(0, 1)],
        &[(-1, 1)],
        &[],
        &[],
    ];
    for (direction, (ahead, _)) in AHEAD.iter().enumerate() {
        let route = [CLEAR[direction], beside[direction]].concat();
        assert_eq!(sorted(ahead), sorted(&route), "direction {direction}");
    }
    for (direction, back) in CLEAR_BACK.iter().enumerate() {
        let expected: &[(i8, i8)] = if matches!(direction, 0 | 6) {
            &[(-1, -1)]
        } else {
            CLEAR[direction]
        };
        assert_eq!(*back, expected, "direction {direction}");
    }
}
