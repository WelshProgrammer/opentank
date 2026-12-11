//! The height of the ground under a position, as the original works it out, with the way the
//! ground slopes there and the surface it is made of.

#[cfg(test)]
mod tests;

use tt_formats::Fixed;
use tt_formats::objects::SurfaceNumber;
use tt_formats::raw_enum;
use tt_formats::record::Key;
use tt_formats::tiles::{Piece, SquareShape};

use crate::map::Map;
use crate::record::PointRecord;
use crate::shape::ShapeSet;

/// One level of height in 16.16 map points, about 0.192 of the distance between two points.
pub const HEIGHT_UNIT: Fixed = Fixed(12_612);

/// Steps the routine cuts a square into along each axis, and parts it cuts a level of height
/// into.
const STEPS: i32 = 32;

/// The last step along an axis.
const LAST_STEP: i32 = STEPS - 1;

raw_enum! {
    /// One of the four triangles a square is cut into for its height. They meet in the middle
    /// of the square.
    pub enum Quadrant(u8) as "quadrant" {
        /// Along the edge from point (x, z) to (x + 1, z).
        LowZ = 0,
        /// Along the edge at x + 1.
        HighX = 1,
        /// Along the edge at z + 1.
        HighZ = 2,
        /// Along the edge from point (x, z) to (x, z + 1).
        LowX = 3,
    }
}

impl Quadrant {
    /// The quadrant of a place in a square, `fx` and `fz` steps of 32 along each axis.
    ///
    /// The two diagonals belong to the quadrants the routine gives them: the one where
    /// `fx = fz` to [`Quadrant::LowX`] in the first half and [`Quadrant::HighX`] in the
    /// second, and the one where `fx + fz = 31` to [`Quadrant::LowZ`] or [`Quadrant::HighZ`]
    /// by the larger of the two.
    #[must_use]
    pub fn of(fx: u8, fz: u8) -> Self {
        use std::cmp::Ordering::{Equal, Greater, Less};

        let along = i32::from(fx) + i32::from(fz);
        match (fx.cmp(&fz), along.cmp(&LAST_STEP)) {
            (Greater, Less | Equal) => Self::LowZ,
            (Greater | Equal, Greater) => Self::HighX,
            (Less, Equal | Greater) => Self::HighZ,
            (Less | Equal, Less) | (Equal, Equal) => Self::LowX,
        }
    }

    /// The quadrant the original's shadow code and height routine take for a place, which is
    /// that of [`Quadrant::of`] but on the diagonal where `fx + fz = 31` with `fx` below `fz`:
    /// there they take [`Quadrant::LowX`].
    #[must_use]
    pub fn under_shadow(fx: u8, fz: u8) -> Self {
        if fx < fz && i32::from(fx) + i32::from(fz) == LAST_STEP {
            Self::LowX
        } else {
            Self::of(fx, fz)
        }
    }

    fn index(self) -> usize {
        usize::from(self.raw())
    }
}

raw_enum! {
    /// The way the ground slopes, as the original reports it. The ground gains or loses one
    /// level over a square along each axis a slope names.
    pub enum Slope(u8) as "slope" {
        /// Flat ground.
        Flat = 0,
        /// Falling towards x + 1 and towards z + 1.
        FallsXFallsZ = 1,
        /// Falling towards x + 1 and rising towards z + 1.
        FallsXRisesZ = 2,
        /// Rising towards x + 1 and towards z + 1.
        RisesXRisesZ = 3,
        /// Rising towards x + 1 and falling towards z + 1.
        RisesXFallsZ = 4,
        /// Falling towards x + 1.
        FallsX = 5,
        /// Rising towards z + 1.
        RisesZ = 6,
        /// Rising towards x + 1.
        RisesX = 7,
        /// Falling towards z + 1.
        FallsZ = 8,
    }
}

impl Slope {
    /// What the ground gains for each step along x and each step along z, in 32nds of a level.
    #[must_use]
    pub const fn rise(self) -> (i32, i32) {
        match self {
            Self::Flat => (0, 0),
            Self::FallsXFallsZ => (-1, -1),
            Self::FallsXRisesZ => (-1, 1),
            Self::RisesXRisesZ => (1, 1),
            Self::RisesXFallsZ => (1, -1),
            Self::FallsX => (-1, 0),
            Self::RisesZ => (0, 1),
            Self::RisesX => (1, 0),
            Self::FallsZ => (0, -1),
        }
    }
}

