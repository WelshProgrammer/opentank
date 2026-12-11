//! The textured fills, one for four vertices and one for three.

use tt_formats::Fixed;
use tt_formats::model::Sides;
use tt_formats::texture::TexturePage;

use super::{Bounds, Edge, Outline, Run, Span, Stop, Walk, slope};
use crate::error::Error;
use crate::polygon::{Texel, Vertex};
use crate::surface::Surface;

/// A texture page's pixels: 256 rows of 256.
pub(crate) type Page = [u8; TexturePage::SIZE * TexturePage::SIZE];

/// What a triangle's u and v start above their vertex's: a half.
const TRIANGLE_START: i32 = Fixed::ONE.0 / 2;

/// A texture coordinate, or its step from one pixel to the next, as the pixel loop holds it: a
/// whole byte that wraps within the page, and a fraction.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Part {
    whole: u8,
    fraction: u16,
}

impl Part {
    /// The low 24 bits of a 16.16 value.
    fn of(value: i32) -> Self {
        let [_, whole, high, low] = value.to_be_bytes();
        Self {
            whole,
            fraction: u16::from_be_bytes([high, low]),
        }
    }

    /// Adds `step`: its fraction, then its whole byte with the carry and with `extra`.
    fn add(&mut self, step: Self, extra: bool) {
        let (fraction, carry) = self.fraction.overflowing_add(step.fraction);
        let (fraction, spill) = fraction.overflowing_add(u16::from(extra));
        self.fraction = fraction;
        self.whole = self
            .whole
            .wrapping_add(step.whole)
            .wrapping_add(u8::from(carry || spill));
    }
}

/// A place on a page and the step to the next pixel's, both in 16.16.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Sweep {
    u: i32,
    v: i32,
    du: i32,
    dv: i32,
}

impl Sweep {
    /// Walks a row from its first pixel: the texels of the first `skip` pixels are passed over,
    /// and `put` is given the place among `pixels` of each pixel after them, the pixel and its
    /// texel.
    ///
    /// The original's loop has a slip, kept here. Beside v's fraction it keeps a 16-bit sum,
    /// 0 at the start of each row, that gains `dv × 256 + du` at every pixel from the whole
    /// bytes of the two steps. Each time that sum overflows, v's fraction gains 1.
    fn fill(self, skip: usize, pixels: &mut [u8], page: &Page, put: &mut impl FnMut(usize, &mut u8, u8)) {
        let (mut u, mut v) = (Part::of(self.u), Part::of(self.v));
        let (du, dv) = (Part::of(self.du), Part::of(self.dv));
        let slack_step = u16::from_be_bytes([dv.whole, du.whole]);
        let mut slack = 0_u16;
        let mut step = |pixel: Option<(usize, &mut u8)>| {
            if let Some((place, pixel)) = pixel {
                put(
                    place,
                    pixel,
                    page[usize::from(u16::from_be_bytes([v.whole, u.whole]))],
                );
            }
            u.add(du, false);
            let (sum, overflow) = slack.overflowing_add(slack_step);
            slack = sum;
            v.add(dv, overflow);
        };
        for _ in 0..skip {
            step(None);
        }
        for pixel in pixels.iter_mut().enumerate() {
            step(Some(pixel));
        }
    }
}

/// The u and v a side carries up its edges. They step with each edge's slope and carry on
/// from one edge to the next.
#[derive(Debug, Clone, Copy)]
struct Carried {
    edge: Edge,
    u: i32,
    v: i32,
    du: i32,
    dv: i32,
}

impl Carried {
    /// The values at the start of `edge`, with `lead` added to both.
    fn new(corners: &Corners<'_>, edge: Edge, lead: i32) -> Self {
        let Texel { u, v } = corners.texels[edge.from];
        let mut carried = Self {
            edge,
            u: i32::from(u) * Fixed::ONE.0 + lead,
            v: i32::from(v) * Fixed::ONE.0 + lead,
            du: 0,
            dv: 0,
        };
        carried.set_steps(corners, edge);
        carried
    }

    fn set_steps(&mut self, corners: &Corners<'_>, edge: Edge) {
        let rise = i32::from(corners.vertices[edge.to].y) - i32::from(corners.vertices[edge.from].y);
        let (from, to) = (corners.texels[edge.from], corners.texels[edge.to]);
        self.edge = edge;
        self.du = slope(i32::from(to.u) - i32::from(from.u), rise);
        self.dv = slope(i32::from(to.v) - i32::from(from.v), rise);
    }

