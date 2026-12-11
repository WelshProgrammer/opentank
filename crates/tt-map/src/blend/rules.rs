//! The tables of the blending pass: where the pieces of each edge are, and the steps for each
//! way the border can run through an edge.

use tt_formats::tiles::Piece;

/// A piece near the square being blended: the offset of its square and the piece.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Spot {
    dx: isize,
    dz: isize,
    pub piece: Piece,
}

impl Spot {
    /// The square the piece belongs to, for the spot of square (`x`, `z`). The pass keeps one
    /// square clear of the map's edges, so the offsets stay on the map.
    pub(super) fn square_from(self, x: usize, z: usize) -> (usize, usize) {
        (x.saturating_add_signed(self.dx), z.saturating_add_signed(self.dz))
    }
}

const fn spot(dx: isize, dz: isize, piece: Piece) -> Spot {
    Spot { dx, dz, piece }
}

/// Where an edge leads from one of its ends. The game numbers these 0, 2, 4 and 6.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Direction {
    /// Towards x + 1.
    HigherX,
    /// Towards z − 1.
    LowerZ,
    /// Towards x − 1.
    LowerX,
    /// Towards z + 1.
    HigherZ,
}

/// One of the three edges that leave an end of the edge being blended, and the two pieces it
/// lies between.
#[derive(Debug, Clone, Copy)]
pub(super) struct Way {
    pub direction: Direction,
    pub first: Spot,
    pub second: Spot,
}

const fn way(direction: Direction, first: Spot, second: Spot) -> Way {
    Way {
        direction,
        first,
        second,
    }
}

/// The three ways out of one end, in the order the game reads their pieces.
pub(super) type End = [Way; 3];

/// One of the six pieces an edge's steps work on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Who {
    /// The first piece of the edge.
    A,
    /// The second piece of the edge.
    B,
    /// The piece with A's band beside the border at end 1.
    A1,
    /// The piece with B's band beside the border at end 1.
    B1,
    /// The piece with A's band beside the border at end 2.
    A2,
    /// The piece with B's band beside the border at end 2.
    B2,
}

impl Who {
    pub(super) const ALL: [Self; 6] = [Self::A, Self::B, Self::A1, Self::B1, Self::A2, Self::B2];

    pub(super) fn index(self) -> usize {
        self as usize
    }

    /// Whether the piece is on A's side of the border.
    pub(super) fn is_on_a_side(self) -> bool {
        matches!(self, Self::A | Self::A1 | Self::A2)
    }
}

/// What a row asks of a piece's `other` number.
#[derive(Debug, Clone, Copy)]
pub(super) enum Plain {
    Yes,
    No,
    Any,
}

/// Which of the two checks an edge's rows use.
#[derive(Debug, Clone, Copy)]
pub(super) enum Check {
    /// The left edge's check: B2 must be plain, and A2 is mixed when it is plain too.
    Left,
    /// The right edge's check: when B2 is plain A2 must be plain too and B2 is mixed, and then
    /// A must be plain.
    Right,
}

/// One step of a row.
#[derive(Debug, Clone, Copy)]
pub(super) enum Step {
    /// The edge's check, which can fail the edge.
    Check,
    /// Add to the piece's `other` number: 1 on the higher band, 2 on the lower.
    Mix(Who),
    /// Unmix the piece when its `other` number is not plain, so that the mix that follows
    /// leaves it as it was.
    KeepMixed(Who),
    /// Add the amount to the terrain values of A and B, then mix both. The amount is 1 or
    /// 2.
    Turn(i8),
    /// The edge's corner.
    Corner,
    /// Draw 0 or 1: on 0 mix A1 and B, on 1 mix B1 and A.
    Random,
}

/// What an edge does where the border turns a corner on it: additions to three terrain
/// values, then an unmix and a mix decided by the values as they then stand.
#[derive(Debug, Clone, Copy)]
pub(super) struct Corner {
    pub adds: [(Who, i8); 3],
    pub unmix: Who,
    pub mix: Who,
}

/// One row of an edge's table: the directions of the border at the two ends, what A1 and B1
/// must be, and the steps.
#[derive(Debug, Clone, Copy)]
pub(super) struct Row {
    pub d1: Direction,
    pub d2: &'static [Direction],
    pub a1: Plain,
    pub b1: Plain,
    pub steps: &'static [Step],
}

const fn row(d1: Direction, d2: &'static [Direction], a1: Plain, b1: Plain, steps: &'static [Step]) -> Row {
    Row {
        d1,
        d2,
        a1,
        b1,
        steps,
    }
}

/// One of the two edges of a square: its pieces, the ways out of its two ends and its table.
#[derive(Debug)]
pub(super) struct Edge {
    pub a: Spot,
    pub b: Spot,
    pub ends: [End; 2],
    pub check: Check,
    pub corner: Corner,
    pub rows: &'static [Row],
}

use Direction::{HigherX, HigherZ, LowerX, LowerZ};
use Piece::{LowerLeft, LowerRight, UpperLeft, UpperRight};
use Plain::{Any, No, Yes};
use Step::{Check as Checked, Corner as Cornered, KeepMixed, Mix, Random, Turn};
use Who::{A, A1, B, B1};

