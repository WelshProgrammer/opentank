//! Plain ground: the height band of each square, as the first three passes of the original's
//! ground set-up lay it before blending, on terrain values that an earlier pass has cleared.

#[cfg(test)]
mod tests;

use tt_formats::objects::Band;
use tt_formats::record::Key;
use tt_formats::tiles::{Ground, Other, Piece};

use crate::map::Map;
use crate::record::PieceGround;

/// Corners of a square.
const CORNERS: u8 = 4;

/// Whether an `other` number is one of the two that plain ground has.
#[must_use]
pub fn is_plain(other: Other) -> bool {
    matches!(other, Other::PLAIN | Other::TOP_PLAIN)
}

/// The band of a height: the last band whose floor is at or below it, so of two bands with the
/// same floor the later one wins.
///
/// The original fills a table of 32 heights band by band, each from its floor up, and never
/// writes the entries below band 0's floor: they keep what the level loaded before left there.
/// Here a height below every floor is band 0, which is what a fresh process gives.
fn band_of(floors: [u8; Band::COUNT], height: u8) -> Band {
    Band::all()
        .zip(floors)
        .filter(|(_, floor)| *floor <= height)
        .last()
        .map_or(Band::FIRST, |(band, _)| band)
}

/// Gives every square the plain ground of its band, as the original does.
///
/// The band is that of the average height of the square's four corners, rounded down. All four
/// pieces take the band with variant 0, and an `other` of [`Other::TOP_PLAIN`] on band 4 or
/// [`Other::PLAIN`] on any other. The points of the last column and row have no square and keep a
/// terrain value of 0 and an `other` of 0.
pub(crate) fn lay_plain(map: &mut Map, floors: [u8; Band::COUNT]) {
    for x in map.square_columns() {
        for z in map.square_rows() {
            let corners = [(x, z), (x + 1, z), (x, z + 1), (x + 1, z + 1)];
            let total: u8 = corners.iter().map(|(x, z)| map.at(*x, *z).height()).sum();
            let band = band_of(floors, total / CORNERS);
            let is_top_band = band.index() + 1 == Band::COUNT;
            let ground = PieceGround {
                terrain: Ground::new(band, 0).terrain(),
                other: if is_top_band {
                    Other::TOP_PLAIN
                } else {
                    Other::PLAIN
                },
            };
            for piece in Piece::ALL {
                map.at_mut(x, z).set_piece(piece, ground);
            }
        }
    }
}
