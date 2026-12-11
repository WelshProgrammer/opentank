//! The radar map in the panel's top-left square: a picture of the level's
//! ground made at the set-up, shown through a polygon whose window the zoom
//! sizes, with a dot for each object over it.

mod ground;

#[cfg(test)]
mod tests;

use tt_formats::Fixed;
use tt_formats::dots::DotPictures;
use tt_formats::image::IndexedImage;
use tt_formats::model::FaceFlags;
use tt_formats::palette::Palette;
use tt_formats::texture::TexturePage;
use tt_map::ScreenPoint;
use tt_models::{Corners, Painter, Polygon, Surface, Texel, Vertex};
use tt_world::{Dot, DotKind, LOCAL_PLAYER, QuicksandShifts, World};

use super::gauge::{float, nearest, whole};
use crate::eye::eye;
use crate::picture;

/// The radar's zoom: 65,536 at the start, and from 65,536 to 196,608 in steps of 8,192.
const ZOOM_ONE: i32 = 65_536;
const ZOOM_MOST: i32 = 196_608;
const ZOOM_STEP: i32 = 8_192;

/// The sides of the ground picture and of the polygon's page, and the place of the picture
/// on the page.
const SIDE: usize = 128;
const PAGE: usize = 256;
const PAGE_AT: i32 = 64;

/// The square the radar fills on the surface at a zoom other than 65,536: its left, top
/// and side (picture (8, 8), 144 by 144, moved by 36 rows and 48 columns).
const SQUARE: (usize, usize, usize) = (56, 44, 144);

/// The polygon's vertices as the original makes them, y counted up from the surface's
/// bottom row: top, right, bottom and left.
const VERTICES: [(i16, i16); 4] = [(128, 508), (200, 436), (128, 364), (56, 436)];

/// The polygon's shade row and flags: fill 6, a texel through table 0, texel 0 left alone.
const SHADE_ROW: u8 = 19;
const FLAGS: FaceFlags = FaceFlags::TEXTURED.union(FaceFlags::KEYED);

/// The diamond copied to the screen: rows from 8 of the picture, the upper half
/// widening from columns 79 and 80, the lower narrowing from columns 9 and 150.
const DIAMOND_TOP: i32 = 8;
const DIAMOND_HALF: i32 = 72;

/// Where a dot's place is measured from on the surface, and the columns and rows a dot's
/// pixels may be written to.
const DOT_ORIGIN: (i32, i32) = (56, 44);
const DOT_COLUMNS: i32 = 200;
const DOT_ROWS: i32 = 188;

/// The dots' middle column from the polygon's left corner, and the picture's side.
const DOT_MIDDLE: i32 = 72;
const DOT_SPAN: f32 = 144.0;

/// The zoom a dot's size counts from and the zoom of each size more, I(39,321.6).
const SIZE_STEP: i32 = 39_322;

