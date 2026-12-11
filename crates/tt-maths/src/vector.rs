//! Vectors of three 16.16 parts as the original measures and scales them: lengths, unit
//! vectors, quotients and the dot and cross products.

use tt_formats::Fixed;

use crate::float::{UNIT, float_term, rounded, single, truncated};

/// A whole-number square root times 256, as the game makes a length of a square over
/// 65,536. A square below 0 has a root of 0.
#[must_use]
pub fn root(square: i64) -> i32 {
    let root = u64::try_from(square).unwrap_or(0).isqrt();
    i32::try_from(root.saturating_mul(256)).unwrap_or(i32::MAX)
}

/// The length of a vector: x and y are rounded to single precision before they are squared
/// and z is not, the squares are added in double precision, and the sum over 65,536 is
/// [`truncated`] before its [`root`] is taken.
#[must_use]
pub fn length([x, y, z]: [i32; 3]) -> i32 {
    let (x, y, z) = (single(x), single(y), f64::from(z));
    let squares = x * x + y * y + z * z;
    root(i64::from(truncated(squares / UNIT)))
}

/// The length of a pair: each square a [`float_term`], the two added with wrapping, and the
/// whole-number square root of the sum times 256. A sum below 0 has a length of 0.
#[must_use]
pub fn length_2d(a: i32, b: i32) -> i32 {
    let sum = float_term(a, a).wrapping_add(float_term(b, b));
    let root = u32::try_from(sum).unwrap_or(0).isqrt();
    i32::try_from(root).unwrap_or(i32::MAX).wrapping_mul(256)
}

/// Each part of `vector` over `by`, a 16.16 number: both rounded to single precision, the
/// quotient times 65,536 in double precision, then [`rounded`].
#[must_use]
pub fn over(vector: [i32; 3], by: i32) -> [i32; 3] {
    vector.map(|part| rounded(single(part) / single(by) * UNIT))
}

/// The dot product of two vectors over 65,536, in 64 bits and cut toward 0.
#[must_use]
pub fn dot(a: [i32; 3], b: [i32; 3]) -> i64 {
    let sum: i64 = a.iter().zip(b).map(|(a, b)| i64::from(*a) * i64::from(b)).sum();
    sum / i64::from(Fixed::ONE.0)
}

/// The cross product of two vectors over 65,536, each part worked in 64 bits and cut toward 0
/// as [`dot`] is, and held to `i32::MAX` when it does not fit.
#[must_use]
pub fn cross(a: [i32; 3], b: [i32; 3]) -> [i32; 3] {
    let part = |first: usize, second: usize| {
        let product = i64::from(a[first]) * i64::from(b[second]) - i64::from(a[second]) * i64::from(b[first]);
        i32::try_from(product / i64::from(Fixed::ONE.0)).unwrap_or(i32::MAX)
    };
    [part(1, 2), part(2, 0), part(0, 1)]
}

/// A vector's direction as a unit vector, with its [`length`]: each part over the length
/// rounded to single precision, times 65,536 in double precision, then [`rounded`]. A vector
/// of no length is given back as it is. From sine 182 of the table this makes the nine
/// vectors of the slope push table.
#[must_use]
pub fn unit(vector: [i32; 3]) -> ([i32; 3], i32) {
    let length = length(vector);
    if length == 0 {
        return (vector, 0);
    }
    let by = single(length);
    (vector.map(|part| rounded(f64::from(part) / by * UNIT)), length)
}
