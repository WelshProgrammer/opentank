//! The game's 16.16 fixed point numbers.

use std::fmt;

/// A signed 32-bit fixed point number with 16 fraction bits, so 65,536 is 1.0.
#[derive(
    Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, serde::Serialize, serde::Deserialize,
)]
pub struct Fixed(pub i32);

impl Fixed {
    /// Bits after the binary point.
    pub const FRACTION_BITS: u32 = 16;

    /// 1.0.
    pub const ONE: Self = Self(1 << Self::FRACTION_BITS);

    /// 0.0.
    pub const ZERO: Self = Self(0);

    /// The value from its four little-endian bytes.
    #[must_use]
    pub fn from_le_bytes(bytes: [u8; 4]) -> Self {
        Self(i32::from_le_bytes(bytes))
    }

    /// The whole part, rounded towards minus infinity. A position's whole part is the map point
    /// it stands on.
    #[must_use]
    pub fn floor(self) -> i32 {
        self.0.div_euclid(Self::ONE.0)
    }

    /// The fraction left over above [`Fixed::floor`], in 65,536ths.
    #[must_use]
    pub fn fraction(self) -> i32 {
        self.0.rem_euclid(Self::ONE.0)
    }

    /// The nearest `f64`, which holds every 16.16 value exactly.
    #[must_use]
    pub fn to_f64(self) -> f64 {
        f64::from(self.0) / f64::from(Self::ONE.0)
    }
}

impl fmt::Debug for Fixed {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.to_f64())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sixty_five_thousand_five_hundred_and_thirty_six_is_one() {
        assert_eq!(Fixed::from_le_bytes([0, 0, 1, 0]), Fixed::ONE);
        assert!((Fixed::ONE.to_f64() - 1.0).abs() < f64::EPSILON);
        assert!((Fixed(-Fixed::ONE.0 / 2).to_f64() + 0.5).abs() < f64::EPSILON);
        assert_eq!(format!("{:?}", Fixed(3 * Fixed::ONE.0 / 2)), "1.5");
    }
}
