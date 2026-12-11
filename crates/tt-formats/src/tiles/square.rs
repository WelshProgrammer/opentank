//! Cutting a map square from four variants, as the game draws it.

use super::{PIECE_BYTES, Variant};
use crate::raw::{number, raw_enum};
use crate::record::Key;

/// The width of a map square in pixels.
pub const SQUARE_WIDTH: usize = 48;

raw_enum! {
    /// One of the four pieces a square is drawn as, in the order the game draws them. Each is
    /// a triangle, and the four meet in the middle of the square.
    pub enum Piece(u8) as "piece" {
        /// The upper left piece.
        UpperLeft = 0,
        /// The upper right piece.
        UpperRight = 1,
        /// The lower right piece.
        LowerRight = 2,
        /// The lower left piece.
        LowerLeft = 3,
    }
}

impl Piece {
    /// The piece's place in the drawing order, from 0.
    #[must_use]
    pub fn index(self) -> usize {
        usize::from(self.raw())
    }

    /// Whether the piece's rows are the upper left piece's mirrored left to right.
    fn is_mirrored(self) -> bool {
        matches!(self, Self::UpperRight | Self::LowerRight)
    }

    /// Whether the piece's rows are an upper piece's in reverse order.
    fn is_lower(self) -> bool {
        matches!(self, Self::LowerRight | Self::LowerLeft)
    }
}

number! {
    /// The shape of a map square, which says how its four corners lie.
    pub struct SquareShape(u8), 47, "square shape"
}

impl SquareShape {
    /// All four corners at one height (shape 0).
    pub const FLAT: Self = Self(0);
}

/// Shapes a piece is stored in.
const PIECE_SHAPES: usize = 9;

/// A row of a piece shape: its first x, counted from the square's left edge, and its length.
type Row = (u8, u8);

/// The rows of the upper left piece's nine shapes, top to bottom, as the game draws them. The
/// other three pieces follow from these.
const UPPER_LEFT: [&[Row]; PIECE_SHAPES] = [
    &[
        (23, 1),
        (22, 2),
        (21, 3),
        (19, 5),
        (18, 6),
        (17, 7),
        (15, 9),
        (14, 10),
        (13, 11),
        (11, 13),
        (10, 14),
        (9, 15),
        (7, 17),
        (6, 18),
        (5, 19),
        (3, 21),
        (2, 22),
        (1, 23),
    ],
    &[
        (23, 1),
        (21, 3),
        (19, 5),
        (17, 7),
        (15, 9),
        (13, 11),
        (11, 13),
        (9, 15),
        (7, 17),
        (5, 19),
        (3, 21),
        (1, 23),
    ],
    &[(22, 2), (18, 6), (14, 10), (10, 14), (6, 18), (2, 22)],
    &[
        (23, 1),
        (22, 2),
        (21, 3),
        (19, 5),
        (18, 6),
        (17, 7),
        (15, 9),
        (14, 10),
        (13, 11),
        (11, 13),
        (10, 14),
        (9, 15),
        (7, 17),
        (6, 18),
        (5, 19),
        (3, 17),
        (2, 11),
        (1, 5),
    ],
    &[
        (23, 1),
        (22, 2),
        (21, 3),
        (19, 5),
        (18, 6),
        (17, 7),
        (15, 9),
        (14, 10),
        (13, 11),
        (11, 13),
        (10, 14),
        (9, 15),
        (7, 15),
        (6, 12),
        (5, 10),
        (3, 8),
        (2, 6),
        (1, 3),
    ],
    &[
        (23, 1),
        (21, 3),
        (19, 5),
        (17, 7),
        (15, 9),
        (13, 11),
        (11, 13),
        (9, 15),
        (7, 17),
        (5, 19),
        (3, 21),
        (1, 23),
        (6, 18),
        (13, 11),
        (20, 4),
    ],
    &[
        (23, 1),
        (21, 3),
        (19, 5),
        (17, 7),
        (15, 9),
        (13, 11),
        (11, 13),
        (9, 15),
        (7, 17),
        (5, 15),
        (3, 10),
        (1, 5),
    ],
    &[
        (22, 2),
        (18, 6),
        (14, 10),
        (10, 14),
        (6, 18),
        (2, 22),
        (6, 18),
        (13, 11),
        (20, 4),
    ],
    &[
        (22, 2),
        (18, 6),
        (14, 10),
        (10, 14),
        (6, 18),
        (2, 22),
        (4, 20),
        (8, 16),
        (11, 13),
        (15, 9),
        (18, 6),
        (22, 2),
    ],
];

/// Where each piece shape starts within a piece's 1,296 bytes.
const SHAPE_OFFSETS: [usize; PIECE_SHAPES] = shape_offsets();

const fn shape_bytes(shape: usize) -> usize {
    let rows = UPPER_LEFT[shape];
    let mut bytes = 0;
    let mut row = 0;
    while row < rows.len() {
        bytes += rows[row].1 as usize;
        row += 1;
    }
    bytes
}

const fn shape_offsets() -> [usize; PIECE_SHAPES] {
    let mut offsets = [0; PIECE_SHAPES];
    let mut shape = 1;
    while shape < PIECE_SHAPES {
        offsets[shape] = offsets[shape - 1] + shape_bytes(shape - 1);
        shape += 1;
    }
    offsets
}

/// How one square shape is put together: for each piece, in drawing order, its piece shape and
/// the row of the square it starts on.
#[derive(Clone, Copy)]
struct Recipe {
    pieces: [(u8, u8); Piece::ALL.len()],
}

