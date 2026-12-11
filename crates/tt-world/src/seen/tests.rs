use tt_formats::Fixed;
use tt_formats::Parse as _;
use tt_formats::trig::{TURN, TrigTable};
use tt_maths::{Matrix, Turn, TurnOrder};

use super::{angles, angles_of_order_0, angles_under, inverse};
use crate::object::Pose;

const ONE: i32 = 65_536;

/// Trig tables with the sines of a true circle and the arcsine of each 127th, rounded down
/// and held to 1,023. The other inverse tables are zeros.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "each value is a whole number its type has room for"
)]
fn circle() -> TrigTable {
    use std::f64::consts::TAU;

    let turn = f64::from(u16::try_from(TURN).unwrap());
    let last = u8::try_from(TrigTable::INVERSE_SCALE).unwrap();
    let mut item: Vec<u8> = (0..u16::try_from(TrigTable::SINE_ENTRIES).unwrap())
        .map(|entry| (f64::from(entry) / turn * TAU).sin())
        .flat_map(|sine| ((sine * f64::from(ONE)).round() as i32).to_le_bytes())
        .collect();
    for entry in 0..=last {
        let angle = (f64::from(entry) / f64::from(last)).asin() / TAU * turn;
        item.extend((angle as u16).min(1_023).to_le_bytes());
    }
    item.resize(TrigTable::BYTES, 0);
    TrigTable::parse(&item).unwrap()
}

fn turn(order: TurnOrder, [x, y, z]: [i16; 3]) -> Turn {
    Turn { order, x, y, z }
}

/// How far apart two angles are round the turn.
fn apart(a: i16, b: i16) -> i16 {
    let turn = i16::try_from(TURN).unwrap();
    let difference = (a - b).rem_euclid(turn);
    difference.min(turn - difference)
}

#[test]
fn the_angles_of_a_matrix_are_near_those_of_the_order_2_turn_that_built_it() {
    let trig = circle();
    let turns = [
        [0, 0, 0],
        [0, 300, 0],
        [0, 3_000, 0],
        [100, 0, 3_896],
        [37, 1_500, 250],
        [3_496, 2_096, 900],
        [700, 700, 2_196],
    ];
    for built in turns {
        let found = angles(&turn(TurnOrder::Zxy, built).matrix(&trig), &trig);
        assert_eq!(found.order, TurnOrder::Zxy);
        for (found, built) in [found.x, found.y, found.z].into_iter().zip(built) {
            assert!((0..4_096).contains(&found), "{found} for {built:?}");
            assert!(apart(found, built) <= 20, "{found} for {built:?}");
        }
    }
}

#[test]
fn the_angles_of_order_0_are_read_from_the_top_row_and_the_z_column() {
    let trig = circle();
    for built in [[0, 0, 0], [0, 300, 0], [0, 0, 700], [250, 0, 0], [0, 3_000, 0]] {
        let matrix = turn(TurnOrder::Zyx, built).matrix(&trig);
        let found = angles_of_order_0(&matrix, &trig);
        assert_eq!(found.order, TurnOrder::Zyx);
        let probe = [found.x, found.y, found.z];
        assert!(
            probe.iter().all(|angle| (0..4_096).contains(angle)),
            "{probe:?} for {built:?}"
        );
    }
    let level = angles_of_order_0(&Matrix::IDENTITY, &trig);
    assert_eq!(
        (level.x, level.y, level.z),
        (0, 1_025, 0),
        "the routine does not give an order 0 turn its own angles back"
    );
    let kept = turn(TurnOrder::Yxz, [7, 8, 9]);
    let matrix = turn(TurnOrder::Zxy, [100, 200, 300]).matrix(&trig);
    assert_eq!(
        angles_under(kept, &matrix, &trig),
        kept,
        "another order keeps its angles"
    );
    assert_eq!(
        angles_under(turn(TurnOrder::Zxy, [0; 3]), &matrix, &trig),
        angles(&matrix, &trig)
    );
    assert_eq!(
        angles_under(turn(TurnOrder::Zyx, [0; 3]), &matrix, &trig),
        angles_of_order_0(&matrix, &trig)
    );
}

#[test]
fn an_angle_is_an_entry_of_the_arcsine_table() {
    let trig = circle();
    let level = |y: i16| {
        let found = angles(&turn(TurnOrder::Zxy, [0, y, 0]).matrix(&trig), &trig);
        (found.x, found.y, found.z)
    };
    assert_eq!(level(0), (0, 0, 0));
    assert_eq!(level(300), (0, 297, 0), "the 56th entry of 127");
    assert_eq!(
        level(1_024),
        (0, 1_025, 0),
        "with nothing along z the table's last entry is taken from the half turn"
    );
    assert_eq!(level(2_048), (0, 2_048, 0));
    assert_eq!(level(3_072), (0, 3_073, 0));
    assert_eq!(level(4_000), (0, 4_004, 0));
}

#[test]
fn an_own_matrix_undone_takes_the_object_back_to_the_start() {
    let trig = circle();
    let pose = Pose {
        position: [5 * ONE, 8 * ONE, 3 * ONE].map(Fixed),
        turn: turn(TurnOrder::Yxy, [0, 1_024, 0]),
    };
    let own = pose
        .turn
        .matrix(&trig)
        .with_translation(pose.position.map(|part| part.0));
    let back = inverse(&pose, &trig).product(&own);
    assert_eq!(back, Matrix::IDENTITY);
    let level = Pose {
        turn: turn(TurnOrder::Zxy, [0; 3]),
        ..pose
    };
    assert_eq!(
        inverse(&level, &trig).translation(),
        [-5 * ONE, -8 * ONE, -3 * ONE]
    );
}