/// The ground of one quadrant of a shape: the way it slopes, and its height above the square's
/// top corner where `fx` and `fz` are 0, in 32nds of a level.
#[derive(Debug, Clone, Copy)]
struct Facet {
    slope: Slope,
    offset: i32,
}

impl Facet {
    /// The height above the square's top corner, in 32nds of a level.
    fn above_corner(self, fx: u8, fz: u8) -> i32 {
        let (x_rise, z_rise) = self.slope.rise();
        x_rise * i32::from(fx) + z_rise * i32::from(fz) + self.offset
    }
}

const fn facet(slope: Slope, offset: i32) -> Facet {
    Facet { slope, offset }
}

const fn flat(offset: i32) -> Facet {
    facet(Slope::Flat, offset)
}

/// The four facets of a shape, in quadrant order.
type Facets = [Facet; Quadrant::ALL.len()];

/// A shape that slopes one way all over, with the offset of each quadrant. The quadrants of a
/// slope do not quite meet: the routine's own arithmetic leaves a step of up to two 32nds.
const fn sloping(slope: Slope, offsets: [i32; 4]) -> Facets {
    let [low_z, high_x, high_z, low_x] = offsets;
    [
        facet(slope, low_z),
        facet(slope, high_x),
        facet(slope, high_z),
        facet(slope, low_x),
    ]
}

use Slope::{FallsX, FallsXFallsZ, FallsXRisesZ, FallsZ, RisesX, RisesXFallsZ, RisesXRisesZ, RisesZ};

/// How many shapes slope one way all over. Shapes 9 to 17 and 18 to 26 repeat shapes 0 to 8.
const WHOLE_SLOPES: usize = 9;

/// The facets of shapes 0 to 8.
const WHOLE: [Facets; WHOLE_SLOPES] = [
    sloping(Slope::Flat, [0, 0, 0, 0]),
    sloping(RisesXRisesZ, [0, 1, 2, 1]),
    sloping(RisesX, [0, 1, 1, 0]),
    sloping(RisesXFallsZ, [0, 1, 0, -1]),
    sloping(FallsZ, [0, 0, -1, -1]),
    sloping(FallsXFallsZ, [0, -1, -2, -1]),
    sloping(FallsX, [0, -1, -1, 0]),
    sloping(FallsXRisesZ, [0, -1, 0, 1]),
    sloping(RisesZ, [0, 0, 1, 1]),
];

/// The first shape with facets of its own after the three runs of whole slopes.
const FIRST_FOLDED: usize = 27;

