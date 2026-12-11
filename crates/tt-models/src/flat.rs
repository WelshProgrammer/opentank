//! Flat pictures: the record the original makes of a picture model, and the
//! routine that copies its rectangle of a texture page to the surface.

#[cfg(test)]
mod tests;

use std::ops::Range;

use tt_formats::frames::Frame;
use tt_formats::model::{Face, FaceFlags, Sides};
use tt_formats::pictures::{Picture, Rectangle};
use tt_formats::texture::TexturePage;

use crate::build::{Placement, Scene};
use crate::clip::Clip;
use crate::depth::{Depth, Test};
use crate::error::{Error, Unsupported};
use crate::ink::Ink;
use crate::polygon::{Paint, Polygon, Texel, Vertex};
use crate::surface::Surface;

/// What the one face of a picture model holds as it is drawn: its page within its set, a
/// rectangle of the page and its flags.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Shown {
    page: u8,
    pub(crate) rectangle: Rectangle,
    flags: FaceFlags,
}

impl Shown {
    /// The picture's own rectangle and flags.
    pub(crate) fn whole(picture: &Picture) -> Self {
        Self {
            page: picture.page(),
            rectangle: picture.rectangle(),
            flags: picture.flags(),
        }
    }

    /// A frame of a picture animation as the original writes it onto the face: the frame's
    /// rectangle and its kind's flags, on the page the face has.
    pub(crate) fn frame(picture: &Picture, frame: Frame) -> Self {
        Self {
            page: picture.page(),
            rectangle: frame.rectangle,
            flags: frame.kind.flags(),
        }
    }
}

/// The record of a picture model whose face holds `shown`, with its middle at `at` on the
/// surface.
///
/// Its flags are the picture's with the placement's, its page is the picture's counted from
/// the placement's first page, and its key is the [`Scene::point_key`] of the placement's
/// position. Its shade row is the placement's first plus its ambient level and the scene's
/// when the placement's flags have [`FaceFlags::SHADED`]. Without it the original leaves the
/// row the record held before, and here it is 0. Only the routine `SHADED` picks reads the
/// row, and no picture or frame has `SHADED` of its own.
pub(crate) fn record_of(scene: &Scene, placement: &Placement, shown: Shown, at: Vertex) -> Polygon {
    let rectangle = shown.rectangle;
    let shade_row = if placement.flags.contains(FaceFlags::SHADED) {
        placement
            .first_shade_row
            .wrapping_add(placement.ambient)
            .wrapping_add(scene.ambient)
    } else {
        0
    };
    let mut vertices = [Vertex::default(); Face::MAX_CORNERS];
    vertices[0] = at;
    let mut texels = [Texel::default(); Face::MAX_CORNERS];
    texels[0] = Texel {
        u: rectangle.u0,
        v: rectangle.v0,
    };
    texels[1] = Texel {
        u: rectangle.u1,
        v: rectangle.v1,
    };
    Polygon {
        key: scene.point_key(placement.matrix.translation()),
        shade_row,
        flags: shown.flags | placement.flags,
        sides: Sides::Four,
        vertices,
        paint: Paint::Texture {
            page: u16::from(shown.page).wrapping_add(placement.first_page),
            texels,
        },
        depth: Depth::Key,
    }
}

/// Whether the original keeps a picture of `rectangle` with its middle at `at` for a view
/// that shows the columns and rows of `view`.
///
/// The picture is dropped when its columns sx − w / 2 to sx + w / 2 − 1, or its rows
/// sy − h / 2 to sy + h / 2 − 1, all fall outside the view's. w and h are the rectangle's
/// width and height, halved rounding down, and sx and sy the middle's column and its row from
/// the top of the game's surface, all as signed 16-bit numbers.
pub(crate) fn in_view(rectangle: Rectangle, at: Vertex, view: Clip) -> bool {
    let half = |side: u16| i16::try_from(side / 2).unwrap_or(i16::MAX);
    let (across, down) = (half(rectangle.width()), half(rectangle.height()));
    let from_top = |row: i16| Surface::GAME_HEIGHT.cast_signed().wrapping_sub(row);
    let row = from_top(at.y);
    let (first_row, past_last_row) = (from_top(view.y1).wrapping_sub(1), from_top(view.y0));
    at.x.wrapping_sub(across) <= view.x1
        && at.x.wrapping_add(across).wrapping_sub(1) >= view.x0
        && row.wrapping_sub(down) < past_last_row
        && row.wrapping_add(down).wrapping_sub(1) >= first_row
}

/// The four ways a flat picture is copied to the surface.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Routine {
    /// A texel that is not 0 is stored.
    Copy,
    /// The heat haze: the page says where on the surface each pixel is copied from.
    Displace,
    /// A texel that is not 0 is blended through table B with what is under it.
    Blend,
    /// A texel that is not 0 goes through table A at the record's shade row, and what comes
    /// out is blended through table B with what is under it.
    ShadedBlend,
}

