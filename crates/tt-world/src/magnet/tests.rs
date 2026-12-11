use super::*;

#[test]
fn the_button_counts_once_each_time_it_goes_down() {
    let mut button = Button::default();
    let held = [true, true, false, false, true, false, true, true];
    let pressed: Vec<bool> = held
        .iter()
        .map(|&down| button.pressed(if down { Buttons::MAGNET } else { Buttons::ACT }))
        .collect();
    assert_eq!(pressed, [true, false, false, false, true, false, true, false]);
}

#[test]
fn a_switch_order_is_kind_5_for_the_flyer_and_carries_no_values() {
    let flyer = ObjectNumber::new(7).unwrap();
    let order = switch_order(flyer, Player::new(2));
    assert_eq!(order.action.kind(), crate::order::OrderKind::SwitchMagnet);
    assert_eq!(order.encode(), [32 + 5, 7, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
}

#[test]
fn a_request_of_bit_0_changes_the_magnet_over_once() {
    let mut magnet = Magnet::default();
    assert!(!magnet.is_on());
    assert_eq!(magnet.step(), None, "nothing asked");

    magnet.ask(Requests::SWITCH);
    assert_eq!(magnet.requests(), Requests::SWITCH);
    assert_eq!(magnet.step(), Some(Switched::On));
    assert!(magnet.is_on() && magnet.requests().is_empty());
    assert_eq!(magnet.step(), None, "the request is used up");
    assert!(magnet.is_on());

    magnet.ask(Requests::SWITCH);
    magnet.ask(Requests::SWITCH);
    assert_eq!(
        magnet.step(),
        Some(Switched::Off),
        "two requests in a step are one"
    );
    assert!(!magnet.is_on());
}

#[test]
fn a_request_of_bit_1_switches_only_a_magnet_whose_state_differs_from_byte_2() {
    let mut magnet = Magnet::default();
    magnet.ask(Requests::COMPARE);
    assert_eq!(magnet.step(), None, "off, and byte 2 is 0");
    assert!(magnet.requests().is_empty());

    magnet.ask(Requests::SWITCH);
    magnet.step();
    magnet.ask(Requests::COMPARE);
    assert_eq!(magnet.step(), Some(Switched::Off), "on differs from 0");

    let mut other = Magnet {
        compared: 1,
        ..Magnet::default()
    };
    other.ask(Requests::COMPARE);
    assert_eq!(other.step(), Some(Switched::On));
    other.ask(Requests::COMPARE | Requests::SWITCH);
    assert_eq!(
        other.step(),
        Some(Switched::Off),
        "equal bytes leave the request of bit 0 to switch it"
    );
}

const ONE: i32 = 65_536;

#[test]
fn a_magnet_takes_what_is_below_it_and_under_two_points_off_across_the_ground() {
    let magnet = [10 * ONE, 8 * ONE, 10 * ONE];
    let at = |dx: i32, y: i32, dz: i32| [10 * ONE + dx, y, 10 * ONE + dz];
    assert_eq!(distance(magnet, at(0, ONE, 0)), Some(0));
    assert_eq!(distance(magnet, at(ONE, ONE, -ONE)), Some(2 * ONE));
    assert_eq!(
        distance(magnet, at(-ONE, 8 * ONE - 1, ONE / 2)),
        Some(ONE + ONE / 4),
        "the height between them does not count"
    );
    assert_eq!(distance(magnet, at(2 * ONE - 1, ONE, 0)), Some(REACH - 4));
    assert_eq!(distance(magnet, at(2 * ONE, ONE, 0)), None, "2 points is too far");
    assert_eq!(distance(magnet, at(0, 8 * ONE, 0)), None, "level with the magnet");
    assert_eq!(distance(magnet, at(0, 9 * ONE, 0)), None, "above it");
}

#[test]
fn the_pull_is_half_the_way_to_a_point_the_magnets_reach_below_it() {
    let upright = [0, ONE, 0];
    let position = [10 * ONE, 8 * ONE, 10 * ONE];
    let point = pull_point(position, upright, ONE / 2);
    assert_eq!(point, [10 * ONE, 8 * ONE - ONE / 2, 10 * ONE]);
    assert_eq!(
        pull_point(position, [ONE / 2, ONE / 2, 0], ONE),
        [10 * ONE - ONE / 2, 8 * ONE - ONE / 2, 10 * ONE],
        "along the magnet's own y axis"
    );
    assert_eq!(
        pull(point, [9 * ONE, ONE / 2, 10 * ONE + 3]),
        [ONE / 2, 7 * ONE / 2, -2],
        "an odd difference below 0 rounds down"
    );
    assert_eq!(pull(point, point), [0; 3]);
}

#[test]
fn a_carrier_and_what_it_catches_share_their_velocity_by_weight() {
    let moving = [ONE, -ONE / 2, 6];
    assert_eq!(
        shared_velocity((0, [7, 8, 9]), (ONE, moving)),
        moving,
        "a carrier that weighs nothing takes the object's"
    );
    assert_eq!(shared_velocity((ONE, moving), (0, [7, 8, 9])), moving);
    assert_eq!(
        shared_velocity((3 * ONE, [0; 3]), (ONE, [4 * ONE, -4 * ONE, 8])),
        [ONE, -ONE, 2]
    );
    assert_eq!(
        shared_velocity((0, moving), (0, [0; 3])),
        [i32::MIN; 3],
        "nothing to share by: no number is stored as the lowest"
    );
    assert_eq!(shared_velocity((ONE, moving), (-ONE, moving)), [i32::MIN; 3]);
}