    /// Moves up one row. `edge` is the edge the side is on after the move: when it has
    /// changed, the steps are worked out again and u and v stay where they are.
    fn advance(&mut self, corners: &Corners<'_>, edge: Edge) {
        self.u = self.u.wrapping_add(self.du);
        self.v = self.v.wrapping_add(self.dv);
        if edge != self.edge {
            self.set_steps(corners, edge);
        }
    }
}

/// A polygon's vertices and the place on the page of each.
#[derive(Debug, Clone, Copy)]
struct Corners<'a> {
    vertices: &'a [Vertex],
    texels: &'a [Texel],
}

/// What a textured fill draws from.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Source<'a> {
    /// The texture page.
    pub(crate) page: &'a Page,
    /// The place on the page of each vertex.
    pub(crate) texels: &'a [Texel],
}

/// The rows and texels of the textured fill, which the see-through fills that read a texture
/// share: `put` is given each pixel's column and row, the pixel and its texel. Both routines
/// leave out the row of the polygon's highest vertex.
///
/// A row cut on the left steps through the texels of the pixels cut from it, so the pixels
/// that are left take the texels they have in the whole row.
///
/// # Errors
///
/// [`Error::OffSurface`] when a row runs past the surface, with nothing drawn.
pub(crate) fn textured(
    surface: &mut Surface,
    outline: &Outline<'_>,
    sides: Sides,
    bounds: Bounds,
    source: &Source<'_>,
    mut put: impl FnMut(usize, i32, &mut u8, u8),
) -> Result<(), Error> {
    bounds.check(outline, Stop::BeforeTop, surface)?;
    let corners = Corners {
        vertices: outline.vertices(),
        texels: source.texels,
    };
    let walk = outline.walk(Stop::BeforeTop);
    let width = surface.width();
    let span = |run: Run| bounds.span(run, width);
    let mut draw = |span: Span, sweep: Sweep| {
        let (y, first) = (span.y, span.columns.start);
        if let Some(pixels) = surface.row_mut(y).get_mut(span.columns) {
            sweep.fill(span.skip, pixels, source.page, &mut |place, pixel, texel| {
                put(first + place, y, pixel, texel);
            });
        }
    };
    match sides {
        Sides::Three => triangle(walk, &corners, outline.start(), span, &mut draw),
        Sides::Four => four_sided(walk, &corners, span, &mut draw),
    }
    Ok(())
}

/// Four vertices: both sides carry u and v, starting at their vertex's with nothing added, and
/// each row steps from the left-hand pair to the right-hand pair in as many steps as it has
/// pixels before anything is cut from it.
fn four_sided(
    mut walk: Walk<'_>,
    corners: &Corners<'_>,
    span: impl Fn(Run) -> Option<Span>,
    draw: &mut impl FnMut(Span, Sweep),
) {
    let mut left = Carried::new(corners, walk.left(), 0);
    let mut right = Carried::new(corners, walk.right(), 0);
    loop {
        if let Some(span) = span(walk.run()) {
            let sweep = Sweep {
                u: left.u,
                v: left.v,
                du: right.u.wrapping_sub(left.u).wrapping_div(span.length),
                dv: right.v.wrapping_sub(left.v).wrapping_div(span.length),
            };
            draw(span, sweep);
        }
        if !walk.advance() {
            return;
        }
        left.advance(corners, walk.left());
        right.advance(corners, walk.right());
    }
}

/// Three vertices: only the left-hand side carries u and v, starting a half above its
/// vertex's, and one pair of steps serves every row.
fn triangle(
    mut walk: Walk<'_>,
    corners: &Corners<'_>,
    start: usize,
    span: impl Fn(Run) -> Option<Span>,
    draw: &mut impl FnMut(Span, Sweep),
) {
    let (du, dv) = gradient(corners, start, walk.left(), walk.right());
    let mut left = Carried::new(corners, walk.left(), TRIANGLE_START);
    loop {
        if let Some(span) = span(walk.run()) {
            let (u, v) = (left.u, left.v);
            draw(span, Sweep { u, v, du, dv });
        }
        if !walk.advance() {
            return;
        }
        left.advance(corners, walk.left());
    }
}

/// A point of a triangle for [`gradient`]: its column, and its u and v as whole numbers.
#[derive(Debug, Clone, Copy)]
struct Place {
    x: i32,
    u: i32,
    v: i32,
}

impl Place {
    fn of(corners: &Corners<'_>, at: usize) -> Self {
        let Texel { u, v } = corners.texels[at];
        Self {
            x: i32::from(corners.vertices[at].x),
            u: i32::from(u),
            v: i32::from(v),
        }
    }
}