impl Routine {
    /// The routine for `flags`. [`FaceFlags::BLENDED`] picks a blend over a copy. A copy with
    /// [`FaceFlags::DISPLACES`] is the heat haze, and a blend with [`FaceFlags::SHADED`] is
    /// shaded first.
    pub(crate) fn of(flags: FaceFlags) -> Self {
        match (
            flags.contains(FaceFlags::BLENDED),
            flags.contains(FaceFlags::SHADED),
            flags.contains(FaceFlags::DISPLACES),
        ) {
            (false, _, false) => Self::Copy,
            (false, _, true) => Self::Displace,
            (true, false, _) => Self::Blend,
            (true, true, _) => Self::ShadedBlend,
        }
    }
}

/// The pixels of the surface a picture covers, as the original works them out,
/// and the texel of each.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Area {
    left: i32,
    bottom: i32,
    columns: Range<i32>,
    rows: Range<i32>,
    from: Texel,
    to: Texel,
}

impl Area {
    /// The whole picture. With w the last column of the rectangle less the first, as a signed
    /// byte, plus 1, the columns start w / 2, rounded down, to the left of the middle and
    /// there are w of them. The rows go the same way by the height, counted up from the
    /// bottom of the surface. A width or a height of 0 or less leaves nothing.
    fn new(middle: Vertex, from: Texel, to: Texel) -> Self {
        let side = |first: u8, last: u8| i32::from(last.wrapping_sub(first).cast_signed()) + 1;
        let (width, height) = (side(from.u, to.u), side(from.v, to.v));
        let left = i32::from(middle.x) - width.div_euclid(2);
        let bottom = i32::from(middle.y) - height.div_euclid(2);
        Self {
            left,
            bottom,
            columns: left..left + width.max(0),
            rows: bottom..bottom + height.max(0),
            from,
            to,
        }
    }

    /// The part of the picture in columns `x0` to `x1` and rows `y0` to `y1`, both ends
    /// included.
    fn cut(self, clip: Clip) -> Self {
        let [x0, y0, x1, y1] = [clip.x0, clip.y0, clip.x1, clip.y1].map(i32::from);
        Self {
            columns: self.columns.start.max(x0)..self.columns.end.min(x1 + 1),
            rows: self.rows.start.max(y0)..self.rows.end.min(y1 + 1),
            ..self
        }
    }

    fn is_empty(&self) -> bool {
        self.columns.is_empty() || self.rows.is_empty()
    }

    /// The part of the picture with its middle at `middle` that lies on `surface` and in
    /// `clip`, or `None` when no pixel of it does.
    ///
    /// # Errors
    ///
    /// [`Unsupported::Clipped`] when no rectangle is set and part of the picture is off the
    /// surface.
    fn on(
        surface: &Surface,
        clip: Option<Clip>,
        middle: Vertex,
        [from, to]: [Texel; 2],
    ) -> Result<Option<Self>, Unsupported> {
        let whole = Self::new(middle, from, to);
        let on_surface = Clip {
            x0: 0,
            y0: 0,
            x1: i16::try_from(i32::from(surface.width()) - 1).unwrap_or(i16::MAX),
            y1: i16::try_from(i32::from(surface.height()) - 1).unwrap_or(i16::MAX),
        };
        let area = whole.clone().cut(on_surface);
        let area = match clip {
            Some(clip) => area.cut(clip),
            None if area.is_empty() || area == whole => area,
            None => return Err(Unsupported::Clipped),
        };
        Ok((!area.is_empty()).then_some(area))
    }

    /// The texels of row `row` of the surface, from the first column kept. The picture's
    /// lowest row takes the rectangle's last row and each row above it the row before, and a
    /// row starts at the rectangle's first column. Both wrap round the page.
    fn texels<'a>(
        &self,
        page: &'a [u8; TexturePage::SIZE * TexturePage::SIZE],
        row: i32,
    ) -> impl Iterator<Item = u8> + use<'a> {
        let [up, ..] = (row - self.bottom).to_le_bytes();
        let [along, ..] = (self.columns.start - self.left).to_le_bytes();
        let v = usize::from(self.to.v.wrapping_sub(up));
        let first = self.from.u.wrapping_add(along);
        let count = usize::try_from(self.columns.end - self.columns.start).unwrap_or(0);
        (0..count).map(move |step| {
            let [step, ..] = step.to_le_bytes();
            page[v * TexturePage::SIZE + usize::from(first.wrapping_add(step))]
        })
    }

    /// The signed 16-bit words the heat haze reads for row `row` of the
    /// surface: the low byte at the texel of the first column kept and the high byte one
    /// place on in the page, and then two columns on for each word, wrapping round the row.
    /// The word at the page's last byte has a high byte of 0.
    fn words<'a>(
        &self,
        page: &'a [u8; TexturePage::SIZE * TexturePage::SIZE],
        row: i32,
    ) -> impl Iterator<Item = i16> + use<'a> {
        let [up, ..] = (row - self.bottom).to_le_bytes();
        let [along, ..] = (self.columns.start - self.left).to_le_bytes();
        let v = usize::from(self.to.v.wrapping_sub(up));
        let first = self.from.u.wrapping_add(along);
        (0..).map(move |step: usize| {
            let [step, ..] = (step * 2).to_le_bytes();
            let at = v * TexturePage::SIZE + usize::from(first.wrapping_add(step));
            i16::from_le_bytes([page[at], page.get(at + 1).copied().unwrap_or(0)])
        })
    }
}

