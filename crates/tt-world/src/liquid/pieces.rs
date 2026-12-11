//! The pieces the water loader makes of a pool: one or two for each square of
//! the map the liquid covers.

use std::collections::HashSet;

use tt_formats::level::{GridPosition, Pool};

/// A corner of a square of the map whose first point is (x, z).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Corner {
    /// The point (x, z).
    C0,
    /// The point (x + 1, z).
    C1,
    /// The point (x + 1, z + 1).
    C2,
    /// The point (x, z + 1).
    C3,
}

impl Corner {
    /// The four corners, in order round the square.
    pub const ALL: [Self; 4] = [Self::C0, Self::C1, Self::C2, Self::C3];

    /// The corner's place in [`Corner::ALL`].
    #[must_use]
    pub const fn index(self) -> usize {
        self as usize
    }

    /// How far the corner's point is from the square's first, along x and along z.
    #[must_use]
    pub const fn offset(self) -> (u8, u8) {
        match self {
            Self::C0 => (0, 0),
            Self::C1 => (1, 0),
            Self::C2 => (1, 1),
            Self::C3 => (0, 1),
        }
    }

    const fn opposite(self) -> Self {
        match self {
            Self::C0 => Self::C2,
            Self::C1 => Self::C3,
            Self::C2 => Self::C0,
            Self::C3 => Self::C1,
        }
    }
}

tt_formats::raw_enum! {
    /// The shape of a piece: a triangle that leaves one corner of its square out, or the
    /// whole square, by the number the original keeps for it.
    #[derive(serde::Serialize, serde::Deserialize)]
    pub enum Shape(u8) as "liquid piece shape" {
        /// The triangle without the corner at (x + 1, z).
        WithoutC1 = 1,
        /// The triangle without the corner at (x, z + 1).
        WithoutC3 = 2,
        /// The triangle without the corner at (x + 1, z + 1).
        WithoutC2 = 3,
        /// The triangle without the corner at (x, z).
        WithoutC0 = 4,
        /// The whole square.
        Whole = 5,
    }
}

impl Shape {
    /// The triangle that leaves `corner` out.
    const fn without(corner: Corner) -> Self {
        match corner {
            Corner::C0 => Self::WithoutC0,
            Corner::C1 => Self::WithoutC1,
            Corner::C2 => Self::WithoutC2,
            Corner::C3 => Self::WithoutC3,
        }
    }

    /// The corners of the piece, in the order the drawing code gives its
    /// polygon's vertices.
    #[must_use]
    pub const fn corners(self) -> &'static [Corner] {
        use Corner::{C0, C1, C2, C3};
        match self {
            Self::WithoutC1 => &[C3, C0, C2],
            Self::WithoutC3 => &[C1, C2, C0],
            Self::WithoutC2 => &[C0, C1, C3],
            Self::WithoutC0 => &[C2, C3, C1],
            Self::Whole => &[C0, C1, C2, C3],
        }
    }
}

/// One drawn piece of a pool.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub struct Piece {
    x: u8,
    z: u8,
    shape: Shape,
    starts_run: bool,
    on_edge: [bool; Corner::ALL.len()],
}

impl Piece {
    /// The x of the first point of the piece's square.
    #[must_use]
    pub fn x(&self) -> u8 {
        self.x
    }

    /// The z of the first point of the piece's square.
    #[must_use]
    pub fn z(&self) -> u8 {
        self.z
    }

    /// The piece's shape.
    #[must_use]
    pub fn shape(&self) -> Shape {
        self.shape
    }

    /// Whether the piece does not follow a piece of the square to its left in the same row,
    /// or is the second triangle of a pair. The drawing works such a piece's sort key out
    /// afresh.
    #[must_use]
    pub fn starts_run(&self) -> bool {
        self.starts_run
    }

    /// Whether `corner` is one of the piece's corners and lies on the pool's edge, where the
    /// waves do not lift it.
    #[must_use]
    pub fn is_on_edge(&self, corner: Corner) -> bool {
        self.on_edge[corner.index()]
    }
}

/// The pieces of the squares `pool` covers, row by row with z rising and x rising within a
/// row. The original makes them in stages: marks round each cell point, marks where the
/// edge ring cuts, the walk of the box that writes the pieces and the marks cleared.
///
/// With P the points of the pool's two lists and E those of its edge list:
///
/// 1. a square with fewer than three corners in P gives nothing;
/// 2. with three corners in P it gives the triangle of those three, unless all three are in
///    E;
/// 3. with four in P it gives nothing when all four are in E, the triangle of the corner
///    outside E and its two neighbours when three are, two triangles when exactly one is (the
///    one of that corner and its neighbours, then the one of the other three), and otherwise
///    the whole square.
pub(super) fn of(pool: &Pool) -> Vec<Piece> {
    let edge: HashSet<GridPosition> = pool.edges.iter().copied().collect();
    let inside: HashSet<GridPosition> = pool.cells.iter().copied().collect();
    let bounds = pool.bounds;
    let mut pieces = Vec::new();
    for z in bounds.min_y..=bounds.max_y {
        let mut follows = false;
        for x in bounds.min_x..=bounds.max_x {
            let point = |corner: Corner| {
                let (across, along) = corner.offset();
                GridPosition {
                    x: u16::from(x) + u16::from(across),
                    y: u16::from(z) + u16::from(along),
                }
            };
            let on_edge = Corner::ALL.map(|corner| edge.contains(&point(corner)));
            let held = Corner::ALL.map(|corner| on_edge[corner.index()] || inside.contains(&point(corner)));
            let shapes = shapes(held, on_edge);
            for (shape, second) in shapes.iter().flatten().zip([false, true]) {
                let mut marks = [false; Corner::ALL.len()];
                for corner in shape.corners() {
                    marks[corner.index()] = on_edge[corner.index()];
                }
                pieces.push(Piece {
                    x,
                    z,
                    shape: *shape,
                    starts_run: second || !follows,
                    on_edge: marks,
                });
            }
            follows = shapes[0].is_some();
        }
    }
    pieces
}

/// The shapes of the pieces of one square, from which of its corners the pool holds and
/// which of them are on its edge.
fn shapes(held: [bool; 4], on_edge: [bool; 4]) -> [Option<Shape>; 2] {
    let only = |wanted: bool, of: [bool; 4]| {
        Corner::ALL
            .into_iter()
            .find(|corner| of[corner.index()] == wanted)
    };
    let count = |of: [bool; 4]| of.into_iter().filter(|set| *set).count();
    match (count(held), count(on_edge)) {
        (3, 3) | (4, 4) => [None, None],
        (3, _) => [only(false, held).map(Shape::without), None],
        (4, 3) => [
            only(false, on_edge).map(|corner| Shape::without(corner.opposite())),
            None,
        ],
        (4, 1) => {
            let corner = only(true, on_edge);
            [
                corner.map(|corner| Shape::without(corner.opposite())),
                corner.map(Shape::without),
            ]
        }
        (4, _) => [Some(Shape::Whole), None],
        _ => [None, None],
    }
}
