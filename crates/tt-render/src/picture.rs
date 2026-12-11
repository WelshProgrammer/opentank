//! The picture the game puts on the screen: a part of the surface it draws on.

use tt_map::ScreenPoint;
use tt_models::{Clip, Surface};
use tt_world::local::view::MapView;

/// The width of the original's picture.
pub const WIDTH: u16 = 640;

/// The height of the original's picture.
pub const HEIGHT: u16 = 480;

/// The column of the drawing surface the picture starts at: the original draws the logo
/// screen from it, and its map loop puts the view's first column there. The 48 columns
/// before it hold a square that starts to the left of the picture.
pub const LEFT: u16 = 48;

/// The row of the drawing surface the picture starts at, counted from the top, where the
/// logo screen starts too. The 36 rows before it hold the tallest square that starts
/// above the picture, and on the game's surface of 552 rows the same 36 are left below.
pub const TOP: u16 = 36;

/// The map view of a frame drawn with the view at `at` and the panel shown or not, in the
/// original's picture.
#[must_use]
pub fn map_view(at: ScreenPoint, panel: bool) -> MapView {
    MapView::original(at, panel)
}

/// The size of the picture a frame is drawn into: the original's 640 by 480, or larger. The
/// surface round it keeps the original's margins, 48 columns either side and 36 rows above
/// and below.
///
/// A larger picture is centred on the original's, so it shows the same middle with more
/// round it. The original's picture lies [`Layout::shift`] in from its top left.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Layout {
    width: u16,
    height: u16,
}

impl Default for Layout {
    fn default() -> Self {
        Self::ORIGINAL
    }
}

impl Layout {
    /// The original's picture.
    pub const ORIGINAL: Self = Self {
        width: WIDTH,
        height: HEIGHT,
    };

    /// The most columns or rows a picture takes.
    pub const LARGEST: u16 = 4_096;

    /// A picture of `width` by `height`, each held between the original's and
    /// [`Layout::LARGEST`] and rounded down to an even count, so that the original's
    /// picture lies a whole number of pixels in from either edge.
    #[must_use]
    pub fn new(width: u32, height: u32) -> Self {
        let side = |pixels: u32, least: u16| {
            let held = pixels.clamp(u32::from(least), u32::from(Self::LARGEST)) & !1;
            u16::try_from(held).unwrap_or(least)
        };
        Self {
            width: side(width, WIDTH),
            height: side(height, HEIGHT),
        }
    }

    /// The picture `surface` holds: the surface less its margins, and the original's for a
    /// surface no larger than the game's.
    #[must_use]
    pub fn of(surface: &Surface) -> Self {
        let margins = (2 * LEFT, 2 * TOP);
        Self::new(
            u32::from(surface.width().saturating_sub(margins.0)),
            u32::from(surface.height().saturating_sub(margins.1)),
        )
    }

    /// The picture a map view zoomed out to `quarters` quarters is drawn in before it is
    /// shrunk into this one: this one's size times the zoom, as [`Layout::new`] holds it,
    /// with the zoom first held to what keeps both sides within [`Layout::LARGEST`]. Four
    /// quarters and fewer give this picture.
    #[must_use]
    pub fn zoomed(self, quarters: u8) -> Self {
        let largest = u32::from(Self::LARGEST) * 4;
        let most = (largest / u32::from(self.width)).min(largest / u32::from(self.height));
        let quarters = u32::from(quarters).clamp(4, most.max(4));
        Self::new(
            u32::from(self.width) * quarters / 4,
            u32::from(self.height) * quarters / 4,
        )
    }

    /// The picture's columns.
    #[must_use]
    pub fn width(self) -> u16 {
        self.width
    }

    /// The picture's rows.
    #[must_use]
    pub fn height(self) -> u16 {
        self.height
    }

    /// A cleared surface for the picture, the game's for the original's.
    #[must_use]
    pub fn surface(self) -> Surface {
        Surface::new(self.width + 2 * LEFT, self.height + 2 * TOP)
    }

    /// The columns and rows from the picture's top left to the original's picture centred
    /// in it: (0, 0) for the original's.
    #[must_use]
    pub fn shift(self) -> (i16, i16) {
        let half = |side: u16, original: u16| (side - original).cast_signed() / 2;
        (half(self.width, WIDTH), half(self.height, HEIGHT))
    }

    /// The map pixel at the picture's top left when the original's picture has `view` there.
    #[must_use]
    pub fn drawn_at(self, view: ScreenPoint) -> ScreenPoint {
        let (across, down) = self.shift();
        ScreenPoint {
            x: view.x.wrapping_sub(across),
            y: view.y.wrapping_sub(down),
        }
    }

    /// The map view of the picture when the original's picture has `view` at its top left,
    /// with the panel shown or not. It is for drawing: the world's tests take
    /// [`map_view`].
    #[must_use]
    pub fn map_view(self, view: ScreenPoint, panel: bool) -> MapView {
        MapView {
            at: self.drawn_at(view),
            panel,
            picture: (self.width, self.height),
        }
    }

    /// The rows the panel's picture, 480 rows tall, lies down from the picture's top: it
    /// stands at the left edge, centred from top to bottom.
    #[must_use]
    pub fn panel_top(self) -> i32 {
        i32::from(self.shift().1)
    }