/// Draws the rectangle `from` to `to` of `page` with its middle at `middle`, cut to `clip` and
/// to the surface. A texel of 0 is passed over. Any other is stored, or with `blend` goes
/// through it with the pixel under it. With a depth test, a pixel is drawn only where it
/// passes.
///
/// # Errors
///
/// [`Unsupported::Clipped`] when no rectangle is set and part of the picture is off the
/// surface, and [`Error::ShadeRow`] when a blending picture reads a row its table lacks. The
/// surface is left as it was.
pub(crate) fn draw(
    surface: &mut Surface,
    clip: Option<Clip>,
    (blend, mut test): (Option<Ink<'_>>, Option<&mut Test<'_>>),
    page: &[u8; TexturePage::SIZE * TexturePage::SIZE],
    middle: Vertex,
    [from, to]: [Texel; 2],
) -> Result<(), Error> {
    let Some(area) = Area::on(surface, clip, middle, [from, to])? else {
        return Ok(());
    };
    if let Some(ink) = blend.filter(Ink::refuses_sources) {
        for row in area.rows.clone() {
            area.texels(page, row)
                .try_for_each(|texel| ink.index(texel, 0).map(drop))?;
        }
    }
    let columns =
        usize::try_from(area.columns.start).unwrap_or(0)..usize::try_from(area.columns.end).unwrap_or(0);
    for row in area.rows.clone() {
        let Some(pixels) = surface.row_mut(row).get_mut(columns.clone()) else {
            continue;
        };
        for ((x, pixel), texel) in (columns.start..).zip(pixels).zip(area.texels(page, row)) {
            let mut put = || match blend {
                Some(ink) => ink.put(pixel, texel),
                None if texel != 0 => {
                    *pixel = texel;
                    true
                }
                None => false,
            };
            match test.as_deref_mut() {
                Some(test) => test.pixel(x, row, put),
                None => {
                    put();
                }
            }
        }
    }
    Ok(())
}

/// The rows down and the columns right that a word of the heat haze's page stands for, on a
/// surface of any width.
fn haze_offset(word: i16) -> (i64, i64) {
    let width = i64::from(Surface::GAME_WIDTH);
    let word = i64::from(word);
    let rows = (word + width / 2).div_euclid(width);
    (rows, word - rows * width)
}

/// Moves what the surface holds under a picture, as the original does for the
/// heat haze. The rectangle `from` to `to` of `page` has its middle at `middle` and is cut
/// to `clip` and to the surface as any picture is.
///
/// Only the first half of each row's columns left after the cut, rounded down, changes. Each
/// such pixel takes the value c columns right and k rows down from itself, which its word W
/// of the page gives as W = k × [`Surface::GAME_WIDTH`] + c with k the nearest whole number:
/// the page counts in pixels of the original's surface, and a wider surface keeps the same
/// rows and columns. W is a signed 16-bit word, low byte first, read from the page at the
/// row's v and at a u that starts at the rectangle's first column, moved on by the columns
/// cut, and gains 2 a pixel. Every pixel is read before any is written.
///
/// Where the original reads past its buffer, the surface or the page, this differs: with one
/// column left nothing is drawn, a W that leads off the surface leaves the pixel as it is, and
/// the word at the page's last byte has a high byte of 0.
///
/// # Errors
///
/// [`Unsupported::Clipped`] when no rectangle is set and part of the picture is off the
/// surface.
pub(crate) fn displace(
    surface: &mut Surface,
    clip: Option<Clip>,
    page: &[u8; TexturePage::SIZE * TexturePage::SIZE],
    middle: Vertex,
    texels: [Texel; 2],
) -> Result<(), Error> {
    let Some(area) = Area::on(surface, clip, middle, texels)? else {
        return Ok(());
    };
    let moved = usize::try_from((area.columns.end - area.columns.start) / 2).unwrap_or(0);
    let (width, height) = (i64::from(surface.width()), i64::from(surface.height()));
    let first_of = |row: i32| (height - 1 - i64::from(row)) * width + i64::from(area.columns.start);
    let mut values = Vec::with_capacity(moved * area.rows.len());
    for row in area.rows.clone() {
        let words = area.words(page, row).take(moved);
        for (pixel, word) in (first_of(row)..).zip(words) {
            let (rows, columns) = haze_offset(word);
            let from = usize::try_from(pixel + rows * width + columns).ok();
            values.push(from.and_then(|from| surface.pixels().get(from)).copied());
        }
    }
    let mut values = values.into_iter();
    for row in area.rows.clone() {
        let first = usize::try_from(first_of(row)).unwrap_or(usize::MAX);
        let pixels = surface.pixels_mut().iter_mut().skip(first).take(moved);
        for (pixel, value) in pixels.zip(values.by_ref()) {
            *pixel = value.unwrap_or(*pixel);
        }
    }
    Ok(())
}
