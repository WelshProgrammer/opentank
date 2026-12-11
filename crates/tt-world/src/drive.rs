//! Driving: what a tank may drive over, the search for a way and following it.

pub mod attack;
pub mod follow;
pub mod mover;
pub mod power;
pub mod route;
pub mod squares;

pub use attack::{Attack, Half, Targets};
pub use follow::{DriveFlags, Driver, EngineChange, Ground, MoveTo, Outcome};
pub use route::{Ring, Route, RouteFlags, Routes, StepTable, Way, search};
pub use squares::{
    Crossing, Entrant, Held, Load, SquareBits, SquareTable, Standing, mask, shut, shut_between, wheel_class,
};

/// The side of the tables of squares: every table has room for a map of 128 by 128.
pub const SIDE: usize = 128;

/// A map square, by its x and z.
pub type Square = (u8, u8);

/// A tank's number among the tank records, which also numbers its route record and marks
/// the squares it holds. It saves and hashes as the bare number.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize, serde::Deserialize)]
#[serde(transparent)]
pub struct TankNumber(u8);

impl TankNumber {
    /// The tank numbered `number`.
    #[must_use]
    pub const fn new(number: u8) -> Self {
        Self(number)
    }

    /// The tank at `index` among the tank records, when it fits in a byte.
    #[must_use]
    pub fn from_index(index: usize) -> Option<Self> {
        u8::try_from(index).ok().map(Self)
    }

    /// The number as the original's records carry it.
    #[must_use]
    pub const fn raw(self) -> u8 {
        self.0
    }

    /// The number as an index.
    #[must_use]
    pub fn index(self) -> usize {
        usize::from(self.0)
    }
}

/// What a map square measures along x and along z: one map point.
const SQUARE: i32 = 65_536;

/// The square the position (`x`, `z`) is on, rounding towards 0. A position off the 256
/// squares a byte holds counts as square 0 on that axis.
#[must_use]
pub fn square_of(x: i32, z: i32) -> Square {
    let square = |value: i32| u8::try_from(value / SQUARE).unwrap_or(0);
    (square(x), square(z))
}

/// The corner of `square` with the least x and z, as a position.
#[must_use]
pub fn corner((x, z): Square) -> (i32, i32) {
    (i32::from(x) * SQUARE, i32::from(z) * SQUARE)
}