/// The facets of shapes 27 to 46, the squares that fold.
const FOLDED: [Facets; SquareShape::COUNT - FIRST_FOLDED] = [
    [
        facet(RisesX, 0),
        facet(FallsZ, 32),
        facet(FallsZ, 31),
        facet(RisesX, 0),
    ],
    [
        facet(RisesZ, 0),
        facet(FallsX, 31),
        facet(FallsX, 31),
        facet(RisesZ, 1),
    ],
    [
        facet(FallsZ, 0),
        facet(RisesX, -31),
        facet(RisesX, -31),
        facet(FallsZ, -1),
    ],
    [
        facet(FallsX, 0),
        facet(RisesZ, -32),
        facet(RisesZ, -31),
        facet(FallsX, 0),
    ],
    [facet(RisesXFallsZ, 0), facet(RisesXFallsZ, 1), flat(0), flat(0)],
    [flat(0), flat(0), facet(FallsXRisesZ, 0), facet(FallsXRisesZ, 1)],
    [flat(0), flat(0), facet(RisesXFallsZ, 0), facet(RisesXFallsZ, -1)],
    [facet(FallsXRisesZ, 0), facet(FallsXRisesZ, -1), flat(0), flat(0)],
    [
        flat(0),
        facet(RisesXRisesZ, -31),
        facet(RisesXRisesZ, -30),
        flat(0),
    ],
    [
        facet(RisesZ, 0),
        facet(RisesZ, 0),
        facet(RisesX, 1),
        facet(RisesX, 0),
    ],
    [facet(RisesXRisesZ, 0), flat(32), flat(32), facet(RisesXRisesZ, 1)],
    [
        facet(RisesX, 0),
        facet(RisesX, 1),
        facet(RisesZ, 1),
        facet(RisesZ, 1),
    ],
    [
        facet(FallsXFallsZ, 0),
        flat(-32),
        flat(-32),
        facet(FallsXFallsZ, -1),
    ],
    [
        facet(FallsX, 0),
        facet(FallsX, -1),
        facet(FallsZ, -1),
        facet(FallsZ, -1),
    ],
    [flat(0), facet(FallsXFallsZ, 31), facet(FallsXFallsZ, 30), flat(0)],
    [
        facet(FallsZ, 0),
        facet(FallsZ, 0),
        facet(FallsX, -1),
        facet(FallsX, 0),
    ],
    [
        facet(FallsXRisesZ, 0),
        facet(FallsXRisesZ, -1),
        facet(RisesXFallsZ, 0),
        facet(RisesXFallsZ, -1),
    ],
    [
        facet(FallsXFallsZ, 0),
        facet(RisesXRisesZ, -63),
        facet(RisesXRisesZ, -62),
        facet(FallsXFallsZ, -1),
    ],
    [
        facet(RisesXFallsZ, 0),
        facet(RisesXFallsZ, 1),
        facet(FallsXRisesZ, 0),
        facet(FallsXRisesZ, 1),
    ],
    [
        facet(RisesXRisesZ, 0),
        facet(FallsXFallsZ, 63),
        facet(FallsXFallsZ, 62),
        facet(RisesXRisesZ, 1),
    ],
];

/// The shapes whose surface comes from the upper left piece in the two quadrants along the
/// edges that meet at the square's right corner. Every other shape takes it from the upper left
/// piece in the two quadrants along the edges that meet at the top corner.
const SPLIT_AT_RIGHT_CORNER: ShapeSet = ShapeSet::of(&[27, 28, 29, 30, 35, 37, 39, 41, 44, 46]);

fn facets(shape: SquareShape) -> &'static Facets {
    match shape.index().checked_sub(FIRST_FOLDED) {
        Some(folded) => &FOLDED[folded],
        None => &WHOLE[shape.index() % WHOLE_SLOPES],
    }
}

/// The piece whose band is the surface of a quadrant: always the upper left or the lower right.
fn surface_piece(shape: SquareShape, quadrant: Quadrant) -> Piece {
    let with_upper_left = if SPLIT_AT_RIGHT_CORNER.holds(shape) {
        [Quadrant::LowZ, Quadrant::HighX]
    } else {
        [Quadrant::LowZ, Quadrant::LowX]
    };
    if with_upper_left.contains(&quadrant) {
        Piece::UpperLeft
    } else {
        Piece::LowerRight
    }
}

/// The ground under a position.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct GroundAt {
    /// The height of the ground, in map points.
    pub height: Fixed,
    /// The way the ground slopes.
    pub slope: Slope,
    /// The surface: the height band of the square's upper left or lower right piece, whichever
    /// the quadrant takes it from. `None` for a band past the last surface, which no level's
    /// ground has.
    pub surface: Option<SurfaceNumber>,
}

impl PointRecord {
    /// The ground of the record's square at a place `fx` and `fz` steps of 32 along its two
    /// axes. Steps past 31 are taken as 31.
    ///
    /// With h the record's height and e the height of the place above the square's top corner
    /// in 32nds of a level, the height is (h × 32 + e) × 12,612 / 32, rounded down.
    #[must_use]
    pub fn ground_at(&self, fx: u8, fz: u8) -> GroundAt {
        let last = u8::try_from(LAST_STEP).unwrap_or(u8::MAX);
        let (fx, fz) = (fx.min(last), fz.min(last));
        self.ground_in(Quadrant::of(fx, fz), fx, fz)
    }

