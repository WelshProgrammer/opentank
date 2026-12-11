use tt_formats::Parse;
use tt_formats::trig::{QUARTER_TURN, TURN};

use super::*;

/// Trig tables whose sine is a triangle wave: 64 for each angle unit up to a quarter turn, so
/// the quarter turns are exact and every other angle is a whole number that is easy to work
/// out by hand.
fn trig() -> TrigTable {
    const RISE: i32 = 64;
    let (quarter, turn) = (i32::try_from(QUARTER_TURN).unwrap(), i32::try_from(TURN).unwrap());
    let sine = |angle: i32| match angle % turn {
        angle if angle <= quarter => angle * RISE,
        angle if angle <= 3 * quarter => (2 * quarter - angle) * RISE,
        angle => (angle - turn) * RISE,
    };
    let mut item: Vec<u8> = (0..turn + quarter)
        .flat_map(|angle| sine(angle).to_le_bytes())
        .collect();
    item.resize(TrigTable::BYTES, 0);
    TrigTable::parse(&item).unwrap()
}

fn turn(order: TurnOrder, x: i16, y: i16, z: i16) -> Turn {
    Turn { order, x, y, z }
}

/// A matrix with these turning rows and no translation.
fn matrix(rows: Rows) -> Matrix {
    Matrix::new(rows.map(|[x, y, z]| [x, y, z, 0]))
}

/// The turn about the axis named `axis` through `quarters` quarter turns, in whole numbers.
fn quarter_turn(axis: char, quarters: i16) -> Rows {
    let (s, c) = [(0, 1), (1, 0), (0, -1), (-1, 0)][usize::from(quarters.rem_euclid(4).cast_unsigned())];
    match axis {
        'X' => [[1, 0, 0], [0, c, -s], [0, s, c]],
        'Y' => [[c, 0, s], [0, 1, 0], [-s, 0, c]],
        _ => [[c, -s, 0], [s, c, 0], [0, 0, 1]],
    }
}

/// `a × b` in whole numbers.
fn times(a: &Rows, b: &Rows) -> Rows {
    a.map(|row| std::array::from_fn(|column| (0..3).map(|k| row[k] * b[k][column]).sum()))
}

#[test]
fn there_are_seven_orders() {
    assert_eq!(TurnOrder::ALL.len(), 7);
    assert_eq!(TurnOrder::try_from(2), Ok(TurnOrder::Zxy));
    assert_eq!(
        TurnOrder::try_from(7).unwrap_err().to_string(),
        "turn order 7 does not exist"
    );
}

#[test]
fn a_single_turn_is_its_sine_and_cosine_about_one_axis() {
    let trig = trig();
    let (s, c) = (6_400, 59_136);
    assert_eq!(
        turn(TurnOrder::Xyz, 100, 0, 0).matrix(&trig),
        matrix([[Fixed::ONE.0, 0, 0], [0, c, -s], [0, s, c]])
    );
    assert_eq!(
        turn(TurnOrder::Xyz, 0, 100, 0).matrix(&trig),
        matrix([[c, 0, s], [0, Fixed::ONE.0, 0], [-s, 0, c]])
    );
    assert_eq!(
        turn(TurnOrder::Xyz, 0, 0, 100).matrix(&trig),
        matrix([[c, -s, 0], [s, c, 0], [0, 0, Fixed::ONE.0]])
    );
    assert_eq!(turn(TurnOrder::Yzx, 0, 0, 0).matrix(&trig), Matrix::IDENTITY);
}

#[test]
fn an_angle_is_read_at_its_low_12_bits() {
    let trig = trig();
    let at = |z: i16| turn(TurnOrder::Zyx, 0, 0, z).matrix(&trig);
    assert_eq!(at(4_096 + 100), at(100));
    assert_eq!(at(-1_024), at(3_072));
    assert_eq!(at(4_096), Matrix::IDENTITY);
    assert_eq!(at(-32_768), Matrix::IDENTITY);
}

