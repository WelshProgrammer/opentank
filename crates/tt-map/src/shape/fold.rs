//! Squares that fold: the five ways of lying for which the original picks one of two shapes by
//! the shapes it has already given to the square's neighbours.

use tt_formats::tiles::SquareShape;

use super::{ShapeSet, shape};

/// What a fold looks at: where the square is and the shapes of three squares the pass reached
/// before it.
#[derive(Debug, Clone, Copy)]
pub(super) struct Setting {
    /// Whether the square is in column 0.
    pub first_column: bool,
    /// Whether the square's top corner is at height 0.
    pub zero_height: bool,
    /// The shape of the square at (x − 1, z), up and to the left on screen.
    pub left: SquareShape,
    /// The shape of the square at (x, z − 1), up and to the right on screen.
    pub right: SquareShape,
    /// The shape of the square at (x − 1, z − 1), straight up on screen.
    pub above: SquareShape,
}

impl Setting {
    /// The shape a neighbour off the map counts as.
    pub(super) const OFF_THE_MAP: SquareShape = SquareShape::FLAT;
}

/// Where a rule applies.
#[derive(Debug, Clone, Copy)]
enum Place {
    Anywhere,
    FirstColumn,
    ZeroHeight,
}

/// One rule of a fold: the shape it gives when the square is in its place and each neighbour's
/// shape is in its set.
#[derive(Debug, Clone, Copy)]
struct Rule {
    place: Place,
    left: ShapeSet,
    right: ShapeSet,
    above: ShapeSet,
    gives: SquareShape,
}

impl Rule {
    /// A rule that always gives shape `number`, to be narrowed by the methods below.
    const fn gives(number: u8) -> Self {
        Self {
            place: Place::Anywhere,
            left: ShapeSet::ALL,
            right: ShapeSet::ALL,
            above: ShapeSet::ALL,
            gives: shape(number),
        }
    }

    const fn in_first_column(mut self) -> Self {
        self.place = Place::FirstColumn;
        self
    }

    const fn at_zero_height(mut self) -> Self {
        self.place = Place::ZeroHeight;
        self
    }

    const fn left(mut self, numbers: &[u8]) -> Self {
        self.left = ShapeSet::of(numbers);
        self
    }

    const fn right(mut self, numbers: &[u8]) -> Self {
        self.right = ShapeSet::of(numbers);
        self
    }

    const fn right_not(mut self, numbers: &[u8]) -> Self {
        self.right = ShapeSet::of(numbers).inverse();
        self
    }

    const fn above(mut self, numbers: &[u8]) -> Self {
        self.above = ShapeSet::of(numbers);
        self
    }

    const fn above_not(mut self, numbers: &[u8]) -> Self {
        self.above = ShapeSet::of(numbers).inverse();
        self
    }

    fn fits(&self, setting: Setting) -> bool {
        let in_place = match self.place {
            Place::Anywhere => true,
            Place::FirstColumn => setting.first_column,
            Place::ZeroHeight => setting.zero_height,
        };
        in_place
            && self.left.holds(setting.left)
            && self.right.holds(setting.right)
            && self.above.holds(setting.above)
    }
}

/// A way of lying that takes one of two shapes: the rules, tried in order, and the shape when
/// none fits.
#[derive(Debug)]
pub(super) struct Fold {
    rules: &'static [Rule],
    otherwise: SquareShape,
}

impl Fold {
    /// The shape of the first rule that fits, or the fold's last resort.
    pub(super) fn choose(&self, setting: Setting) -> SquareShape {
        self.rules
            .iter()
            .find(|rule| rule.fits(setting))
            .map_or(self.otherwise, |rule| rule.gives)
    }
}

/// The bottom corner one level above the other three: shape 35 or 36.
pub(super) const BOTTOM_RAISED: Fold = Fold {
    rules: &[
        Rule::gives(35).at_zero_height(),
        Rule::gives(35).in_first_column(),
        Rule::gives(35).left(&[0, 6, 28, 29, 32, 33, 37, 38, 39, 40]),
        Rule::gives(35).right(&[0, 4, 27, 29, 30, 31, 34, 37, 38, 39, 40]),
    ],
    otherwise: shape(36),
};

