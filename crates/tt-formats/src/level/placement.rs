//! Where a record of the object section puts its object and how it turns it.

use crate::fixed::Fixed;
use crate::raw::{Unknown, raw_enum};
use crate::record::Fields;

/// A position in map points: x, height and z, as a record holds them.
pub type Position = [Fixed; 3];

raw_enum! {
    /// The order an object's three turns are multiplied in. The last turn of a product is the
    /// first applied to the model.
    #[derive(serde::Serialize, serde::Deserialize)]
    pub enum TurnOrder(u32) as "turn order" {
        /// Z × Y × X.
        Zyx = 0,
        /// Y × Z × X.
        Yzx = 1,
        /// Z × X × Y, the order the tank parts use.
        Zxy = 2,
        /// X × Z × Y.
        Xzy = 3,
        /// Y × X × Z.
        Yxz = 4,
        /// X × Y × Z.
        Xyz = 5,
        /// Y × X × Y: about y through the y angle, about x, then about y again through the z
        /// angle negated.
        Yxy = 6,
    }
}

/// A turn as a record holds it: 10 bytes that the game stores in the new object as they are.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct StoredTurn {
    /// The turn order. The game knows orders 0 to 6, and any other is an error.
    pub order: TurnOrder,
    /// The x, y and z angles, 4,096 to the turn.
    pub angles: [i16; 3],
}

impl StoredTurn {
    /// The size of a turn in a record.
    const BYTES: usize = 10;

    const ORDER_AT: usize = 0;
    const X_AT: usize = 4;
    const Y_AT: usize = 6;
    const Z_AT: usize = 8;

    fn read(bytes: [u8; Self::BYTES]) -> Result<Self, Unknown> {
        Ok(Self {
            order: TurnOrder::try_from(bytes.u32_at::<{ Self::ORDER_AT }>())?,
            angles: [
                bytes.i16_at::<{ Self::X_AT }>(),
                bytes.i16_at::<{ Self::Y_AT }>(),
                bytes.i16_at::<{ Self::Z_AT }>(),
            ],
        })
    }
}

/// A position and the turn that follows it, which every record that places an object holds
/// together: 22 bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Placement {
    /// Where the object goes.
    pub position: Position,
    /// How it is turned.
    pub turn: StoredTurn,
}

impl Placement {
    /// The size of a placement in a record.
    pub(super) const BYTES: usize = 22;

    const X_AT: usize = 0;
    const HEIGHT_AT: usize = 4;
    const Z_AT: usize = 8;
    const TURN_AT: usize = 12;

    /// Reads a placement, or gives [`Unknown`] for a turn order above 6.
    pub(super) fn read(bytes: [u8; Self::BYTES]) -> Result<Self, Unknown> {
        Ok(Self {
            position: [
                bytes.fixed_at::<{ Self::X_AT }>(),
                bytes.fixed_at::<{ Self::HEIGHT_AT }>(),
                bytes.fixed_at::<{ Self::Z_AT }>(),
            ],
            turn: StoredTurn::read(bytes.bytes_at::<{ Self::TURN_AT }, { StoredTurn::BYTES }>())?,
        })
    }
}