#[test]
fn each_order_multiplies_its_turns_as_the_table_has_them() {
    const PRODUCTS: [(TurnOrder, &str, &str); 6] = [
        (TurnOrder::Zyx, "ZYX", "XYZ"),
        (TurnOrder::Yzx, "YZX", "XZY"),
        (TurnOrder::Zxy, "ZXY", "YXZ"),
        (TurnOrder::Xzy, "XZY", "YZX"),
        (TurnOrder::Yxz, "YXZ", "ZXY"),
        (TurnOrder::Xyz, "XYZ", "ZYX"),
    ];
    let trig = trig();
    let quarters = |x: i16, y: i16, z: i16| Turn {
        order: TurnOrder::Zyx,
        x: x * 1_024,
        y: y * 1_024,
        z: z * 1_024,
    };
    let expected = |axes: &str, [x, y, z]: [i16; 3]| {
        let turns: Vec<Rows> = axes
            .chars()
            .map(|axis| match axis {
                'X' => quarter_turn(axis, x),
                'Y' => quarter_turn(axis, y),
                _ => quarter_turn(axis, z),
            })
            .collect();
        let product = times(&times(&turns[0], &turns[1]), &turns[2]);
        matrix(product.map(|row| row.map(|entry| entry * Fixed::ONE.0)))
    };
    for (order, forwards, inverse) in PRODUCTS {
        for [x, y, z] in (0..64).map(|n: i16| [n % 4, n / 4 % 4, n / 16]) {
            let turn = Turn {
                order,
                ..quarters(x, y, z)
            };
            assert_eq!(
                turn.matrix(&trig),
                expected(forwards, [x, y, z]),
                "{order:?} {x} {y} {z}"
            );
            assert_eq!(
                turn.inverse(&trig),
                expected(inverse, [-x, -y, -z]),
                "{order:?} inverse {x} {y} {z}"
            );
        }
    }
}

#[test]
fn order_6_turns_about_y_twice() {
    let trig = trig();
    let whole = |rows: Rows| matrix(rows.map(|row| row.map(|entry| entry * Fixed::ONE.0)));
    for [x, y, z] in (0..64).map(|n: i16| [n % 4, n / 4 % 4, n / 16]) {
        let turn = turn(TurnOrder::Yxy, x * 1_024, y * 1_024, z * 1_024);
        let product = |x, y, z| {
            let first = times(&quarter_turn('Y', y), &quarter_turn('X', x));
            whole(times(&first, &quarter_turn('Y', z)))
        };
        assert_eq!(turn.matrix(&trig), product(x, y, -z), "{x} {y} {z}");
        assert_eq!(turn.inverse(&trig), product(-x, -y, z), "inverse {x} {y} {z}");
    }
}

#[test]
fn every_product_of_two_entries_is_rounded_on_its_own() {
    // With a sine of 384 and a cosine of 65,152: 384 × 384 / 65,536 is 2.25, 384 × 65,152 /
    // 65,536 is 381.75 and 65,152 × 65,152 / 65,536 is 64,770.25.
    assert_eq!(
        turn(TurnOrder::Xyz, 6, 6, 0).matrix(&trig()),
        matrix([[65_152, 0, 384], [2, 65_152, -382], [-382, 384, 64_770]])
    );
}

#[test]
fn order_2_applies_its_z_turn_when_the_x_angle_is_0() {
    let trig = trig();
    let quarter = 1_024;
    assert_eq!(
        turn(TurnOrder::Zxy, 0, quarter, quarter).matrix(&trig),
        matrix([[0, -Fixed::ONE.0, 0], [0, 0, Fixed::ONE.0], [-Fixed::ONE.0, 0, 0]])
    );
    assert_eq!(
        turn(TurnOrder::Zxy, 0, 0, quarter).matrix(&trig),
        matrix([[0, -Fixed::ONE.0, 0], [Fixed::ONE.0, 0, 0], [0, 0, Fixed::ONE.0]])
    );
}

#[test]
fn the_inverse_of_order_2_applies_its_z_turn_when_the_x_and_y_angles_are_0() {
    let trig = trig();
    assert_eq!(
        turn(TurnOrder::Zxy, 0, 0, 1_024).inverse(&trig),
        matrix([[0, Fixed::ONE.0, 0], [-Fixed::ONE.0, 0, 0], [0, 0, Fixed::ONE.0]])
    );
    assert_eq!(
        turn(TurnOrder::Zxy, 0, 0, 100).inverse(&trig),
        matrix([[59_136, 6_400, 0], [-6_400, 59_136, 0], [0, 0, Fixed::ONE.0]])
    );
}
