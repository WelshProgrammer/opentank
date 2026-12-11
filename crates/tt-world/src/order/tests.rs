use super::*;

fn order(player: u8, object: u16, action: Action) -> Order {
    Order {
        player: Player::new(player),
        object,
        action,
    }
}

#[test]
fn every_kind_is_laid_out_in_its_11_bytes() {
    let cases: [(Order, [u8; 11]); 9] = [
        (
            order(
                0,
                3,
                Action::MoveCrane {
                    first: -2,
                    second: 300,
                },
            ),
            [1, 3, 0, 254, 255, 44, 1, 0, 0, 0, 0],
        ),
        (
            order(1, 4, Action::SwitchMagnet),
            [16 + 5, 4, 0, 0, 0, 0, 0, 0, 0, 0, 0],
        ),
        (
            order(
                2,
                1_023,
                Action::MoveToPlace {
                    x: 258,
                    z: 7,
                    distance: 515,
                },
            ),
            [32 + 6, 255, 3, 0, 0, 2, 1, 7, 0, 3, 2],
        ),
        (
            order(
                3,
                256,
                Action::MoveToObject {
                    target: 77,
                    distance: 9,
                },
            ),
            [48 + 6, 0, 1, 1, 0, 77, 0, 9, 0, 0, 0],
        ),
        (order(0, 9, Action::Stop), [7, 9, 0, 0, 0, 0, 0, 0, 0, 0, 0]),
        (
            order(
                1,
                9,
                Action::AttackObject {
                    target: 511,
                    ownerless: 1,
                },
            ),
            [16 + 8, 9, 0, 255, 1, 1, 0, 0, 0, 0, 0],
        ),
        (
            order(0, 9, Action::AttackPlace { x: 1, y: 2, z: 772 }),
            [9, 9, 0, 1, 0, 2, 0, 4, 3, 0, 0],
        ),
        (order(0, 9, Action::Hold), [11, 9, 0, 0, 0, 0, 0, 0, 0, 0, 0]),
        (
            order(3, 9, Action::UseItem),
            [48 + 12, 9, 0, 0, 0, 0, 0, 0, 0, 0, 0],
        ),
    ];
    for (order, bytes) in cases {
        assert_eq!(order.encode(), bytes, "{order:?}");
        assert_eq!(Order::decode(&bytes), Ok(order), "{bytes:?}");
    }
}

#[test]
fn bits_and_bytes_a_kind_does_not_use_are_not_read() {
    let bytes = [128 + 64 + 16 + 5, 4, 252, 9, 9, 9, 9, 9, 9, 9, 9];
    assert_eq!(Order::decode(&bytes), Ok(order(1, 4, Action::SwitchMagnet)));
    let attack = [8, 0, 0, 5, 0, 2, 170, 1, 1, 1, 1];
    assert_eq!(
        Order::decode(&attack),
        Ok(order(
            0,
            0,
            Action::AttackObject {
                target: 5,
                ownerless: 2
            }
        ))
    );
    assert_eq!(order(5, 1_025, Action::Stop).encode()[..3], [16 + 7, 1, 0]);
}

#[test]
fn a_kind_the_step_does_nothing_with_and_a_move_in_another_mode_are_refused() {
    for kind in [0, 2, 3, 4, 10, 13, 14, 15] {
        let mut bytes = [0; 11];
        bytes[0] = kind;
        assert!(
            matches!(Order::decode(&bytes), Err(Error::Kind(_))),
            "kind {kind}"
        );
    }
    let bytes = [6, 0, 0, 2, 0, 0, 0, 0, 0, 0, 0];
    assert_eq!(Order::decode(&bytes), Err(Error::MoveMode(2)));
}

#[test]
fn an_order_is_due_on_the_step_after_it_is_given() {
    let mut orders = Orders::default();
    let (first, second) = (order(0, 1, Action::Stop), order(0, 2, Action::SwitchMagnet));
    assert!(orders.give(first));
    assert!(orders.give(second));
    assert_eq!(orders.due(), []);
    orders.turn_over();
    assert_eq!(orders.due(), [first, second]);
    assert_eq!(orders.given(), []);
    assert!(orders.give(second));
    orders.turn_over();
    assert_eq!(orders.due(), [second]);
    orders.turn_over();
    assert_eq!(orders.due(), []);
}

#[test]
fn a_list_holds_128_orders() {
    let mut orders = Orders::default();
    for object in 0..128 {
        assert!(orders.give(order(0, object, Action::Stop)), "order {object}");
    }
    assert!(!orders.give(order(0, 128, Action::Stop)));
    orders.turn_over();
    assert_eq!(orders.due().len(), 128);
    assert!(orders.give(order(0, 128, Action::Stop)));
}