/// The entries of the dots' table: for each dot, by the number
/// [`DotKind::number`](tt_world::DotKind::number) gives, and each of the sizes 0 to 3, the
/// width, the height, and the column and row of its top left corner in that size's picture.
const DOT_TABLE: [[(u8, u8, u16, u16); 4]; 38] = [
    [(5, 5, 0, 0), (7, 7, 0, 0), (9, 9, 0, 0), (11, 11, 240, 0)],
    [(5, 5, 5, 0), (7, 7, 7, 0), (9, 9, 9, 0), (11, 11, 251, 0)],
    [(5, 5, 10, 0), (7, 7, 14, 0), (9, 9, 18, 0), (11, 11, 262, 0)],
    [(5, 5, 15, 0), (7, 7, 21, 0), (9, 9, 27, 0), (11, 11, 273, 0)],
    [(9, 9, 20, 0), (11, 11, 28, 0), (13, 13, 36, 0), (15, 15, 284, 0)],
    [(9, 9, 29, 0), (11, 11, 39, 0), (13, 13, 49, 0), (15, 15, 284, 15)],
    [(9, 9, 38, 0), (11, 11, 50, 0), (13, 13, 62, 0), (15, 15, 284, 30)],
    [(9, 9, 47, 0), (11, 11, 61, 0), (13, 13, 75, 0), (15, 15, 283, 45)],
    [(20, 20, 56, 0), (40, 40, 72, 0), (60, 60, 88, 0), (80, 80, 0, 0)],
    [
        (20, 20, 76, 0),
        (40, 40, 112, 0),
        (60, 60, 148, 0),
        (80, 80, 80, 0),
    ],
    [
        (20, 20, 96, 0),
        (40, 40, 152, 0),
        (60, 60, 208, 0),
        (80, 80, 160, 0),
    ],
    [
        (20, 20, 116, 0),
        (40, 40, 192, 0),
        (60, 60, 31, 0),
        (80, 80, 0, 80),
    ],
    [(5, 5, 0, 5), (7, 7, 0, 7), (9, 9, 0, 9), (11, 11, 262, 22)],
    [(5, 5, 5, 5), (7, 7, 7, 7), (9, 9, 9, 9), (11, 11, 273, 22)],
    [(5, 5, 10, 5), (7, 7, 14, 7), (9, 9, 18, 9), (11, 11, 240, 33)],
    [(5, 5, 15, 5), (7, 7, 21, 7), (9, 9, 27, 9), (11, 11, 251, 33)],
    [(5, 5, 20, 9), (7, 7, 28, 11), (9, 9, 36, 13), (11, 11, 240, 11)],
    [(5, 5, 25, 9), (7, 7, 35, 11), (9, 9, 45, 13), (11, 11, 251, 11)],
    [(5, 5, 30, 9), (7, 7, 42, 11), (9, 9, 54, 13), (11, 11, 262, 11)],
    [(5, 5, 35, 9), (7, 7, 49, 11), (9, 9, 63, 13), (11, 11, 273, 11)],
    [(5, 5, 40, 9), (7, 7, 56, 11), (9, 9, 72, 13), (11, 11, 240, 22)],
    [(5, 5, 45, 9), (7, 7, 63, 11), (9, 9, 0, 18), (11, 11, 251, 22)],
    [(3, 3, 136, 0), (5, 5, 232, 0), (7, 7, 49, 22), (9, 9, 273, 33)],
    [(5, 5, 139, 0), (7, 7, 237, 0), (9, 9, 31, 22), (13, 13, 255, 44)],
    [
        (7, 7, 144, 0),
        (9, 9, 244, 0),
        (13, 13, 60, 45),
        (15, 15, 268, 44),
    ],
    [
        (9, 9, 151, 0),
        (13, 13, 253, 0),
        (15, 15, 73, 45),
        (19, 19, 240, 59),
    ],
    [
        (13, 13, 160, 0),
        (15, 15, 266, 0),
        (19, 19, 268, 0),
        (23, 23, 259, 59),
    ],
    [
        (15, 15, 173, 0),
        (19, 19, 281, 0),
        (23, 23, 63, 22),
        (27, 27, 80, 80),
    ],
    [
        (9, 9, 136, 7),
        (13, 13, 253, 13),
        (15, 15, 73, 60),
        (19, 19, 107, 80),
    ],
    [
        (7, 7, 145, 9),
        (9, 9, 244, 9),
        (13, 13, 60, 58),
        (15, 15, 282, 60),
    ],
    [(5, 5, 152, 9), (7, 7, 237, 7), (9, 9, 40, 22), (13, 13, 126, 80)],
    [(3, 3, 157, 9), (5, 5, 232, 5), (7, 7, 56, 22), (9, 9, 282, 75)],
    [(5, 5, 50, 9), (7, 7, 0, 14), (9, 9, 9, 18), (11, 11, 262, 33)],
    [
        (9, 9, 0, 10),
        (11, 11, 7, 14),
        (11, 11, 18, 18),
        (15, 15, 240, 44),
    ],
    [
        (6, 6, 50, 14),
        (8, 8, 64, 18),
        (10, 10, 60, 75),
        (12, 12, 287, 84),
    ],
    [
        (9, 9, 9, 10),
        (13, 13, 0, 25),
        (15, 15, 70, 75),
        (17, 17, 139, 80),
    ],
    [(1, 1, 18, 14), (1, 1, 0, 24), (2, 2, 60, 89), (2, 2, 156, 80)],
    [(1, 1, 19, 14), (1, 1, 1, 24), (2, 2, 62, 89), (2, 2, 158, 80)],
];

