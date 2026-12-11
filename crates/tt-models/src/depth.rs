//! The depth surface of the depth order, which the original does not have: for each pixel, the
//! depth of the nearest solid model face drawn there so far.

#[cfg(test)]
mod tests;

use tt_formats::Fixed;

/// The fractional bits a plane keeps beyond those of a 16.16 depth.
const FINE: u32 = 16;

/// The steepest a plane may be, in its own units for one pixel, so that no sum it makes for a
/// pixel of a 16-bit surface overflows.
const STEEPEST: f64 = 1_099_511_627_776.0;

/// The depth of a polygon at each pixel: a plane through its corners in the view's 16.16 depth,
/// where a higher depth is nearer the viewer. A pixel is taken at its middle, and its depth is
/// held between the nearest and the farthest corner's.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Plane {
    at: i64,
    across: i64,
    up: i64,
    farthest: i32,
    nearest: i32,
}

impl Plane {
    /// One depth at every pixel.
    #[must_use]
    pub fn level(depth: i32) -> Self {
        Self {
            at: i64::from(depth) << FINE,
            across: 0,
            up: 0,
            farthest: depth,
            nearest: depth,
        }
    }

    /// The depth of a key, which is a depth in whole units, at every pixel.
    #[must_use]
    pub fn of_key(key: i32) -> Self {
        let depth =
            (i64::from(key) * i64::from(Fixed::ONE.0)).clamp(i64::from(i32::MIN), i64::from(i32::MAX));
        Self::level(i32::try_from(depth).unwrap_or_default())
    }

    /// The plane through `corners`, each a column, a row and a depth in 16.16. Of the
    /// triangles three corners make, the one that covers the most of the surface gives the
    /// slopes, and with no such triangle every pixel takes the corners' mean depth.
    pub(crate) fn through(corners: &[[i32; 3]]) -> Self {
        let depths = || corners.iter().map(|[.., depth]| *depth);
        let (farthest, nearest) = (
            depths().min().unwrap_or_default(),
            depths().max().unwrap_or_default(),
        );
        let scale = f64::from(Fixed::ONE.0);
        let point = |index: usize| {
            let [x, y, depth] = corners[index];
            [f64::from(x) / scale, f64::from(y) / scale, f64::from(depth)]
        };
        let triples: &[[usize; 3]] = match corners.len() {
            3 => &[[0, 1, 2]],
            4 => &[[0, 1, 2], [0, 1, 3], [0, 2, 3], [1, 2, 3]],
            _ => &[],
        };
        let steepest = triples
            .iter()
            .map(|triple| triple.map(point))
            .map(|[a, b, c]| {
                let (one, two) = (sub(b, a), sub(c, a));
                (one[0] * two[1] - one[1] * two[0], a, one, two)
            })
            .filter(|(area, ..)| *area != 0.0)
            .max_by(|(one, ..), (two, ..)| one.abs().total_cmp(&two.abs()));
        let Some((area, origin, one, two)) = steepest else {
            let sum: i64 = depths().map(i64::from).sum();
            let mean = sum / i64::try_from(corners.len().max(1)).unwrap_or(1);
            return Self {
                farthest,
                nearest,
                ..Self::level(i32::try_from(mean).unwrap_or_default())
            };
        };
        let fine = f64::from(1_u32 << FINE);
        let slope = |slope: f64| (slope * fine).clamp(-STEEPEST, STEEPEST);
        let across = slope((one[2] * two[1] - one[1] * two[2]) / area);
        let up = slope((one[0] * two[2] - one[2] * two[0]) / area);
        let at = origin[2] * fine + across * (0.5 - origin[0]) + up * (0.5 - origin[1]);
        Self {
            at: whole(at),
            across: whole(across),
            up: whole(up),
            farthest,
            nearest,
        }
    }

    /// The same plane `across` columns right and `up` rows up: its depth at a pixel is the
    /// depth this plane has that far left and down.
    #[must_use]
    pub fn moved(self, across: i16, up: i16) -> Self {
        Self {
            at: self.at - self.across * i64::from(across) - self.up * i64::from(up),
            ..self
        }
    }

    /// The depth at column `x` and row `y`, counted up from the bottom of the surface.
    pub(crate) fn at(&self, x: usize, y: i32) -> i32 {
        let x = i64::try_from(x).unwrap_or(i64::MAX >> FINE);
        let depth = self.at + self.across * x + self.up * i64::from(y);
        let depth = (depth >> FINE).clamp(i64::from(self.farthest), i64::from(self.nearest));
        i32::try_from(depth).unwrap_or_default()
    }
}

/// `b` less `a`.
fn sub(b: [f64; 3], a: [f64; 3]) -> [f64; 3] {
    [b[0] - a[0], b[1] - a[1], b[2] - a[2]]
}

/// `value` rounded to the nearest whole number, held to what an `i64` holds.
#[expect(
    clippy::cast_possible_truncation,
    reason = "the cast saturates, and the planes are held well inside it"
)]
fn whole(value: f64) -> i64 {
    value.round() as i64
}

/// How a polygon meets the depth surface.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Depth {
    /// Its key at every pixel: a liquid's piece, a flat picture, a marker or a triangle made
    /// outside a model.
    Key,
    /// A plane through its corners, which shadows have.
    Plane(Plane),
    /// A model face's plane, which a solid fill writes.
    Face(Plane),
}

/// The depth of the nearest solid model face drawn at each pixel of a surface.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Depths {
    width: usize,
    values: Vec<i32>,
}

impl Depths {
    /// What a pixel holds before anything is drawn there.
    const FARTHEST: i32 = i32::MIN;

    /// The depths of a surface of `width` by `height` pixels, with nothing drawn.
    #[must_use]
    pub fn new(width: u16, height: u16) -> Self {
        Self {
            width: usize::from(width),
            values: vec![Self::FARTHEST; usize::from(width) * usize::from(height)],
        }
    }

    /// Forgets everything drawn, and takes the size `width` by `height`.
    pub fn reset(&mut self, width: u16, height: u16) {
        self.width = usize::from(width);
        self.values.clear();
        self.values
            .resize(usize::from(width) * usize::from(height), Self::FARTHEST);
    }

    /// The place of column `x` and row `y` among the values.
    fn place(&self, x: usize, y: i32) -> Option<usize> {
        let y = usize::try_from(y).ok()?;
        (x < self.width).then_some(y * self.width + x)
    }
}

/// A polygon's depth test: what it is tested against, its plane and whether it writes.
pub(crate) struct Test<'a> {
    pub(crate) depths: &'a mut Depths,
    pub(crate) plane: Plane,
    pub(crate) writes: bool,
}

impl Test<'_> {
    /// Calls `draw` for the pixel at column `x` and row `y` when nothing nearer has been drawn
    /// there. When `draw` says it wrote the pixel and the test writes, the pixel takes the
    /// plane's depth. A pixel past the depths is drawn and keeps nothing.
    pub(crate) fn pixel(&mut self, x: usize, y: i32, draw: impl FnOnce() -> bool) {
        let depth = self.plane.at(x, y);
        match self
            .depths
            .place(x, y)
            .and_then(|place| self.depths.values.get_mut(place))
        {
            Some(held) if depth >= *held => {
                if draw() && self.writes {
                    *held = depth;
                }
            }
            Some(_) => {}
            None => {
                draw();
            }
        }
    }
}
