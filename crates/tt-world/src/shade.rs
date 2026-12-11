//! The shade tables an instance's first shade row is set from.

/// One of the 7 shade tables of 32 rows each, named by the tint it gives. A routine that
/// shades an object or an effect stores the table's number, and the first shade row is 32
/// times it. The routines that pick one at random take a number modulo 7.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ShadeTable {
    /// Table 0: black to near white, the shading an instance has unless a routine changes it.
    Plain,
    /// Table 1: dark blue to near white.
    Blue,
    /// Table 2: red to near white.
    Red,
    /// Table 3: yellow to near white.
    Yellow,
    /// Table 4: black to a sandy colour.
    Sand,
    /// Table 5: green to near white.
    Green,
    /// Table 6: grey to near white.
    Grey,
}

impl ShadeTable {
    /// The table's number, which the instance stores.
    #[must_use]
    pub const fn number(self) -> u8 {
        match self {
            Self::Plain => 0,
            Self::Blue => 1,
            Self::Red => 2,
            Self::Yellow => 3,
            Self::Sand => 4,
            Self::Green => 5,
            Self::Grey => 6,
        }
    }

    /// [`ShadeTable::Blue`] when `blue`, and [`ShadeTable::Plain`] otherwise.
    #[must_use]
    pub const fn blue_if(blue: bool) -> Self {
        if blue { Self::Blue } else { Self::Plain }
    }
}