/// The part of the page the polygon shows, in 16.16 texels: u0, v0, u1 and v1.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct Window {
    u0: i32,
    v0: i32,
    u1: i32,
    v1: i32,
}

impl Window {
    /// A square about the eye's x and z, each held to the map, half its side
    /// I(F((n − 1) × 65,536 / 2) / F(zoom) × 65,536), moved back inside the picture's texels
    /// where it would leave them.
    fn about((x, z): (Fixed, Fixed), n: i32, zoom: i32) -> Self {
        let last = (n - 1) << 16;
        let half = nearest(float(i64::from(last >> 1)) / float(i64::from(zoom)) * 65_536.0);
        let half = i32::try_from(half).unwrap_or(0);
        let low = PAGE_AT << 16;
        let high = (n + PAGE_AT - 1) << 16;
        let span = |middle: Fixed| {
            let middle = middle.0.clamp(0, last);
            let (mut first, mut end) = (middle - half + low, middle + half + low);
            if first < low {
                end += low - first;
                first = low;
            } else if end > high {
                first -= end - high;
                end = high;
            }
            (first, end)
        };
        let ((u0, u1), (v0, v1)) = (span(x), span(z));
        Self { u0, v0, u1, v1 }
    }

    /// The texel bytes the polygon's record takes, each value's whole part.
    fn texels(self) -> [i32; 4] {
        [self.u0 >> 16, self.v0 >> 16, self.u1 >> 16, self.v1 >> 16]
    }
}

/// The radar map of one level.
#[derive(Debug, Clone)]
pub(super) struct Radar<'a> {
    dots: DotPictures<'a>,
    /// The polygon's page: the ground picture at (64, 64), 0 elsewhere.
    page: Vec<u8>,
    /// The points along a side of the map, and along the other.
    sides: (i32, i32),
    zoom: i32,
    /// The part of the drawing surface the radar draws on, which keeps what it held.
    surface: Surface,
    /// Whether the diamond has reached the screen since the panel was last drawn whole.
    shown: bool,
}

impl<'a> Radar<'a> {
    /// The radar of `world` at the level's set-up, with the ground picture made from its
    /// map, liquids, terrain sprites, walls and switches in the colours of `palette`, its
    /// quicksand shifted by `shifts`.
    pub(super) fn new(
        dots: DotPictures<'a>,
        palette: &Palette,
        (world, shifts): (&World, &QuicksandShifts),
    ) -> Self {
        let picture = ground::picture(world, shifts, palette);
        let mut page = vec![0; PAGE * PAGE];
        let at = usize::try_from(PAGE_AT).unwrap_or(0);
        for (z, row) in picture.chunks(SIDE).enumerate() {
            let start = (at + z) * PAGE + at;
            page[start..start + SIDE].copy_from_slice(row);
        }
        let map = world.map();
        Self {
            dots,
            page,
            sides: (i32::from(map.width()), i32::from(map.height())),
            zoom: ZOOM_ONE,
            surface: Surface::game(),
            shown: false,
        }
    }

    /// A radar of a map `sides` points across with `page` for its page, for the tests.
    #[cfg(test)]
    fn bare(dots: DotPictures<'a>, page: Vec<u8>, sides: (i32, i32)) -> Self {
        Self {
            dots,
            page,
            sides,
            zoom: ZOOM_ONE,
            surface: Surface::game(),
            shown: false,
        }
    }

    /// The zoom in by 8,192 (key code 52) or out (code 51), held to its range.
    pub(super) fn zoom(&mut self, closer: bool) {
        let step = if closer { ZOOM_STEP } else { -ZOOM_STEP };
        self.zoom = (self.zoom + step).clamp(ZOOM_ONE, ZOOM_MOST);
    }

