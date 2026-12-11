//! The box around an object's model and the reaches the hit tests take from it.

use tt_formats::Fixed;
use tt_formats::level::Position;
use tt_formats::model::Model;
use tt_formats::pictures::Rectangle;
use tt_maths::{rounded, single};

/// One model unit in 16.16 map points: a map point holds 256 of them.
const MODEL_UNIT: i32 = Fixed::ONE.0 / 256;

/// The box around an object's model, in map points from the object's own position.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, serde::Serialize, serde::Deserialize)]
pub struct Bounds {
    /// The lowest x, y and z.
    pub lowest: Position,
    /// The highest x, y and z.
    pub highest: Position,
}

/// What a picture's half height in pixels is divided by to give its box in map points: each
/// pixel is 1,930.87 of a map point's 65,536. The game keeps it for its high resolution.
const PICTURE_SCALE: i32 = 2_224_365;

/// What the box of a picture model multiplies [`PICTURE_SCALE`] by, in 16.16, for a
/// picture's half width: the square root of 2.
const DIAGONAL: i32 = 92_672;

/// A count of pixels over `scale`, as 16.16 map points for a picture's box. The pixels and
/// the quotient each go through single precision first, as in the original.
fn picture_reach(pixels: u8, scale: i32) -> Fixed {
    let pixels = single(i32::from(pixels) * Fixed::ONE.0);
    Fixed(rounded(pixels / f64::from(scale) * f64::from(Fixed::ONE.0)))
}

/// How far the makers of wheels, engines and weapons have a part's box reach along x and z at
/// the least: 0.85 of a map point.
const PART_REACH: i32 = 55_705;

impl Bounds {
    /// The box with its x and z widened to reach at least 0.85 of a map point each way, as
    /// the makers of wheels, engines and weapons widen theirs.
    #[must_use]
    pub fn widened(self) -> Self {
        let [x0, y0, z0] = self.lowest;
        let [x1, y1, z1] = self.highest;
        let low = |edge: Fixed| Fixed(edge.0.min(-PART_REACH));
        let high = |edge: Fixed| Fixed(edge.0.max(PART_REACH));
        Self {
            lowest: [low(x0), y0, low(z0)],
            highest: [high(x1), y1, high(z1)],
        }
    }

    /// The box of a picture model, from its rectangle on a texture page. Half the rectangle's
    /// height in pixels, rounded down, sets how far the box reaches above and below the
    /// middle. Half its width, divided by the square root of 2, sets how far it reaches along
    /// x and along z.
    #[must_use]
    pub fn of_picture(rectangle: Rectangle) -> Self {
        #[expect(clippy::cast_precision_loss, reason = "the product fits a double exactly")]
        let across_scale = {
            let product = i64::from(DIAGONAL) * i64::from(PICTURE_SCALE);
            rounded(product as f64 / f64::from(Fixed::ONE.0))
        };
        let across = picture_reach((rectangle.u1 - rectangle.u0) / 2, across_scale);
        let up = picture_reach((rectangle.v1 - rectangle.v0) / 2, PICTURE_SCALE);
        let highest = [across, up, across];
        Self {
            lowest: highest.map(|reach| Fixed(-reach.0)),
            highest,
        }
    }

    /// The box of `model`: the lowest and highest of its vertices along each axis. A model
    /// with no vertices gives a box of zeros.
    #[must_use]
    pub fn of(model: &Model) -> Self {
        let axes = |point: &tt_formats::model::Point| [point.x, point.y, point.z];
        let reach = |pick: fn(i16, i16) -> i16| {
            let found = model.vertices().iter().map(axes).reduce(|found, point| {
                [
                    pick(found[0], point[0]),
                    pick(found[1], point[1]),
                    pick(found[2], point[2]),
                ]
            });
            found
                .unwrap_or_default()
                .map(|value| Fixed(i32::from(value) * MODEL_UNIT))
        };
        Self {
            lowest: reach(i16::min),
            highest: reach(i16::max),
        }
    }
}

/// The three reaches the hit tests read of an object.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, serde::Serialize, serde::Deserialize)]
pub struct Reaches {
    /// The reach of the object's sphere.
    pub sphere: Fixed,
    /// R1, the reach across the object's y axis.
    pub across: Fixed,
    /// R2, the reach along the object's y axis.
    pub along: Fixed,
}

impl Reaches {
    /// The reaches every maker gives an object once its box is known. The sphere's is the
    /// farthest the box goes from 0 along any axis, R1 the farthest along x or z and R2 the
    /// farthest along y.
    #[must_use]
    pub fn of(bounds: &Bounds) -> Self {
        let far = |axis: usize| {
            let (least, greatest) = (bounds.lowest[axis].0, bounds.highest[axis].0);
            greatest.max(least.wrapping_abs())
        };
        let across = far(0).max(far(2));
        Self {
            sphere: Fixed(across.max(far(1))),
            across: Fixed(across),
            along: Fixed(far(1)),
        }
    }

    /// The reaches of a tank with its box: R1 and R2 as for any object, and a sphere that
    /// reaches as far as the box goes along x or z, whatever its height.
    #[must_use]
    pub fn of_tank(bounds: &Bounds) -> Self {
        let reaches = Self::of(bounds);
        Self {
            sphere: reaches.across,
            ..reaches
        }
    }
}
