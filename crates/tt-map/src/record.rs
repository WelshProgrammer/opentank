//! The 16-byte record the game keeps for each map point.

#[cfg(test)]
mod tests;

use tt_formats::level::MapPoint;
use tt_formats::tiles::{Ground, GroundFlags, Other, OtherPair, Piece, SquareShape};

use crate::project::ScreenPoint;

/// The ground of one piece of a square: its terrain value and its `other` number, which
/// together pick the tile the piece is drawn from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct PieceGround {
    /// Band × 4 + variant, as [`Ground::terrain`] gives it.
    pub terrain: u8,
    /// The number that picks the tile set within the band.
    pub other: Other,
}

impl PieceGround {
    /// The height band the terrain value names, 0 to 7. The level's bands are 0 to 4.
    #[must_use]
    pub fn band(self) -> u8 {
        self.terrain / Ground::BAND_UNIT
    }
}

/// The record of one map point, laid out as the original's map array has it. A point's
/// record also describes the square the point is the top corner of on screen.
///
/// | Bytes | Meaning |
/// |---|---|
/// | 0 and 1 | the x of the point's screen position, a signed number |
/// | 2 and 3 | the y of the point's screen position, a signed number |
/// | 4 | the height as a signed 6-bit number |
/// | 5 | the height without its sign in the low 6 bits, and a part-o-matic's mark in the top 2 |
/// | 6 | the square's shape in the low 6 bits |
/// | 7 | 0 once the level loader has stored the point |
/// | 8 | the number of the liquid system whose first pool covers the point; 255, none, as stored |
/// | 9 | 0 once the level loader has stored the point |
/// | 10 to 13 | the ground byte of each of the square's four pieces |
/// | 14 and 15 | the `other` numbers of the four pieces, two to a byte |
///
/// A record starts as 16 zero bytes, and a point outside the level's grid keeps them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, serde::Serialize, serde::Deserialize)]
pub struct PointRecord([u8; Self::BYTES]);

impl PointRecord {
    /// Bytes in a record.
    pub const BYTES: usize = 16;

    const SCREEN_X_AT: usize = 0;
    const SCREEN_Y_AT: usize = 2;
    const SIGNED_HEIGHT_AT: usize = 4;
    const HEIGHT_AT: usize = 5;
    const SHAPE_AT: usize = 6;
    /// Where the record keeps the number of the liquid system whose first pool covers the
    /// point, counted from 0 in file order.
    const LIQUID_SYSTEM_AT: usize = 8;
    const GROUND_AT: usize = 10;
    const OTHERS_AT: usize = 14;

    /// The liquid system number the level loader leaves on a point no liquid covers.
    const NO_LIQUID_SYSTEM: u8 = 255;

    /// The value of the lowest bit of the part-o-matic mark in byte 5.
    const MARK_UNIT: u8 = 64;

    /// How many values the shape's 6 bits take.
    const SHAPE_VALUES: u8 = 64;

    /// Pieces whose `other` numbers share a byte.
    const PIECES_PER_OTHER_BYTE: usize = 2;

    /// The record's bytes.
    #[must_use]
    pub fn bytes(&self) -> [u8; Self::BYTES] {
        self.0
    }

    /// The point's screen position, which is where the point's square is drawn: the top left
    /// corner of the 48 columns the square takes.
    #[must_use]
    pub fn screen(&self) -> ScreenPoint {
        let word = |at: usize| i16::from_le_bytes([self.0[at], self.0[at + 1]]);
        ScreenPoint {
            x: word(Self::SCREEN_X_AT),
            y: word(Self::SCREEN_Y_AT),
        }
    }

    /// The point's height, from 0 to 31.
    #[must_use]
    pub fn height(&self) -> u8 {
        self.0[Self::HEIGHT_AT] % Self::MARK_UNIT
    }

    /// The part-o-matic mark of the point, the top 2 bits of byte 5: the machine's number
    /// plus 1 on the points under its ring, and 0 for none.
    #[must_use]
    pub fn machine_mark(&self) -> u8 {
        self.0[Self::HEIGHT_AT] / Self::MARK_UNIT
    }