    /// The panel drawn whole covers the square with the panel's picture until the next
    /// redraw.
    pub(super) fn covered(&mut self) {
        self.shown = false;
    }

    /// The radar's part of the panel's step after a frame, with the panel shown, when the
    /// world plotted the `dots` of `world` for a redraw that was due. The window is placed
    /// about the eye of the map view at `view`; at a zoom other than 65,536 the square is
    /// filled with colour 0; the polygon shows the window of the ground picture; the dots go
    /// over it, and at a zoom of 65,536 dot 8 + the keyboard player at the eye after them;
    /// and the diamond goes to the screen.
    ///
    /// The polygon is drawn with fill 6, which leaves texel 0 alone (inferred: number 6 has no
    /// other use), with no clipping rectangle, as it lies inside the square.
    pub(super) fn redraw(&mut self, dots: &[Dot], world: &World, view: ScreenPoint, painter: Painter<'_>) {
        let seen = eye(view, world.map());
        let window = Window::about((seen.x, seen.z), self.sides.0, self.zoom);
        if self.zoom != ZOOM_ONE {
            let (left, top, side) = SQUARE;
            let width = usize::from(self.surface.width());
            for row in top..top + side {
                self.surface.pixels_mut()[row * width + left..row * width + left + side].fill(0);
            }
        }
        self.draw_polygon(window, painter);
        for dot in dots {
            self.draw_dot(*dot, window);
        }
        if let Some(eye) = self.eye_dot((seen.x, seen.z)) {
            self.draw_dot(eye, window);
        }
        self.shown = true;
    }

    /// At a zoom of 65,536, dot 8 + the keyboard player at the eye's x and z.
    fn eye_dot(&self, (x, z): (Fixed, Fixed)) -> Option<Dot> {
        (self.zoom == ZOOM_ONE).then_some(Dot {
            kind: DotKind::Flyer(LOCAL_PLAYER),
            x: x.0 / Fixed::ONE.0,
            z: z.0 / Fixed::ONE.0,
        })
    }

    fn draw_polygon(&mut self, window: Window, painter: Painter<'_>) {
        let [u0, v0, u1, v1] = window
            .texels()
            .map(|texel| u8::try_from(texel).unwrap_or(u8::MAX));
        let texels = [(u0, v0), (u1, v0), (u1, v1), (u0, v1)];
        let corners = VERTICES
            .iter()
            .zip(texels)
            .map(|((x, y), (u, v))| (Vertex { x: *x, y: *y }, Texel { u, v }));
        let corners: Vec<(Vertex, Texel)> = corners.collect();
        let Ok(corners) = <[(Vertex, Texel); 4]>::try_from(corners) else {
            return;
        };
        let polygon = Polygon::textured(0, SHADE_ROW, FLAGS, 0, &Corners::Four(corners));
        let Ok(image) = IndexedImage::new(PAGE, PAGE, &self.page) else {
            return;
        };
        let pages = [TexturePage(image)];
        let drawn = painter.with_pages(&pages).draw(&mut self.surface, &polygon);
        debug_assert!(drawn.is_ok(), "the polygon lies inside the surface");
    }

    /// A dot at its map point through the window, cut from the
    /// picture of the zoom's size.
    ///
    /// Dot 255, a tank of the keyboard player on no chain, reads past the table in the
    /// original and finds a height of 0 there, so it draws nothing (inferred from what follows
    /// the table in memory). No other dot reads past size 3.
    fn draw_dot(&mut self, dot: Dot, window: Window) {
        let size = self.size();
        let index = usize::from(dot.kind.number()) + DOT_TABLE.len() * size;
        let Some(&(w, h, column, row)) = DOT_TABLE
            .get(index % DOT_TABLE.len())
            .and_then(|sizes| sizes.get(index / DOT_TABLE.len()))
        else {
            return;
        };
        let Some((x, z)) = self.place(dot, window) else {
            return;
        };
        let Some((width, pixels)) = self.dots.picture(index_of(size)) else {
            return;
        };
        let (w, h) = (i32::from(w), i32::from(h));
        let left = (x + DOT_ORIGIN.0 - (w >> 1)).max(0);
        let top = (z + DOT_ORIGIN.1 - (h >> 1)).max(0);
        let surface_width = usize::from(self.surface.width());
        for j in 0..h {
            for i in 0..w {
                let (px, py) = (left + i, top + j);
                if !(0..DOT_COLUMNS).contains(&px) || !(0..DOT_ROWS).contains(&py) {
                    continue;
                }
                let source = (usize::from(row) + index_of(j)) * width + usize::from(column) + index_of(i);
                if let Some(&pixel) = pixels.get(source).filter(|pixel| **pixel != 0) {
                    self.surface.pixels_mut()[index_of(py) * surface_width + index_of(px)] = pixel;
                }
            }
        }
    }

