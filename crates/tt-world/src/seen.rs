//! An object's own matrix undone, which one object's matrix as another sees it is made with,
//! and the angles of a matrix under turn orders 2 and 0, which hanging, letting go, taking a
//! part off a tank and sticking go by.

#[cfg(test)]
#[expect(
    clippy::disallowed_methods,
    reason = "the test tables are made from the float sine"
)]
mod tests;

use tt_formats::Fixed;
use tt_formats::trig::{TURN, TrigTable};
use tt_maths::{Matrix, Turn, TurnOrder, arcsine_heading, float_term_of_singles, length_2d};

use crate::object::Pose;

/// An object's own matrix undone: the inverse of its turn times a translation by minus its
/// position, multiplied as the original multiplies matrices.
pub(crate) fn inverse(pose: &Pose, trig: &TrigTable) -> Matrix {
    let back = pose.position.map(|part| part.0.wrapping_neg());
    pose.turn
        .inverse(trig)
        .product(&Matrix::IDENTITY.with_translation(back))
}

/// Two parts of a vector turned by `angle`, as the original turns x and y, and y and z. An angle of
/// 0 changes nothing. With s and c the sine and cosine of the angle's low 12 bits, the first part
/// becomes c × first − second × s and the second becomes second × c + s × first, each product a
/// [`float_term_of_singles`].
pub(crate) fn turned((first, second): (i32, i32), angle: i16, trig: &TrigTable) -> (i32, i32) {
    if angle == 0 {
        return (first, second);
    }
    let entry = usize::from(angle.cast_unsigned()) % TURN;
    let (sin, cos) = (trig.sin(entry).0, trig.cos(entry).0);
    (
        float_term_of_singles(cos, first).wrapping_sub(float_term_of_singles(second, sin)),
        float_term_of_singles(second, cos).wrapping_add(float_term_of_singles(sin, first)),
    )
}

/// The turn of order 2 whose angles are read from the turning part of `matrix`, each from 0
/// to 4,095.
///
/// Each angle is a heading: z of two values of the y column, x of that column's length across and
/// its part along y, and y of the z column after it has been turned back by z and then by x. The
/// heading's index into the arcsine table is held to the table's 128 entries.
pub(crate) fn angles(matrix: &Matrix, trig: &TrigTable) -> Turn {
    let m = matrix.rows();
    let heading = |a: i32, b: i32, length: i32| arcsine_heading(a, b, length, trig).cast_signed();
    let length = length_2d(m[0][1], m[1][1]);
    let z = heading(m[1][1], m[0][1].wrapping_neg(), length);
    let x = heading(length, m[2][1], Fixed::ONE.0);
    let (across, up) = turned((m[0][2], m[1][2]), z.wrapping_neg(), trig);
    let (_, along) = turned((up, m[2][2]), x.wrapping_neg(), trig);
    let y = heading(along, across, Fixed::ONE.0);
    Turn {
        order: TurnOrder::Zxy,
        x,
        y,
        z,
    }
}

/// The turn of order 0 whose angles are read from the turning part of `matrix`, each from 0 to
/// 4,095: z of the first two values of the top row, y of that pair's length and the row's third
/// value, and x of the z column after it has been turned back by z and then by y.
pub(crate) fn angles_of_order_0(matrix: &Matrix, trig: &TrigTable) -> Turn {
    let m = matrix.rows();
    let heading = |a: i32, b: i32, length: i32| arcsine_heading(a, b, length, trig).cast_signed();
    let length = length_2d(m[0][1], m[0][0]);
    let z = heading(m[0][0], m[0][1], length);
    let y = heading(m[0][2], length, Fixed::ONE.0);
    let (across, up) = turned((m[0][2], m[1][2]), z.wrapping_neg(), trig);
    let (along, _) = turned((m[2][2], across), y.wrapping_neg(), trig);
    let x = heading(up, along, Fixed::ONE.0);
    Turn {
        order: TurnOrder::Zyx,
        x,
        y,
        z,
    }
}

/// The angles `turn` takes from `matrix`: those of its order for orders 0 and 2, and for any
/// other order the ones it has.
pub(crate) fn angles_under(turn: Turn, matrix: &Matrix, trig: &TrigTable) -> Turn {
    match turn.order {
        TurnOrder::Zyx => angles_of_order_0(matrix, trig),
        TurnOrder::Zxy => angles(matrix, trig),
        _ => turn,
    }
}