/// The bottom corner one level below the other three: shape 41 or 42.
pub(super) const BOTTOM_LOWERED: Fold = Fold {
    rules: &[Rule::gives(42).left(&[6]).right(&[4])],
    otherwise: shape(41),
};

/// The top corner one level below the other three: shape 37 or 38.
pub(super) const TOP_LOWERED: Fold = Fold {
    rules: &[
        Rule::gives(37).in_first_column(),
        Rule::gives(37).left(&[7]).right(&[3]),
        Rule::gives(37).left(&[8]).right(&[2]),
        Rule::gives(37).left(&[1, 7, 30, 34, 35, 36, 43, 44]),
        Rule::gives(37).right(&[1, 3, 29, 33, 35, 36, 43, 44]),
    ],
    otherwise: shape(38),
};

/// The neighbours to the left for which [`SIDES_RAISED`] looks only at whether the right one is
/// shape 44.
const RAISED_BY_RIGHT: &[u8] = &[1, 8, 30, 34, 35, 36, 37, 43];

/// The right and left corners one level above the top and bottom: shape 45 or 46.
pub(super) const SIDES_RAISED: Fold = Fold {
    rules: &[
        Rule::gives(45).in_first_column(),
        Rule::gives(46).left(&[44]).right(&[44]),
        Rule::gives(45).left(&[34]).right(&[3]),
        Rule::gives(45).left(&[7]).right(&[33]),
        Rule::gives(45).left(&[34]).right(&[33]),
        Rule::gives(45).left(&[43]).right(&[3]),
        Rule::gives(45).left(&[7]).right(&[43]),
        Rule::gives(46).left(&[43]).right(&[44]).above_not(&[46]),
        Rule::gives(46).left(&[44]).right(&[43]).above_not(&[46]),
        Rule::gives(45).left(&[43]).right(&[33]),
        Rule::gives(45).left(&[34]).right(&[43]),
        Rule::gives(45).left(&[43]).right(&[43]).above(&[45]),
        Rule::gives(45).left(RAISED_BY_RIGHT).right(&[44]),
        Rule::gives(46).left(RAISED_BY_RIGHT),
        Rule::gives(45).right_not(&[1, 2, 29, 33, 35, 36, 38, 43]),
        Rule::gives(45).left(&[44]),
    ],
    otherwise: shape(46),
};

/// The neighbours to the left for which [`SIDES_LOWERED`] looks only at whether the right one
/// is shape 6 or 7.
const LOWERED_BY_RIGHT: &[u8] = &[4, 5, 27, 31, 41, 42, 45];

/// The right and left corners one level below the top and bottom: shape 43 or 44.
///
/// Where both neighbours are shape 45 and the one above is not 44, the original gives 43 only
/// when the square at (x + 1, z) is not shape 1. The pass has not reached that square, so its
/// shape is left over from the level loaded before, or 0 in a fresh process. The rule here takes
/// it as 0, and no square on the retail disc reaches the case.
pub(super) const SIDES_LOWERED: Fold = Fold {
    rules: &[
        Rule::gives(44).in_first_column(),
        Rule::gives(44).left(&[46]).right(&[46]),
        Rule::gives(43).left(&[45]).right(&[46]).above_not(&[43]),
        Rule::gives(43).left(&[46]).right(&[45]).above_not(&[43]),
        Rule::gives(43).left(&[31, 45, 46]).right(&[32]),
        Rule::gives(43).left(&[31]).right(&[45, 46]),
        Rule::gives(43).left(&[45, 46]).right(&[2]),
        Rule::gives(44).left(&[45]).right(&[45]).above(&[44]),
        Rule::gives(43).left(&[45]).right(&[45]),
        Rule::gives(43).left(LOWERED_BY_RIGHT).right(&[6, 7]),
        Rule::gives(44).left(LOWERED_BY_RIGHT),
        Rule::gives(43).right_not(&[5, 6, 28, 32, 41, 42, 45]),
        Rule::gives(43).left(&[3]),
    ],
    otherwise: shape(44),
};
