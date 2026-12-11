//! The game's matrices: twelve 16.16 values in three rows of four.

#[cfg(test)]
mod tests;

use tt_formats::Fixed;

use crate::float::{float_term, float_term_by_single};

/// What each factor of a product is divided by, rounding down, before the two are multiplied.
/// The original shifts both right 8 bits and keeps the sign, so two 16.16 factors
/// give a 16.16 product.
const FACTOR_UNIT: i32 = 256;

/// A 16.16 value as a factor: divided by 256 and rounded down.
#[must_use]
pub fn factor(value: i32) -> i32 {
    value.div_euclid(FACTOR_UNIT)
}

/// A point's x and z turned about y by `angle`, as the original turns them, with
/// `sin` and `cos` the sine and cosine of the angle's low 12 bits. An angle of 0 changes
/// nothing.
///
/// x becomes x × cos + sin × z and z becomes z × cos − x × sin, each product divided by
/// 65,536 and rounded as [`float_term`] rounds. The routine rounds z to a single-precision
/// float before it multiplies ([`float_term_by_single`]); x goes in whole.
#[must_use]
pub fn turn_about_y((x, z): (i32, i32), angle: i16, (sin, cos): (i32, i32)) -> (i32, i32) {
    if angle == 0 {
        return (x, z);
    }
    (
        float_term(x, cos).wrapping_add(float_term_by_single(sin, z)),
        float_term_by_single(cos, z).wrapping_sub(float_term(x, sin)),
    )
}

/// A matrix in 16.16 fixed point. The first three columns of each row turn and scale, and the
/// fourth is a translation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub struct Matrix([[i32; Self::COLUMNS]; Self::ROWS]);

impl Matrix {
    /// Rows in a matrix.
    pub const ROWS: usize = 3;

    /// Values in a row.
    pub const COLUMNS: usize = 4;

    /// The column that holds the translation.
    pub const TRANSLATION: usize = 3;

    /// The matrix that leaves a point where it is, which the game keeps ready, written at a
    /// level's set-up.
    pub const IDENTITY: Self = Self([
        [Fixed::ONE.0, 0, 0, 0],
        [0, Fixed::ONE.0, 0, 0],
        [0, 0, Fixed::ONE.0, 0],
    ]);

    /// A matrix from its rows.
    #[must_use]
    pub const fn new(rows: [[i32; Self::COLUMNS]; Self::ROWS]) -> Self {
        Self(rows)
    }

    /// The rows.
    #[must_use]
    pub const fn rows(&self) -> &[[i32; Self::COLUMNS]; Self::ROWS] {
        &self.0
    }

    /// The translation: the fourth value of each row.
    #[must_use]
    pub fn translation(&self) -> [i32; Self::ROWS] {
        self.0.map(|row| row[Self::TRANSLATION])
    }

    /// The same turn and scale with `translation` in the fourth column, which is how the
    /// original makes an object's own matrix of its turn and its position, starting from the
    /// translation alone.
    #[must_use]
    pub fn with_translation(&self, translation: [i32; Self::ROWS]) -> Self {
        let mut rows = self.0;
        for (row, value) in rows.iter_mut().zip(translation) {
            row[Self::TRANSLATION] = value;
        }
        Self(rows)
    }

    /// `self × other` as the original works it out: every factor is first divided
    /// by 256 and rounded down, the sums wrap at 32 bits, and the translation of `self` is added
    /// whole to the fourth column.
    #[must_use]
    pub fn product(&self, other: &Self) -> Self {
        Self(self.0.map(|row| {
            std::array::from_fn(|column| {
                let sum = row.iter().zip(&other.0).fold(0_i32, |sum, (a, b)| {
                    sum.wrapping_add(factor(*a).wrapping_mul(factor(b[column])))
                });
                if column == Self::TRANSLATION {
                    row[column].wrapping_add(sum)
                } else {
                    sum
                }
            })
        }))
    }

    /// `self × other` on the first three columns alone, as the original works
    /// it out: every factor divided by 256 and rounded down, with sums that wrap at 32
    /// bits. The original reads no fourth column and leaves the one its output had; here it
    /// is 0.
    #[must_use]
    pub fn turn_product(&self, other: &Self) -> Self {
        Self(self.0.map(|row| {
            std::array::from_fn(|column| {
                if column == Self::TRANSLATION {
                    return 0;
                }
                row.iter().zip(&other.0).fold(0_i32, |sum, (a, b)| {
                    sum.wrapping_add(factor(*a).wrapping_mul(factor(b[column])))
                })
            })
        }))
    }
}
