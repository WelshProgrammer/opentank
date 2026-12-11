//! The matrix of an object's turn: the product of three turns that the original
//! builds from a turn order and three angles, without its short cuts for [`TurnOrder::Zxy`].

#[cfg(test)]
mod tests;

use tt_formats::Fixed;
use tt_formats::level::{StoredTurn, TurnOrder};
use tt_formats::trig::TrigTable;

use crate::float::float_term;
use crate::matrix::Matrix;

/// An axis a turn goes about, and the angle of a [`Turn`] with that name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Axis {
    X,
    Y,
    Z,
}

/// The turning part of a matrix.
type Rows = [[i32; 3]; 3];

impl Axis {
    /// The turn about this axis through `angle`, with the sine and the cosine read from the
    /// table at the angle's low 12 bits.
    fn turn(self, trig: &TrigTable, angle: i16) -> Rows {
        let angle = usize::from(angle.cast_unsigned());
        let (s, c) = (trig.sin(angle).0, trig.cos(angle).0);
        match self {
            Self::X => [[Fixed::ONE.0, 0, 0], [0, c, s.wrapping_neg()], [0, s, c]],
            Self::Y => [[c, 0, s], [0, Fixed::ONE.0, 0], [s.wrapping_neg(), 0, c]],
            Self::Z => [[c, s.wrapping_neg(), 0], [s, c, 0], [0, 0, Fixed::ONE.0]],
        }
    }
}

/// One turn of a product: about an axis, through one of the three angles or its negation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Factor {
    about: Axis,
    angle: Axis,
    negated: bool,
}

impl Factor {
    /// The turn about `axis` through the angle of the same name.
    const fn about(axis: Axis) -> Self {
        Self {
            about: axis,
            angle: axis,
            negated: false,
        }
    }

    const X: Self = Self::about(Axis::X);
    const Y: Self = Self::about(Axis::Y);
    const Z: Self = Self::about(Axis::Z);

    /// The turn about y through the z angle negated, which ends [`TurnOrder::Yxy`].
    const Y_BY_MINUS_Z: Self = Self {
        about: Axis::Y,
        angle: Axis::Z,
        negated: true,
    };
}

/// Which way a matrix turns.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Sense {
    Forwards,
    Inverse,
}

/// The three turns of each order's product, and of its product with the inverse flag, where
/// every angle is negated as well. [`TurnOrder::Yxy`] keeps its turns in place for the inverse
/// and the others swap the first and the last.
const PRODUCTS: [[[Factor; 3]; 2]; TurnOrder::ALL.len()] = {
    const X: Factor = Factor::X;
    const Y: Factor = Factor::Y;
    const Z: Factor = Factor::Z;
    const Y_Z: Factor = Factor::Y_BY_MINUS_Z;
    [
        [[Z, Y, X], [X, Y, Z]],
        [[Y, Z, X], [X, Z, Y]],
        [[Z, X, Y], [Y, X, Z]],
        [[X, Z, Y], [Y, Z, X]],
        [[Y, X, Z], [Z, X, Y]],
        [[X, Y, Z], [Z, Y, X]],
        [[Y, X, Y_Z], [Y, X, Y_Z]],
    ]
};

/// The three turns of the product of `order`.
fn product_of(order: TurnOrder, sense: Sense) -> [Factor; 3] {
    let [forwards, inverse] = PRODUCTS[order as usize];
    match sense {
        Sense::Forwards => forwards,
        Sense::Inverse => inverse,
    }
}

/// An object's turn: an order and three angles that count 4,096 to the turn.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub struct Turn {
    /// The order the three turns are multiplied in.
    pub order: TurnOrder,
    /// The angle about x.
    pub x: i16,
    /// The angle about y.
    pub y: i16,
    /// The angle about z, or the second angle about y in [`TurnOrder::Yxy`].
    pub z: i16,
}

impl Turn {
    /// The matrix of the turn: the product the original builds without its inverse flag. The
    /// translation is 0.
    ///
    /// Each single turn takes its sine and cosine from `trig`, and two turns are multiplied
    /// with every product of two entries rounded on its own in single-precision floats.
    ///
    /// All three turns are multiplied whatever the angles. For [`TurnOrder::Zxy`] the original
    /// leaves the z turn out when the x angle is stored as 0 and the y angle is not.
    #[must_use]
    pub fn matrix(&self, trig: &TrigTable) -> Matrix {
        self.build(trig, Sense::Forwards)
    }

    /// The matrix of the turn undone: the product the original builds with its inverse flag,
    /// where every angle is negated and the turns are multiplied in the inverse's order.
    ///
    /// All three turns are multiplied whatever the angles. For [`TurnOrder::Zxy`] the original
    /// gives the identity when the x and y angles are both stored as 0, whatever the z angle.
    #[must_use]
    pub fn inverse(&self, trig: &TrigTable) -> Matrix {
        self.build(trig, Sense::Inverse)
    }

    fn build(&self, trig: &TrigTable, sense: Sense) -> Matrix {
        let [first, second, third] =
            product_of(self.order, sense).map(|factor| self.single(trig, factor, sense));
        let rows = product(&product(&first, &second), &third);
        Matrix::new(rows.map(|[x, y, z]| [x, y, z, 0]))
    }

    /// One turn of a product.
    fn single(&self, trig: &TrigTable, factor: Factor, sense: Sense) -> Rows {
        let angle = match factor.angle {
            Axis::X => self.x,
            Axis::Y => self.y,
            Axis::Z => self.z,
        };
        let negated = factor.negated != (sense == Sense::Inverse);
        let angle = if negated { angle.wrapping_neg() } else { angle };
        factor.about.turn(trig, angle)
    }
}

impl From<StoredTurn> for Turn {
    /// The turn a level's record gives an object: its order and its three angles as they are.
    fn from(stored: StoredTurn) -> Self {
        let [x, y, z] = stored.angles;
        Self {
            order: stored.order,
            x,
            y,
            z,
        }
    }
}

/// `a × b`, each entry the sum of three float terms. The original multiplies by one turn of a
/// known axis at a time and leaves out the terms that are 0, which gives the same numbers.
fn product(a: &Rows, b: &Rows) -> Rows {
    a.map(|row| {
        std::array::from_fn(|column| {
            row.iter()
                .zip(b)
                .fold(0_i32, |sum, (a, b)| sum.wrapping_add(float_term(*a, b[column])))
        })
    })
}