    /// The ground at the same place with the quadrant [`Quadrant::under_shadow`] gives, as the
    /// original works out the ground under a shadow.
    #[must_use]
    pub fn ground_under_shadow(&self, fx: u8, fz: u8) -> GroundAt {
        let last = u8::try_from(LAST_STEP).unwrap_or(u8::MAX);
        let (fx, fz) = (fx.min(last), fz.min(last));
        self.ground_in(Quadrant::under_shadow(fx, fz), fx, fz)
    }

    fn ground_in(&self, quadrant: Quadrant, fx: u8, fz: u8) -> GroundAt {
        let shape = self.shape();
        let facet = facets(shape)[quadrant.index()];
        let parts = i32::from(self.height()) * STEPS + facet.above_corner(fx, fz);
        GroundAt {
            height: Fixed((parts * HEIGHT_UNIT.0).div_euclid(STEPS)),
            slope: facet.slope,
            surface: SurfaceNumber::new(self.piece(surface_piece(shape, quadrant)).band()),
        }
    }
}

impl Map {
    /// The ground under position (`x`, `z`), as the original gives it.
    ///
    /// The position is clamped to the level, and its place within a square is taken in 32nds
    /// of a map point, rounded down.
    ///
    /// A position on the far edge reads a record of column `width` or row `height`, which the
    /// game never fills. In the original it holds whatever an earlier, larger level left there,
    /// or lies past the end of the map array on a side of 128. Here those records are zeros, so
    /// the ground there is flat at height 0 with surface 0.
    #[must_use]
    pub fn ground_at(&self, x: Fixed, z: Fixed) -> GroundAt {
        let (x, fx) = split(x, self.width());
        let (z, fz) = split(z, self.height());
        self.record(x, z).ground_at(fx, fz)
    }

    /// The band at position (`x`, `z`): 127 off the map, otherwise the band of the square's
    /// upper left or lower right piece, by which side of a diagonal the position falls on.
    ///
    /// With fx and fz the place in the square in 32nds, a shape whose surface comes from the
    /// edges that meet at the right corner takes the lower right piece when fz is above fx, or
    /// equal to it with fx below 16. Any other shape takes it when fx + fz is 32 or more.
    #[must_use]
    pub fn band_at(&self, x: Fixed, z: Fixed) -> u8 {
        const OFF_MAP: u8 = 127;
        const HALF: u8 = 16;
        const STEPS_ACROSS: u8 = 32;
        let point = |at: Fixed, side: u8| {
            let whole = usize::try_from(at.0 >> 16).ok()?;
            (whole < usize::from(side)).then_some((whole, (at.0 >> 11) & 31))
        };
        let (Some((px, fx)), Some((pz, fz))) = (point(x, self.width()), point(z, self.height())) else {
            return OFF_MAP;
        };
        let (fx, fz) = (u8::try_from(fx).unwrap_or(0), u8::try_from(fz).unwrap_or(0));
        let record = self.record(px, pz);
        let lower_right = if SPLIT_AT_RIGHT_CORNER.holds(record.shape()) {
            fz > fx || (fz == fx && fx < HALF)
        } else {
            fx + fz >= STEPS_ACROSS
        };
        let piece = if lower_right {
            Piece::LowerRight
        } else {
            Piece::UpperLeft
        };
        record.piece(piece).band()
    }

    /// The ground under position (`x`, `z`) as the original works it out under a shadow:
    /// [`Map::ground_at`] with the quadrant [`Quadrant::under_shadow`] gives. The ground under a
    /// part-o-matic needs the machine's ring and is left to the world, and so are liquids.
    #[must_use]
    pub fn ground_under_shadow(&self, x: Fixed, z: Fixed) -> GroundAt {
        let (x, fx) = split(x, self.width());
        let (z, fz) = split(z, self.height());
        self.record(x, z).ground_under_shadow(fx, fz)
    }
}

/// A coordinate clamped to a side of `points` points, as the point it falls in and the step of
/// 32 within the square.
fn split(coordinate: Fixed, points: u8) -> (usize, u8) {
    let clamped = Fixed(coordinate.0.clamp(0, i32::from(points) * Fixed::ONE.0));
    let step = clamped.fraction() / (Fixed::ONE.0 / STEPS);
    (
        usize::try_from(clamped.floor()).unwrap_or(0),
        u8::try_from(step).unwrap_or(0),
    )
}