/// The left edge of a square, between its upper left piece and the lower right piece of the
/// square at x − 1. End 1 is point (x, z) and end 2 is point (x, z + 1).
pub(super) const LEFT: Edge = Edge {
    a: spot(0, 0, UpperLeft),
    b: spot(-1, 0, LowerRight),
    ends: [
        [
            way(HigherX, spot(0, 0, UpperRight), spot(0, -1, LowerLeft)),
            way(LowerZ, spot(0, -1, UpperLeft), spot(-1, -1, LowerRight)),
            way(LowerX, spot(-1, -1, LowerLeft), spot(-1, 0, UpperRight)),
        ],
        [
            way(LowerX, spot(-1, 0, LowerLeft), spot(-1, 1, UpperRight)),
            way(HigherZ, spot(-1, 1, LowerRight), spot(0, 1, UpperLeft)),
            way(HigherX, spot(0, 1, UpperRight), spot(0, 0, LowerLeft)),
        ],
    ],
    check: Check::Left,
    corner: Corner {
        adds: [(B1, 2), (A1, -1), (B, 3)],
        unmix: A1,
        mix: B,
    },
    rows: &[
        row(HigherX, &[HigherX, HigherZ], Any, Any, &[Mix(B)]),
        row(HigherX, &[LowerX], Any, Any, &[Checked, Turn(1)]),
        row(LowerZ, &[HigherX], Yes, No, &[Turn(2)]),
        row(LowerZ, &[HigherX], Yes, Yes, &[Mix(A1), Mix(B)]),
        row(LowerZ, &[HigherX], No, Yes, &[Mix(B)]),
        row(LowerZ, &[LowerX], No, Yes, &[Checked, Turn(1)]),
        row(LowerZ, &[LowerX], Yes, No, &[Checked, Mix(A)]),
        row(LowerZ, &[LowerX], Yes, Yes, &[Checked, Mix(B1), Mix(A)]),
        row(LowerZ, &[HigherZ], Yes, No, &[Mix(A)]),
        row(LowerZ, &[HigherZ], Yes, Yes, &[Random]),
        row(LowerZ, &[HigherZ], No, Yes, &[Mix(B)]),
        row(LowerX, &[HigherX], No, Yes, &[Turn(2)]),
        row(LowerX, &[HigherX], No, No, &[Cornered]),
        row(LowerX, &[HigherX], Yes, Yes, &[Mix(A1), Turn(2)]),
        row(LowerX, &[LowerX], No, Any, &[Checked, Mix(A)]),
        row(LowerX, &[LowerX], Yes, Yes, &[Checked, Mix(A1), Mix(A)]),
        row(LowerX, &[HigherZ], No, Any, &[Mix(A)]),
        row(LowerX, &[HigherZ], Yes, Yes, &[Mix(A1), Mix(A)]),
    ],
};

/// The right edge of a square, between the lower left piece of the square at z − 1 and its own
/// upper right piece. End 1 is point (x, z) and end 2 is point (x + 1, z).
///
/// In the rows that check and then mix B, the routine first unmixes a B that is not plain, so
/// such a B comes out as it went in.
pub(super) const RIGHT: Edge = Edge {
    a: spot(0, -1, LowerLeft),
    b: spot(0, 0, UpperRight),
    ends: [
        [
            way(LowerZ, spot(0, -1, UpperLeft), spot(-1, -1, LowerRight)),
            way(LowerX, spot(-1, -1, LowerLeft), spot(-1, 0, UpperRight)),
            way(HigherZ, spot(-1, 0, LowerRight), spot(0, 0, UpperLeft)),
        ],
        [
            way(HigherZ, spot(0, 0, LowerRight), spot(1, 0, UpperLeft)),
            way(HigherX, spot(1, 0, UpperRight), spot(1, -1, LowerLeft)),
            way(LowerZ, spot(1, -1, UpperLeft), spot(0, -1, LowerRight)),
        ],
    ],
    check: Check::Right,
    corner: Corner {
        adds: [(B1, -2), (A1, 1), (A, 3)],
        unmix: B1,
        mix: A,
    },
    rows: &[
        row(LowerZ, &[HigherX], Yes, Yes, &[Mix(B1), Mix(B)]),
        row(LowerZ, &[HigherX], Any, No, &[Mix(B)]),
        row(
            LowerZ,
            &[LowerZ],
            Yes,
            Yes,
            &[Checked, Mix(B1), KeepMixed(B), Mix(B)],
        ),
        row(LowerZ, &[LowerZ], Any, No, &[Checked, KeepMixed(B), Mix(B)]),
        row(LowerZ, &[HigherZ], Yes, No, &[Turn(1)]),
        row(LowerZ, &[HigherZ], Yes, Yes, &[Mix(B1), Turn(1)]),
        row(LowerZ, &[HigherZ], No, No, &[Cornered]),
        row(LowerX, &[HigherX], No, Yes, &[Mix(B)]),
        row(LowerX, &[HigherX], Yes, Yes, &[Random]),
        row(LowerX, &[HigherX], Yes, No, &[Mix(A)]),
        row(LowerX, &[LowerZ], No, Yes, &[Checked, KeepMixed(B), Mix(B)]),
        row(LowerX, &[LowerZ], Yes, No, &[Checked, KeepMixed(B), Turn(2)]),
        row(
            LowerX,
            &[LowerZ],
            Yes,
            Yes,
            &[Checked, Mix(A1), KeepMixed(B), Mix(B)],
        ),
        row(LowerX, &[HigherZ], No, Yes, &[Turn(1)]),
        row(LowerX, &[HigherZ], Yes, Yes, &[Mix(B1), Mix(A)]),
        row(LowerX, &[HigherZ], Yes, No, &[Mix(A)]),
        row(HigherZ, &[HigherX, HigherZ], Any, Any, &[Mix(A)]),
        row(HigherZ, &[LowerZ], Any, Any, &[Checked, KeepMixed(B), Turn(2)]),
    ],
};