    /// The picture as a clipping rectangle of its surface, rows counted from the bottom.
    pub(crate) fn clip(self) -> Clip {
        let (left, top) = (LEFT.cast_signed(), TOP.cast_signed());
        Clip {
            x0: left,
            y0: top,
            x1: left + self.width.cast_signed() - 1,
            y1: top + self.height.cast_signed() - 1,
        }
    }

    /// The picture as a clipping rectangle of the game's surface that holds the original's
    /// picture, reaching past that surface by [`Layout::shift`] on every side: what a
    /// frame's lists are filled against before they move to the picture's own surface.
    pub(crate) fn about_original(self) -> Clip {
        let (across, down) = self.shift();
        let original = Self::ORIGINAL.clip();
        Clip {
            x0: original.x0 - across,
            y0: original.y0 - down,
            x1: original.x1 + across,
            y1: original.y1 + down,
        }
    }
}

/// Copies the picture out of `surface` into `picture`, in rows from the top, in place of
/// what `picture` held: as many columns and rows as [`Layout::of`] gives the surface. A
/// surface smaller than the game's gives fewer pixels than the picture has.
pub fn copy(surface: &Surface, picture: &mut Vec<u8>) {
    let layout = Layout::of(surface);
    let columns = usize::from(LEFT)..usize::from(LEFT + layout.width);
    picture.clear();
    surface
        .pixels()
        .chunks_exact(usize::from(surface.width()).max(1))
        .skip(usize::from(TOP))
        .take(usize::from(layout.height))
        .filter_map(|row| row.get(columns.clone()))
        .for_each(|row| picture.extend_from_slice(row));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A surface the size of the game's whose pixel at column `x` of row `y` from the top is
    /// `x + 7 × y`, cut to a byte.
    fn patterned() -> Surface {
        let mut surface = Surface::game();
        let width = usize::from(surface.width());
        for (at, pixel) in surface.pixels_mut().iter_mut().enumerate() {
            *pixel = (at % width + 7 * (at / width)).to_le_bytes()[0];
        }
        surface
    }

    #[test]
    fn the_picture_is_640_by_480_from_column_48_of_row_36_from_the_top() {
        let surface = patterned();
        let mut picture = vec![9; 5];
        copy(&surface, &mut picture);
        assert_eq!(picture.len(), 640 * 480);
        let at = |x: usize, y: usize| (48 + x + 7 * (36 + y)).to_le_bytes()[0];
        for (x, y) in [(0, 0), (1, 0), (639, 0), (0, 1), (320, 240), (0, 479), (639, 479)] {
            assert_eq!(picture[y * 640 + x], at(x, y), "column {x} of row {y}");
        }
        assert_eq!(picture[0], surface.pixels()[36 * 736 + 48]);
        assert_eq!(picture[640 * 480 - 1], surface.pixels()[515 * 736 + 687]);
    }

    #[test]
    fn a_surface_smaller_than_the_games_gives_a_short_picture() {
        let mut picture = Vec::new();
        copy(&Surface::new(687, 100), &mut picture);
        assert_eq!(picture.len(), 0);
        copy(&Surface::new(736, 100), &mut picture);
        assert_eq!(picture.len(), 640 * 64);
        copy(&Surface::new(0, 0), &mut picture);
        assert_eq!(picture.len(), 0);
    }

    #[test]
    fn a_larger_picture_keeps_the_margins_and_centres_the_originals() {
        let layout = Layout::new(961, 541);
        assert_eq!((layout.width(), layout.height()), (960, 540));
        assert_eq!(layout.shift(), (160, 30));
        let surface = layout.surface();
        assert_eq!((surface.width(), surface.height()), (1_056, 612));
        assert_eq!(Layout::of(&surface), layout);
        assert_eq!(Layout::of(&Surface::game()), Layout::ORIGINAL);
        assert_eq!(Layout::new(100, 9_000), Layout::new(640, 4_096));
        let view = ScreenPoint { x: 10, y: -5 };
        assert_eq!(layout.drawn_at(view), ScreenPoint { x: -150, y: -35 });
        assert_eq!(Layout::ORIGINAL.drawn_at(view), view);
        let clip = layout.clip();
        assert_eq!((clip.x0, clip.y0, clip.x1, clip.y1), (48, 36, 1_007, 575));
        let about = layout.about_original();
        assert_eq!((about.x0, about.y0, about.x1, about.y1), (-112, 6, 847, 545));
        let mut picture = Vec::new();
        copy(&surface, &mut picture);
        assert_eq!(picture.len(), 960 * 540);
    }

    #[test]
    fn a_zoomed_picture_is_the_zoom_times_as_large_within_the_largest() {
        let sides = |layout: Layout| (layout.width(), layout.height());
        let wide = Layout::new(960, 540);
        assert_eq!(wide.zoomed(4), wide);
        assert_eq!(wide.zoomed(1), wide);
        assert_eq!(sides(wide.zoomed(5)), (1_200, 674));
        assert_eq!(sides(wide.zoomed(12)), (2_880, 1_620));
        let large = Layout::new(1_920, 1_080);
        assert_eq!(sides(large.zoomed(12)), (3_840, 2_160), "held to 2");
        assert_eq!(sides(Layout::new(4_096, 2_160).zoomed(8)), (4_096, 2_160));
    }
}
