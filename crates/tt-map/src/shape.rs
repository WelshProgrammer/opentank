//! The shape of each map square, as the original works it out from the heights of its corners
//! when a level loads.

mod fold;
#[cfg(test)]
mod tests;

use tt_formats::tiles::SquareShape;

use crate::map::Map;
use fold::{Fold, Setting};

/// How a square's other three corners lie against its top corner, in levels of height.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Rise {
    /// The height of the right corner, point (x + 1, z), less the top corner's.
    pub right: i8,
    /// The height of the bottom corner, point (x + 1, z + 1), less the top corner's.
    pub bottom: i8,
    /// The height of the left corner, point (x, z + 1), less the top corner's.
    pub left: i8,
}

/// A square whose corners lie in a way the game has no shape for.
///
/// The original leaves such a square with the shape of whatever level was loaded before.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error(
    "the square at ({x}, {z}) has its right, bottom and left corners {} levels from its top corner, which no shape fits",
    .rise
)]
pub struct NoShape {
    /// The x of the square's top corner.
    pub x: usize,
    /// The z of the square's top corner.
    pub z: usize,
    /// How the square's corners lie.
    pub rise: Rise,
}

impl std::fmt::Display for Rise {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:+}, {:+} and {:+}", self.right, self.bottom, self.left)
    }
}

/// A set of square shapes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ShapeSet(u64);

impl ShapeSet {
    /// Every shape.
    pub(crate) const ALL: Self = Self(u64::MAX);

    /// The shapes with the numbers given.
    pub(crate) const fn of(numbers: &[u8]) -> Self {
        let mut bits = 0;
        let mut index = 0;
        while index < numbers.len() {
            bits |= Self::bit(shape(numbers[index]));
            index += 1;
        }
        Self(bits)
    }

    /// Every shape outside the set.
    pub(crate) const fn inverse(self) -> Self {
        Self(!self.0)
    }

    /// Whether `shape` is in the set: a rule's "one of" test.
    pub(crate) const fn holds(self, shape: SquareShape) -> bool {
        self.0 & Self::bit(shape) != 0
    }

    const fn bit(shape: SquareShape) -> u64 {
        1 << shape.get()
    }
}

/// The shape with a number, for the tables. A number that names no shape fails the build.
pub(crate) const fn shape(number: u8) -> SquareShape {
    match SquareShape::new(number) {
        Some(shape) => shape,
        None => panic!("the tables name a shape that does not exist"),
    }
}

const fn rise(right: i8, bottom: i8, left: i8) -> Rise {
    Rise { right, bottom, left }
}

/// What a way of lying gives: one shape, or a fold that takes one of two.
enum Gives {
    Shape(SquareShape),
    Fold(&'static Fold),
}

const fn gives(number: u8) -> Gives {
    Gives::Shape(shape(number))
}

/// How far the bottom corner drops below the top for the shape of the steepest fall.
const STEEPEST_FALL: i8 = -2;

/// The shape of a square whose bottom corner is [`STEEPEST_FALL`] below its top, whatever the
/// other two corners do. The original tests for it first.
const STEEPEST_FALL_SHAPE: SquareShape = shape(5);

/// The shape for each way the corners can lie, as the original has them.
const SHAPES: [(Rise, Gives); 18] = [
    (rise(0, 0, 0), gives(0)),
    (rise(1, 2, 1), gives(1)),
    (rise(1, 1, 0), gives(2)),
    (rise(1, 0, -1), gives(3)),
    (rise(0, -1, -1), gives(4)),
    (rise(-1, -1, 0), gives(6)),
    (rise(-1, 0, 1), gives(7)),
    (rise(0, 1, 1), gives(8)),
    (rise(1, 0, 0), gives(31)),
    (rise(0, 0, 1), gives(32)),
    (rise(0, 0, -1), gives(33)),
    (rise(-1, 0, 0), gives(34)),
    (rise(0, 1, 0), Gives::Fold(&fold::BOTTOM_RAISED)),
    (rise(1, 1, 1), Gives::Fold(&fold::TOP_LOWERED)),
    (rise(-1, -1, -1), gives(39)),
    (rise(0, -1, 0), Gives::Fold(&fold::BOTTOM_LOWERED)),
    (rise(-1, 0, -1), Gives::Fold(&fold::SIDES_LOWERED)),
    (rise(1, 0, 1), Gives::Fold(&fold::SIDES_RAISED)),
];

/// The shape of a square, or `None` when its corners lie in a way the game has no shape for.
fn classify(rise: Rise, setting: Setting) -> Option<SquareShape> {
    if rise.bottom == STEEPEST_FALL {
        return Some(STEEPEST_FALL_SHAPE);
    }
    let (_, gives) = SHAPES.iter().find(|(known, _)| *known == rise)?;
    Some(match gives {
        Gives::Shape(shape) => *shape,
        Gives::Fold(fold) => fold.choose(setting),
    })
}

/// Gives every square its shape, row by row: z from 0 to height − 2 and, within each z, x from
/// 0 to width − 2. A fold reads the shapes the pass has already given to three neighbours, so
/// the order is part of the result.
pub(crate) fn shape_squares(map: &mut Map) -> Result<(), NoShape> {
    for z in map.square_rows() {
        for x in map.square_columns() {
            let top = map.at(x, z).height();
            let above_top = |x: usize, z: usize| map.at(x, z).height().cast_signed() - top.cast_signed();
            let rise = Rise {
                right: above_top(x + 1, z),
                bottom: above_top(x + 1, z + 1),
                left: above_top(x, z + 1),
            };
            let shape_at = |x: Option<usize>, z: Option<usize>| match (x, z) {
                (Some(x), Some(z)) => map.at(x, z).shape(),
                _ => Setting::OFF_THE_MAP,
            };
            let setting = Setting {
                first_column: x == 0,
                zero_height: top == 0,
                left: shape_at(x.checked_sub(1), Some(z)),
                right: shape_at(Some(x), z.checked_sub(1)),
                above: shape_at(x.checked_sub(1), z.checked_sub(1)),
            };
            let shape = classify(rise, setting).ok_or(NoShape { x, z, rise })?;
            map.at_mut(x, z).set_shape(shape);
        }
    }
    Ok(())
}