/// The recipe of a square whose upper pieces start on its top row.
const fn recipe(upper_left: u8, upper_right: u8, lower_right: (u8, u8), lower_left: (u8, u8)) -> Recipe {
    Recipe {
        pieces: [(upper_left, 0), (upper_right, 0), lower_right, lower_left],
    }
}

/// Square shapes 0 to 8. Shapes 9 to 17 and 18 to 26 draw as these do.
const PLAIN_RECIPES: [Recipe; 9] = [
    recipe(1, 1, (1, 12), (1, 12)),
    recipe(2, 2, (2, 6), (2, 6)),
    recipe(6, 7, (6, 6), (7, 9)),
    recipe(4, 8, (4, 6), (8, 12)),
    recipe(3, 5, (3, 12), (5, 15)),
    recipe(0, 0, (0, 18), (0, 18)),
    recipe(5, 3, (5, 15), (3, 12)),
    recipe(8, 4, (8, 12), (4, 6)),
    recipe(7, 6, (7, 9), (6, 6)),
];

/// Square shapes 27 to 46, for squares that fold.
const FOLDED_RECIPES: [Recipe; 20] = [
    recipe(6, 7, (3, 6), (5, 9)),
    recipe(7, 6, (5, 9), (3, 6)),
    recipe(3, 5, (6, 12), (7, 15)),
    recipe(5, 3, (7, 15), (6, 12)),
    recipe(1, 8, (4, 6), (1, 12)),
    recipe(8, 1, (1, 12), (4, 6)),
    recipe(4, 1, (1, 12), (8, 12)),
    recipe(1, 4, (8, 12), (1, 12)),
    recipe(1, 1, (2, 12), (2, 12)),
    recipe(6, 6, (7, 9), (7, 9)),
    recipe(2, 2, (1, 6), (1, 6)),
    recipe(7, 7, (6, 6), (6, 6)),
    recipe(0, 0, (1, 18), (1, 18)),
    recipe(3, 3, (5, 15), (5, 15)),
    recipe(1, 1, (0, 12), (0, 12)),
    recipe(5, 5, (3, 12), (3, 12)),
    recipe(4, 4, (8, 12), (8, 12)),
    recipe(0, 0, (2, 18), (2, 18)),
    recipe(8, 8, (4, 6), (4, 6)),
    recipe(2, 2, (0, 6), (0, 6)),
];

/// The first folded square shape. The shapes below it are the plain recipes three times over.
const FIRST_FOLDED: usize = PLAIN_RECIPES.len() * 3;

fn recipe_of(shape: SquareShape) -> Recipe {
    let shape = shape.index();
    match shape.checked_sub(FIRST_FOLDED) {
        None => PLAIN_RECIPES[shape % PLAIN_RECIPES.len()],
        Some(folded) => FOLDED_RECIPES[folded],
    }
}

/// One row of one piece of a square: where it goes and its pixels, left to right.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Span<'a> {
    /// The first pixel's x, from the square's left edge.
    pub x: usize,
    /// The row, from the square's top.
    pub y: usize,
    /// The palette indexes, copied to the screen as they are.
    pub pixels: &'a [u8],
}

/// A map square as the rows the game copies to the screen.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Square<'a> {
    spans: Vec<Span<'a>>,
}

impl<'a> Square<'a> {
    /// Cuts the square of shape `shape` from four variants: one for each piece, in the order
    /// of [`Piece::ALL`].
    ///
    /// The upper right piece is the upper left mirrored left to right. Each lower piece is the
    /// upper piece above it with its rows in reverse order. Every piece stores its own rows top
    /// to bottom, each row left to right.
    #[must_use]
    pub fn cut(variants: [&'a Variant; Piece::ALL.len()], shape: SquareShape) -> Self {
        let recipe = recipe_of(shape);
        let mut spans = Vec::new();
        for (piece, variant) in Piece::ALL.into_iter().zip(variants) {
            let (shape, first_row) = recipe.pieces[piece.index()];
            let shape = usize::from(shape);
            let rows = UPPER_LEFT[shape];
            let mut data = &variant[piece.index() * PIECE_BYTES + SHAPE_OFFSETS[shape]..];
            for row in 0..rows.len() {
                let (x, length) = rows[if piece.is_lower() {
                    rows.len() - 1 - row
                } else {
                    row
                }];
                let (x, length) = (usize::from(x), usize::from(length));
                let (pixels, rest) = data.split_at(length);
                data = rest;
                spans.push(Span {
                    x: if piece.is_mirrored() {
                        SQUARE_WIDTH - x - length
                    } else {
                        x
                    },
                    y: usize::from(first_row) + row,
                    pixels,
                });
            }
        }
        Self { spans }
    }

    /// The rows of the four pieces, in the order the game draws them.
    #[must_use]
    pub fn spans(&self) -> &[Span<'a>] {
        &self.spans
    }

    /// The square's height in rows. A flat square is 24 rows high.
    #[must_use]
    pub fn height(&self) -> usize {
        self.spans.iter().map(|span| span.y + 1).max().unwrap_or(0)
    }

    /// The square as rows of 48 pixels, [`Square::height`] of them, row after row. A pixel no
    /// piece covers is `None`.
    #[must_use]
    pub fn pixels(&self) -> Vec<Option<u8>> {
        let mut pixels = vec![None; SQUARE_WIDTH * self.height()];
        for span in &self.spans {
            let start = span.y * SQUARE_WIDTH + span.x;
            for (pixel, &index) in pixels[start..start + span.pixels.len()]
                .iter_mut()
                .zip(span.pixels)
            {
                *pixel = Some(index);
            }
        }
        pixels
    }
}

#[cfg(test)]
mod tests;
