//! Whether an instance is in view, and the radius the test gives each model.

#[cfg(test)]
mod tests;

use tt_formats::Fixed;
use tt_formats::model::ModelTable;
use tt_formats::objects::TypeNumber;
use tt_formats::pictures::{PictureTable, Rectangle};
use tt_map::{ScreenPoint, map_pixel};
use tt_maths::{rounded, single};

use crate::object::Bounds;

/// A value the game holds for its high resolution: the pixels a map point covers, in
/// 16.16.
const PIXELS_PER_POINT: i32 = 2_224_365;

/// The map view: where it stands on the map's plane, whether the panel is shown, and the
/// size of the picture it lies in.
///
/// It is the picture less a border of 8 pixels all round, and less the 160 columns of the
/// panel on the left while that is shown. In the original's picture of 640 by 480 that is
/// 624 or 464 columns at column 8 or 168, and 464 rows at row 8. The world's tests take that
/// picture; a larger one is for drawing alone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MapView {
    /// The map pixel at the picture's first column and row.
    pub at: ScreenPoint,
    /// Whether the panel is shown.
    pub panel: bool,
    /// The picture's columns and rows.
    pub picture: (u16, u16),
}

impl MapView {
    /// The border round the map view.
    pub const BORDER: u16 = 8;

    /// The columns of the panel.
    pub const PANEL: u16 = 160;

    /// The original's picture: 640 columns and 480 rows.
    pub const ORIGINAL: (u16, u16) = (640, 480);

    /// The map view at `at` of the original's picture, with the panel shown or not.
    #[must_use]
    pub const fn original(at: ScreenPoint, panel: bool) -> Self {
        Self {
            at,
            panel,
            picture: Self::ORIGINAL,
        }
    }

    /// The map view's first column in the picture.
    #[must_use]
    pub fn left(self) -> u16 {
        Self::BORDER + if self.panel { Self::PANEL } else { 0 }
    }

    /// The map view's first row in the picture.
    #[must_use]
    pub fn top(self) -> u16 {
        Self::BORDER
    }

    /// The map view's columns.
    #[must_use]
    pub fn width(self) -> u16 {
        self.picture.0 - 2 * Self::BORDER - if self.panel { Self::PANEL } else { 0 }
    }

    /// The map view's rows.
    #[must_use]
    pub fn height(self) -> u16 {
        self.picture.1 - 2 * Self::BORDER
    }

    /// The view test of mode 3, or 4 with the panel: whether map pixel `pixel`
    /// lies in the map view, and its place from the map view's top left. The test takes
    /// columns from 8, or from 160 with the panel, up to 632, and rows from 8 up to 472, of
    /// the original's picture, 8 short of its right and bottom edges in a larger one; the
    /// place takes off the border, and the panel's 160 with it shown.
    #[must_use]
    pub fn test(self, pixel: ScreenPoint) -> (bool, (i32, i32)) {
        let border = i32::from(Self::BORDER);
        let panel = if self.panel { i32::from(Self::PANEL) } else { 0 };
        let p = i32::from(pixel.x) - i32::from(self.at.x);
        let q = i32::from(pixel.y) - i32::from(self.at.y);
        let right = i32::from(self.picture.0) - border;
        let bottom = i32::from(self.picture.1) - border;
        let first = if self.panel { panel } else { border };
        let accepted = (first..right).contains(&p) && (border..bottom).contains(&q);
        (accepted, (p - border - panel, q - border))
    }

    /// Whether an instance at map pixel `pixel` whose model has `radius` is in view:
    /// the view test takes its place, or the square that reaches `radius`
    /// pixels from that place each way meets the map view, the far side and the bottom
    /// counting the column and row past the last.
    #[must_use]
    pub fn holds(&self, pixel: ScreenPoint, radius: i32) -> bool {
        let (accepted, (x, y)) = self.test(pixel);
        let (width, height) = (i32::from(self.width()), i32::from(self.height()));
        accepted || (x + radius >= 0 && x - radius <= width && y + radius >= 0 && y - radius <= height)
    }

    /// Whether an instance at `position`, on a map `side` points along a side, is in view
    /// when its model has `radius`.
    #[must_use]
    pub fn sees(&self, side: u8, position: [i32; 3], radius: i32) -> bool {
        self.holds(map_pixel(position.map(Fixed), side), radius)
    }
}

/// A square over 65,536, the square worked in double precision and [`rounded`].
fn square(value: i64) -> i64 {
    #[expect(clippy::cast_precision_loss, reason = "the value goes through a float")]
    let value = value as f64;
    i64::from(rounded(value * value / f64::from(Fixed::ONE.0)))
}

fn root(sum: i64) -> i64 {
    i64::try_from(u64::try_from(sum).unwrap_or(0).isqrt()).unwrap_or(i64::MAX)
}

/// The radius of a picture model whose face has `rectangle`: the length of half its width,
/// an odd width rounded down, and its whole height, in pixels and rounded.
#[must_use]
pub fn picture_radius(rectangle: Rectangle) -> i32 {
    let span = |first: u8, last: u8| (i64::from(last) - i64::from(first) + 1).abs();
    let (width, height) = (span(rectangle.u0, rectangle.u1), span(rectangle.v0, rectangle.v1));
    let across = (width & -2) * 32_768;
    let up = height * i64::from(Fixed::ONE.0);
    let length = root(square(up) + square(across));
    i32::try_from(((length + 128) * 256).div_euclid(i64::from(Fixed::ONE.0))).unwrap_or(i32::MAX)
}

/// The radius of a model with the box `bounds`: how far the box's farthest corner is from
/// the model's origin, in pixels and rounded.
#[must_use]
pub fn box_radius(bounds: &Bounds) -> i32 {
    let far = |axis: usize| {
        let (least, greatest) = (bounds.lowest[axis].0, bounds.highest[axis].0);
        i64::from(greatest.max(least.wrapping_abs()))
    };
    let length = root(square(far(1)) + square(far(0)) + square(far(2)));
    let scale = single(PIXELS_PER_POINT);
    #[expect(
        clippy::cast_precision_loss,
        reason = "a length of a box fits a double exactly"
    )]
    let pixels = rounded(scale * length.wrapping_mul(256) as f64 / f64::from(Fixed::ONE.0));
    pixels.wrapping_add(32_768).div_euclid(Fixed::ONE.0)
}

/// The radius of model `number`: a picture's from its rectangle, any other model's from its
/// box, and 0 for a type with neither. The level's set-up fills the table of radii with it,
/// set by set.
#[must_use]
pub fn radius(models: &ModelTable, pictures: &PictureTable, number: TypeNumber) -> i32 {
    if let Some(picture) = pictures.of_type(number) {
        return picture_radius(picture.rectangle());
    }
    models
        .model(number)
        .map_or(0, |model| box_radius(&Bounds::of(model)))
}
