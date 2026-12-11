//! What a tank keeps of an attack: the order as it came in, the targets asked for and the
//! targets its weapons have.

use crate::object::NO_OBJECT;

/// An attack order, as it came in or as it is carried out. Mode 2, which does nothing, is
/// never kept.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum Attack {
    /// A place, from [`OrderKind::AttackPlace`](crate::order::OrderKind::AttackPlace).
    Place([i32; 3]),
    /// An object, from [`OrderKind::AttackObject`](crate::order::OrderKind::AttackObject), by
    /// its number, with the byte the order carried.
    Object {
        /// The object's number.
        target: u16,
        /// With 0 an attack on a tank nobody owns is given up, and any other value lets it go
        /// on. Only 0 and 1 are known to be given.
        ownerless: u8,
    },
}

impl Attack {
    /// The `ownerless` byte of an attack that is given up on a tank nobody owns: a click
    /// without the target button and every attack a trigger orders give it.
    pub const SPARES_OWNERLESS: u8 = 0;
    /// The `ownerless` byte a click with the target button gives: the attack goes on against
    /// a tank nobody owns.
    pub const ATTACKS_OWNERLESS: u8 = 1;
}

impl Default for Attack {
    /// A record of zeros: the place (0, 0, 0).
    fn default() -> Self {
        Self::Place([0; 3])
    }
}

/// One of the two halves of a set of targets. Sort 2, nothing, is never kept.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum Half {
    /// A place (sort 0).
    Place([i32; 3]),
    /// An object, by its number (sort 1).
    Object(u16),
}

impl Default for Half {
    /// A record of zeros: the place (0, 0, 0).
    fn default() -> Self {
        Self::Place([0; 3])
    }
}

impl Half {
    /// The half that names no object.
    pub const NONE: Self = Self::Object(NO_OBJECT);

    /// The half as an object number, which engaging reads whatever the sort. A place gives
    /// the low 16 bits of its x.
    #[must_use]
    pub fn word(self) -> u16 {
        match self {
            Self::Object(number) => number,
            Self::Place([x, ..]) => {
                let [low, high, ..] = x.to_le_bytes();
                u16::from_le_bytes([low, high])
            }
        }
    }
}

/// A set of targets, asked for or held.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, serde::Serialize, serde::Deserialize)]
pub struct Targets {
    /// The first half.
    pub first: Half,
    /// The second half.
    pub second: Half,
}

impl Targets {
    /// No object in either half, as clearing the targets held leaves them.
    pub const NONE: Self = Self {
        first: Half::NONE,
        second: Half::NONE,
    };
}