/// The low 16 bits of a value as a signed number.
fn low_word(value: i32) -> i32 {
    let [.., high, low] = value.to_be_bytes();
    i32::from(i16::from_be_bytes([high, low]))
}

/// The low 16 bits of a value as an unsigned number.
fn low_word_unsigned(value: i32) -> i32 {
    let [.., high, low] = value.to_be_bytes();
    i32::from(u16::from_be_bytes([high, low]))
}

/// The low 8 bits of a value as a signed number.
fn low_byte(value: i32) -> i32 {
    let [.., low] = value.to_be_bytes();
    i32::from(i8::from_be_bytes([low]))
}

/// The steps in u and v from one pixel to the next for a whole triangle, as the original
/// works them out from two points on one row, `width` columns apart. A width of 0
/// gives 0 for both.
fn across(left: Place, right: Place, width: i32) -> (i32, i32) {
    if width == 0 {
        return (0, 0);
    }
    (slope(right.u - left.u, width), slope(right.v - left.v, width))
}

/// The steps in u and v from one pixel to the next for a whole triangle. `left` and `right`
/// are the first edges of the two sides.
///
/// When two vertices share the bottom row, the steps run between them. When the two upper
/// vertices share a row, the steps run between those. Otherwise the lower of the two is the
/// middle vertex, and the steps run between it and the point level with it on the long edge.
/// That point's x, u and v are kept to 16 bits, and the width is read as unsigned.
///
/// The original has a slip, kept here: when the long edge is the left-hand one, the difference
/// in u along it is cut to a signed byte before it is used, so a difference of 128 or more
/// goes wrong.
fn gradient(corners: &Corners<'_>, start: usize, left: Edge, right: Edge) -> (i32, i32) {
    let row = |at: usize| i32::from(corners.vertices[at].y);
    let place = |at: usize| Place::of(corners, at);
    if left.from != start || right.from != start {
        let (left, right) = (place(left.from), place(right.from));
        return across(left, right, right.x - left.x);
    }
    if row(left.to) == row(right.to) {
        let (left, right) = (place(left.to), place(right.to));
        return across(left, right, right.x - left.x);
    }
    let long_is_left = row(left.to) > row(right.to);
    let (middle, far) = if long_is_left {
        (right.to, left.to)
    } else {
        (left.to, right.to)
    };
    let part = u32::try_from(row(middle) - row(start))
        .unwrap_or_default()
        .wrapping_mul(Fixed::ONE.0.unsigned_abs())
        .checked_div(u32::try_from(row(far) - row(start)).unwrap_or_default())
        .and_then(|part| i32::try_from(part).ok())
        .unwrap_or_default();
    let (from, to, middle) = (place(start), place(far), place(middle));
    let along = |from: i32, difference: i32| {
        low_word(from.wrapping_add(difference.wrapping_mul(part).div_euclid(Fixed::ONE.0)))
    };
    let u_difference = if long_is_left {
        low_byte(to.u - from.u)
    } else {
        to.u - from.u
    };
    let level = Place {
        x: along(from.x, to.x - from.x),
        u: along(from.u, u_difference),
        v: along(from.v, to.v - from.v),
    };
    let (left, right) = if long_is_left {
        (level, middle)
    } else {
        (middle, level)
    };
    across(left, right, low_word_unsigned(right.x - left.x))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn page(texel: impl Fn(u8, u8) -> u8) -> Box<Page> {
        let page: Vec<u8> = (0..=u8::MAX)
            .flat_map(|v| (0..=u8::MAX).map(move |u| (u, v)))
            .map(|(u, v)| texel(u, v))
            .collect();
        page.try_into().unwrap()
    }

    fn swept(sweep: Sweep, texel: impl Fn(u8, u8) -> u8) -> [u8; 6] {
        let page = page(texel);
        let mut pixels = [0; 6];
        sweep.fill(0, &mut pixels, &page, &mut |_, pixel, texel| *pixel = texel);
        pixels
    }

    fn triangle_steps(corners: [(i16, i16, u8, u8); 3]) -> (i32, i32) {
        let vertices = corners.map(|(x, y, ..)| Vertex { x, y });
        let texels = corners.map(|(.., u, v)| Texel { u, v });
        let outline = Outline::new(&vertices).unwrap();
        let walk = outline.walk(Stop::BeforeTop);
        let corners = Corners {
            vertices: &vertices,
            texels: &texels,
        };
        gradient(&corners, outline.start(), walk.left(), walk.right())
    }

    #[test]
    fn u_is_a_sum_of_24_bits_that_wraps_within_the_page() {
        let sweep = |du| Sweep {
            u: 3 * Fixed::ONE.0 / 2,
            v: 0,
            du,
            dv: 0,
        };
        assert_eq!(swept(sweep(Fixed::ONE.0 / 2), |u, _| u), [1, 2, 2, 3, 3, 4]);
        assert_eq!(swept(sweep(-Fixed::ONE.0 / 2), |u, _| u), [1, 1, 0, 0, 255, 255]);
        assert_eq!(swept(sweep(-Fixed::ONE.0 / 2), |_, v| v), [0; 6]);
    }

    #[test]
    fn the_whole_bytes_of_the_steps_leak_into_the_fraction_of_v() {
        let sweep = Sweep {
            u: 0,
            v: 16 * Fixed::ONE.0 + (Fixed::ONE.0 - 1),
            du: 0,
            dv: 128 * Fixed::ONE.0,
        };
        // Every second pixel the 16-bit sum overflows at 2 × 128 × 256. The first carry finds
        // the fraction full and moves v on a whole row: 17 where 16 was due.
        assert_eq!(swept(sweep, |_, v| v), [16, 144, 17, 145, 17, 145]);
        let level = Sweep {
            dv: 0,
            du: 255 * Fixed::ONE.0,
            ..sweep
        };
        assert_eq!(swept(level, |_, v| v), [16; 6]);
        assert_eq!(swept(level, |u, _| u), [0, 255, 254, 253, 252, 251]);
    }

    #[test]
    fn a_row_cut_on_the_left_steps_through_the_pixels_cut_from_it() {
        let sweep = Sweep {
            u: 0,
            v: 16 * Fixed::ONE.0 + (Fixed::ONE.0 - 1),
            du: 3 * Fixed::ONE.0,
            dv: 128 * Fixed::ONE.0,
        };
        let cut = |texel: fn(u8, u8) -> u8| {
            let page = page(texel);
            let mut pixels = [0; 4];
            sweep.fill(2, &mut pixels, &page, &mut |_, pixel, texel| *pixel = texel);
            pixels
        };
        assert_eq!(swept(sweep, |_, v| v), [16, 144, 17, 145, 17, 145]);
        assert_eq!(cut(|_, v| v), [17, 145, 17, 145]);
        assert_eq!(cut(|u, _| u), [6, 9, 12, 15]);
    }

    #[test]
    fn two_vertices_on_the_bottom_row_set_the_steps() {
        let steps = triangle_steps([(8, 0, 40, 7), (0, 0, 8, 3), (4, 6, 0, 0)]);
        assert_eq!(steps, (4 * Fixed::ONE.0, Fixed::ONE.0 / 2));
        assert_eq!(
            triangle_steps([(3, 0, 40, 7), (3, 0, 8, 3), (4, 6, 0, 0)]),
            (0, 0)
        );
    }

    #[test]
    fn two_vertices_on_the_top_row_set_the_steps() {
        let steps = triangle_steps([(4, 0, 0, 0), (0, 5, 10, 50), (8, 5, 30, 10)]);
        assert_eq!(steps, (5 * Fixed::ONE.0 / 2, -5 * Fixed::ONE.0));
    }

    #[test]
    fn the_middle_vertex_and_the_point_level_with_it_set_the_steps() {
        let steps = triangle_steps([(0, 0, 0, 0), (0, 4, 0, 40), (8, 8, 80, 80)]);
        assert_eq!(steps, (10 * Fixed::ONE.0, 0));
    }

    #[test]
    fn a_long_left_edge_cuts_its_difference_in_u_to_a_signed_byte() {
        // The point halfway up the long edge should have a u of 100. With 200 read as −56 it
        // has −28, and the step to the middle vertex's 0 comes out as 7 where −25 was due.
        let steps = triangle_steps([(8, 0, 0, 0), (0, 8, 200, 80), (8, 4, 0, 40)]);
        assert_eq!(steps, (7 * Fixed::ONE.0, 0));
        let whole = triangle_steps([(8, 0, 0, 0), (0, 8, 100, 80), (8, 4, 0, 40)]);
        assert_eq!(whole, (-25 * Fixed::ONE.0 / 2, 0));
    }

    #[test]
    fn the_width_is_read_as_unsigned() {
        let steps = triangle_steps([(0, 0, 0, 0), (8, 4, 80, 0), (0, 8, 0, 0)]);
        assert_eq!(steps, ((-80 * Fixed::ONE.0) / 65_528, 0));
    }
}
