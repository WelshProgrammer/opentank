//! The original's float arithmetic on whole numbers: values loaded into the FPU, multiplied or
//! divided in double precision, stored as single-precision floats and converted back to whole
//! numbers.
//!
//! Which operand is rounded to single precision before a product, and that a result is
//! rounded to single precision before it is rounded to a whole number, are part of each
//! formula. The helpers keep that order, and the names of the products say which operand is
//! single.

#[cfg(test)]
mod tests;

use tt_formats::Fixed;

/// 1.0 in 16.16, as a float.
pub(crate) const UNIT: f64 = Fixed::ONE.0 as f64;

/// `value` rounded to a single-precision float, to nearest with ties to even, as the original
/// loads a 32-bit whole number it has stored as a float.
#[must_use]
pub fn single(value: i32) -> f64 {
    #[expect(
        clippy::cast_precision_loss,
        reason = "rounding to a single-precision float is the rule"
    )]
    let single = value as f32;
    f64::from(single)
}

/// A whole number from a float as the original's rounding routine makes it: the value rounded
/// to a single-precision float, and that float rounded to nearest with ties to even. A value
/// that does not fit in 32 bits, an infinity or no number at all gives −2,147,483,648.
#[must_use]
pub fn rounded(value: f64) -> i32 {
    #[expect(
        clippy::cast_possible_truncation,
        reason = "the routine takes a single-precision float"
    )]
    let nearest = f64::from(value as f32).round_ties_even();
    if (f64::from(i32::MIN)..=f64::from(i32::MAX)).contains(&nearest) {
        #[expect(
            clippy::cast_possible_truncation,
            reason = "the value is whole and within 32 bits"
        )]
        let whole = nearest as i32;
        whole
    } else {
        i32::MIN
    }
}

/// A whole number from a float as the original's C cast makes it: the value cut toward 0 to a
/// 64-bit integer, of which the low 32 bits are kept. A value past 32 bits wraps, and one that
/// does not fit in 64 bits, an infinity or no number at all gives 0.
#[must_use]
pub fn truncated(value: f64) -> i32 {
    const BEYOND_64_BITS: f64 = 9_223_372_036_854_775_808.0;
    if value.abs() < BEYOND_64_BITS {
        #[expect(
            clippy::cast_possible_truncation,
            reason = "cutting toward 0 and keeping the low 32 bits is the rule"
        )]
        let low = value as i64 as i32;
        low
    } else {
        0
    }
}

/// `a × b / 65,536` with neither operand rounded first: the product and the quotient in
/// double precision, then [`rounded`]. The view's translation and the turn matrices are sums
/// of such terms, each rounded on its own, and the original scales each part of a vector this
/// way.
#[must_use]
pub fn float_term(a: i32, b: i32) -> i32 {
    rounded(f64::from(a) * f64::from(b) / UNIT)
}

/// `a / b` as a 16.16 value: the quotient of the two whole numbers in double precision, times
/// 65,536, then [`rounded`]. A `b` of 0 gives −2,147,483,648.
#[must_use]
pub fn float_ratio(a: i32, b: i32) -> i32 {
    rounded(f64::from(a) / f64::from(b) * UNIT)
}

/// `a × b / 65,536` with `b` rounded to a single-precision float first and `a` taken whole,
/// then [`rounded`].
#[must_use]
pub fn float_term_by_single(a: i32, b: i32) -> i32 {
    rounded(f64::from(a) * single(b) / UNIT)
}

/// `a × b / 65,536` with both operands rounded to single-precision floats first, then
/// [`rounded`].
#[must_use]
pub fn float_term_of_singles(a: i32, b: i32) -> i32 {
    rounded(single(a) * single(b) / UNIT)
}