    /// Sets the part-o-matic mark as the original does: the low 2 bits of `mark` go into the
    /// top 2 bits of byte 5, and the other 6 bits are kept.
    pub(crate) fn set_machine_mark(&mut self, mark: u8) {
        let byte = &mut self.0[Self::HEIGHT_AT];
        *byte = *byte % Self::MARK_UNIT + (mark % 4) * Self::MARK_UNIT;
    }

    /// The shape of the point's square.
    #[must_use]
    pub fn shape(&self) -> SquareShape {
        SquareShape::new(self.0[Self::SHAPE_AT] % Self::SHAPE_VALUES).unwrap_or(SquareShape::FLAT)
    }

    /// The ground byte of one piece of the point's square.
    #[must_use]
    pub fn ground(&self, piece: Piece) -> Ground {
        Ground(self.0[Self::GROUND_AT + piece.index()])
    }

    /// The `other` number of one piece of the point's square.
    #[must_use]
    pub fn other(&self, piece: Piece) -> Other {
        let pair = OtherPair(self.0[Self::other_byte(piece)]);
        if Self::is_low_half(piece) {
            pair.low()
        } else {
            pair.high()
        }
    }

    /// The terrain value and `other` number of one piece of the point's square.
    #[must_use]
    pub fn piece(&self, piece: Piece) -> PieceGround {
        PieceGround {
            terrain: self.ground(piece).terrain(),
            other: self.other(piece),
        }
    }

    /// Sets [`GroundFlags::NO_TILE`] on all four of the square's pieces, or clears it when
    /// `none` is false, as the water loader does.
    pub(crate) fn set_no_tile(&mut self, none: bool) {
        let bit = GroundFlags::NO_TILE.bits();
        for byte in &mut self.0[Self::GROUND_AT..Self::OTHERS_AT] {
            *byte = if none { *byte | bit } else { *byte & !bit };
        }
    }

    /// Stores a grid point as the level loader does: the height in bytes 4 and 5, and
    /// bytes 7 to 9 reset. A height is at most 31, so the signed byte and the unsigned one are
    /// the same.
    pub(crate) fn store(&mut self, point: MapPoint) {
        self.0[Self::SIGNED_HEIGHT_AT] = point.height();
        self.0[Self::HEIGHT_AT] = point.height();
        self.0[Self::LIQUID_SYSTEM_AT] = Self::NO_LIQUID_SYSTEM;
    }

    /// Sets bytes 0 to 3, the screen position.
    pub(crate) fn set_screen(&mut self, screen: ScreenPoint) {
        for (at, word) in [(Self::SCREEN_X_AT, screen.x), (Self::SCREEN_Y_AT, screen.y)] {
            self.0[at..at + size_of::<i16>()].copy_from_slice(&word.to_le_bytes());
        }
    }

    /// Sets the square's shape, the low 6 bits of its byte.
    pub(crate) fn set_shape(&mut self, shape: SquareShape) {
        let byte = &mut self.0[Self::SHAPE_AT];
        *byte = *byte - *byte % Self::SHAPE_VALUES + shape.get();
    }

    /// Sets one piece, as the original writes a piece back: the low 5 bits of the
    /// terrain value into the piece's ground byte with the top 3 bits kept, and the `other`
    /// number into the piece's half of byte 14 or 15.
    pub(crate) fn set_piece(&mut self, piece: Piece, ground: PieceGround) {
        self.0[Self::GROUND_AT + piece.index()] = self.ground(piece).with_terrain(ground.terrain).0;
        let byte = &mut self.0[Self::other_byte(piece)];
        let pair = OtherPair(*byte);
        *byte = if Self::is_low_half(piece) {
            pair.with_low(ground.other).0
        } else {
            pair.with_high(ground.other).0
        };
    }

    fn other_byte(piece: Piece) -> usize {
        Self::OTHERS_AT + piece.index() / Self::PIECES_PER_OTHER_BYTE
    }

    fn is_low_half(piece: Piece) -> bool {
        piece.index().is_multiple_of(Self::PIECES_PER_OTHER_BYTE)
    }
}