    /// The dots' size, I(F(zoom − 65,536) / F(39,322) × 65,536) / 65,536 rounded down.
    fn size(&self) -> usize {
        let scaled = nearest(float(i64::from(self.zoom - ZOOM_ONE)) / float(i64::from(SIZE_STEP)) * 65_536.0);
        usize::try_from(scaled >> 16).unwrap_or(0)
    }

    /// Where on the square the dot at map point (x, z) goes, from the polygon's top corner,
    /// or `None` outside the window.
    fn place(&self, dot: Dot, window: Window) -> Option<(i32, i32)> {
        let (side, rows) = self.sides;
        let [u0, v0, u1, v1] = window.texels();
        let (x, z) = (dot.x.clamp(0, side - 1), dot.z.clamp(0, side - 1));
        let inside =
            (u0 - PAGE_AT..=u1 - PAGE_AT + 1).contains(&x) && (v0 - PAGE_AT..=v1 - PAGE_AT + 1).contains(&z);
        if !inside {
            return None;
        }
        let (x, z) = (x - (u0 - PAGE_AT), z - (v0 - PAGE_AT));
        let (half_x, half_z) = (i64::from(x) * 32_768, i64::from(z) * 32_768);
        let across = whole(half_x - half_z);
        let down = whole(half_x + half_z);
        let zoomed = |value: i64| {
            whole(nearest(
                float(value * 65_536) * float(i64::from(self.zoom)) / 65_536.0,
            ))
        };
        let spread = |value: i64, points: i32| {
            let scaled = nearest(
                float(nearest(float(value * 65_536) * DOT_SPAN)) / float(i64::from(points - 1) * 65_536)
                    * 65_536.0,
            );
            if scaled + 32_768 >= 0 {
                (scaled + 32_768) >> 16
            } else {
                -((-32_768 - scaled) >> 16)
            }
        };
        let x = spread(zoomed(across), side) + i64::from(DOT_MIDDLE);
        let z = spread(zoomed(down), rows);
        Some((i32::try_from(x).ok()?, i32::try_from(z).ok()?))
    }

    /// The diamond copied from the radar's surface to `screen` at the same
    /// place, nothing see-through, once a redraw has put it there. On a larger
    /// picture it goes `down` as many rows as the panel.
    pub(super) fn draw(&self, screen: &mut Surface, down: i32) {
        if !self.shown {
            return;
        }
        let width = usize::from(self.surface.width());
        let screen_width = usize::from(screen.width());
        let (left, top) = (i32::from(picture::LEFT), i32::from(picture::TOP));
        for r in 0..DIAMOND_HALF {
            let rows = [
                (DIAMOND_TOP + r, 79 - r, 80 + r),
                (DIAMOND_TOP + DIAMOND_HALF + r, 9 + r, 150 - r),
            ];
            for (y, first, last) in rows {
                for x in first..=last {
                    let from = index_of(y + top) * width + index_of(x + left);
                    let to = index_of(y + top + down) * screen_width + index_of(x + left);
                    if let (Some(&pixel), Some(target)) =
                        (self.surface.pixels().get(from), screen.pixels_mut().get_mut(to))
                    {
                        *target = pixel;
                    }
                }
            }
        }
    }
}

/// A count or place known to be at least 0 as an index.
fn index_of(value: impl TryInto<usize>) -> usize {
    value.try_into().unwrap_or(0)
}
