//! Drawing a polygon: the original picks a fill and two tables from the polygon's flags.

#[cfg(test)]
mod tests;

use tt_formats::model::FaceFlags;
use tt_formats::shade::{LIGHT_TABLES, LightTable};
use tt_formats::texture::TexturePage;

use crate::clip::Clip;
use crate::depth::{Depth, Depths, Plane, Test};
use crate::error::{Error, Unsupported};
use crate::fill::{self, Bounds, Outline, Source};
use crate::flat;
use crate::ink::{Blend, Ink, Tables};
use crate::list::PolygonList;
use crate::polygon::{Paint, Polygon, Vertex};
use crate::shade::ShadeArray;
use crate::surface::Surface;

/// What a fill reads from the polygon for each pixel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Reads {
    /// The polygon's colour, over the rows of the plain fill.
    Colour,
    /// A texel of the polygon's page, over the rows and texels of the textured fill.
    Texture,
}

/// One of the original's fills.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Routine {
    reads: Reads,
    blend: Blend,
}

impl Routine {
    /// The plain fill.
    const PLAIN: Self = Self::colour(Blend::Shaded);

    const fn colour(blend: Blend) -> Self {
        Self {
            reads: Reads::Colour,
            blend,
        }
    }

    const fn texture(blend: Blend) -> Self {
        Self {
            reads: Reads::Texture,
            blend,
        }
    }

    /// How many routine numbers the low four bits of the flags can hold.
    const NUMBERS: usize = 16;

    /// The fill of each routine number, which is the same in each of the original's four sets:
    /// 2 is the textured fill, 6, 8, 9, 10, 11 and 14 are the see-through fills and every other
    /// number is the plain fill.
    const NUMBERED: [Self; Self::NUMBERS] = [
        Self::PLAIN,
        Self::PLAIN,
        Self::texture(Blend::Shaded),
        Self::PLAIN,
        Self::PLAIN,
        Self::PLAIN,
        Self::texture(Blend::ShadedKeyed),
        Self::PLAIN,
        Self::colour(Blend::Mixed),
        Self::colour(Blend::ShadedMixed),
        Self::texture(Blend::Mixed),
        Self::texture(Blend::ShadedMixed),
        Self::PLAIN,
        Self::PLAIN,
        Self::texture(Blend::MixedKeyed),
        Self::PLAIN,
    ];

    /// The flags that turn on [`FaceFlags::TEXTURED`] in the routine number.
    const TEXTURED: FaceFlags = FaceFlags::TEXTURED
        .union(FaceFlags::COLOURED)
        .union(FaceFlags::FORCES_TEXTURED);

    /// The fill the flags pick: [`FaceFlags::ROUTINE`] numbers it, and
    /// [`FaceFlags::COLOURED`] or [`FaceFlags::FORCES_TEXTURED`] turns on
    /// [`FaceFlags::TEXTURED`] in the number.
    fn of(flags: FaceFlags) -> Self {
        let mut number = flags & FaceFlags::ROUTINE;
        if flags.intersects(Self::TEXTURED) {
            number |= FaceFlags::TEXTURED;
        }
        Self::NUMBERED[usize::from(number.bits())]
    }
}

/// Whether a polygon with `flags` that is no picture has a solid fill: one that does not read
/// what is under its pixels.
pub(crate) fn is_solid(flags: FaceFlags) -> bool {
    !flags.contains(FaceFlags::PICTURE)
        && matches!(Routine::of(flags).blend, Blend::Shaded | Blend::ShadedKeyed)
}

/// The table number in `field` of the flags, one of [`FaceFlags::TABLE_A`] and
/// [`FaceFlags::TABLE_B`].
fn table_number(flags: FaceFlags, field: FaceFlags) -> u16 {
    (flags & field).bits() >> field.bits().trailing_zeros()
}

/// How a polygon lies against the surface when no clipping rectangle is set.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Fit {
    /// The polygon is at or beyond one edge of the surface.
    Outside,
    /// Every vertex is on the surface.
    Inside,
    /// Some vertices are on the surface and some are off it.
    Clipped,
}

impl Fit {
    fn of(vertices: &[Vertex], surface: &Surface) -> Self {
        let (right, top) = (i32::from(surface.width()) - 1, i32::from(surface.height()) - 1);
        let columns = || vertices.iter().map(|vertex| i32::from(vertex.x));
        let rows = || vertices.iter().map(|vertex| i32::from(vertex.y));
        let outside = columns().all(|x| x <= 0)
            || columns().all(|x| x >= right)
            || rows().all(|y| y <= 0)
            || rows().all(|y| y >= top);
        if outside {
            Self::Outside
        } else if vertices.iter().all(|vertex| surface.holds(*vertex)) {
            Self::Inside
        } else {
            Self::Clipped
        }
    }
}

/// What polygons are drawn with: the shade array, the light tables, the texture pages and a
/// clipping rectangle.
///
/// A polygon's flags name two tables, A in [`FaceFlags::TABLE_A`] and B in
/// [`FaceFlags::TABLE_B`]. Table 0 is the shade array and tables 1 to 4 are the light tables.
/// With s a pixel's source, which is the polygon's colour or a texel, d the index already on
/// the surface, A(i) the entry of table A at the polygon's shade row and column i, and B(i, d)
/// the entry of table B at row i and column d, [`FaceFlags::ROUTINE`] picks what is written:
///
/// | Number | Source | Index written |
/// |---|---|---|
/// | 2 | texel | A(s) |
/// | 6 | texel | A(s), and nothing where s is 0 |
/// | 8 | colour | B(s, d) |
/// | 9 | colour | B(A(s), d) |
/// | 10 | texel | B(s, d) |
/// | 11 | texel | B(A(s), d) |
/// | 14 | texel | B(s, d), and nothing where s is 0 |
/// | any other | colour | A(s) |
///
/// [`FaceFlags::COLOURED`] and [`FaceFlags::FORCES_TEXTURED`] each turn on
/// [`FaceFlags::TEXTURED`] in the number. A fill that reads the colour covers the pixels of the
/// plain fill. One that reads texels covers the pixels of the textured fill and steps through
/// the page as it does, over the pixels it leaves alone too.
#[derive(Debug, Clone, Copy)]
pub struct Painter<'a> {
    tables: Tables<'a>,
    pages: &'a [TexturePage<'a>],
    clip: Option<Clip>,
}

impl<'a> Painter<'a> {
    /// A painter with no clipping rectangle that takes table 0 from `shades`, table `n + 1`
    /// from `lights[n]` and page `n` of a polygon from `pages[n]`.
    #[must_use]
    pub fn new(
        shades: ShadeArray<'a>,
        lights: [LightTable<'a>; LIGHT_TABLES],
        pages: &'a [TexturePage<'a>],
    ) -> Self {
        Self {
            tables: Tables { shades, lights },
            pages,
            clip: None,
        }
    }

    /// The same painter with the clipping rectangle `clip`.
    #[must_use]
    pub fn within(self, clip: Clip) -> Self {
        Self {
            clip: Some(clip),
            ..self
        }
    }

    /// The same painter with its texture pages taken from `pages`, page `n` from
    /// `pages[n]`.
    #[must_use]
    pub fn with_pages<'b>(self, pages: &'b [TexturePage<'b>]) -> Painter<'b>
    where
        'a: 'b,
    {
        Painter {
            tables: self.tables,
            pages,
            clip: self.clip,
        }
    }

    /// Draws one polygon as the original does with its fills that do not clip.
    ///
    /// With no clipping rectangle, a polygon at or beyond an edge of the surface draws nothing
    /// and one that is partly off it is refused. A row's columns are unsigned numbers.
    ///
    /// With a rectangle, the pixels written are those of the same fill that lie inside the
    /// rectangle and on the surface, whichever fill it is and wherever the polygon lies. A
    /// row's columns are signed numbers, so a row that starts left of column 0 is cut there.
    /// The original draws a polygon that reaches outside the rectangle with a second set of
    /// fills, which differ from this by a row or a texel here and there.
    ///
    /// The original's triangle fill for number 11 that does not clip reads row 0 of table A
    /// whatever the polygon's shade row. Here every fill reads the polygon's row.
    ///
    /// A polygon with [`FaceFlags::PICTURE`] is drawn as a flat picture. With no rectangle a
    /// picture partly off the surface is refused, as a polygon is.
    ///
    /// # Errors
    ///
    /// [`Error::Unsupported`] when the fill reads what the polygon does not hold, or the
    /// polygon is partly off the surface and no rectangle is set. The other values of
    /// [`Error`] where the original would read or write stray memory or never return. The
    /// surface is left as it was.
    pub fn draw(&self, surface: &mut Surface, polygon: &Polygon) -> Result<(), Error> {
        self.draw_with(surface, polygon, None)
    }

    /// Draws one polygon as [`Painter::draw`] does, each pixel only where `depths` holds
    /// nothing nearer than the polygon's depth there ([`Polygon::depth`]): its plane, or its
    /// key at every pixel. A polygon that writes depth ([`Polygon::writes_depth`]) leaves its
    /// depth at each pixel it writes. The original has no depth test.
    ///
    /// A heat haze picture moves what the surface holds with no test.
    ///
    /// # Errors
    ///
    /// Those of [`Painter::draw`], with the depths left as they were too.
    pub fn draw_tested(
        &self,
        surface: &mut Surface,
        depths: &mut Depths,
        polygon: &Polygon,
    ) -> Result<(), Error> {
        let plane = match polygon.depth() {
            Depth::Key => Plane::of_key(polygon.key()),
            Depth::Plane(plane) | Depth::Face(plane) => plane,
        };
        let mut test = Test {
            depths,
            plane,
            writes: polygon.writes_depth(),
        };
        self.draw_with(surface, polygon, Some(&mut test))
    }

    fn draw_with(
        &self,
        surface: &mut Surface,
        polygon: &Polygon,
        mut test: Option<&mut Test<'_>>,
    ) -> Result<(), Error> {
        let flags = polygon.flags();
        if flags.contains(FaceFlags::PICTURE) {
            return self.draw_picture(surface, polygon, test);
        }
        let a = self.tables.get(table_number(flags, FaceFlags::TABLE_A))?;
        let b = self.tables.get(table_number(flags, FaceFlags::TABLE_B))?;
        let routine = Routine::of(flags);
        let outline = Outline::new(polygon.vertices())?;
        let bounds = match self.clip {
            Some(clip) => Bounds::Cut(clip),
            None => match Fit::of(polygon.vertices(), surface) {
                Fit::Outside => return Ok(()),
                Fit::Clipped => return Err(Unsupported::Clipped.into()),
                Fit::Inside => Bounds::Whole,
            },
        };
        let ink = Ink::new(routine.blend, a, b, polygon.shade_row())?;
        match (routine.reads, polygon.paint()) {
            (Reads::Colour, Paint::Colour(colour)) => {
                ink.index(colour, 0)?;
                fill::plain(
                    surface,
                    &outline,
                    polygon.sides,
                    bounds,
                    |y, first, pixels| match test.as_deref_mut() {
                        None => ink.fill(pixels, colour),
                        Some(test) => {
                            for (x, pixel) in (first..).zip(pixels) {
                                test.pixel(x, y, || ink.put(pixel, colour));
                            }
                        }
                    },
                )
            }
            (Reads::Texture, Paint::Texture { page, texels }) => {
                let page = self.page(page)?;
                let source = Source {
                    page,
                    texels: &texels[..polygon.sides.count()],
                };
                if ink.refuses_sources() {
                    let mut refused = Ok(());
                    fill::textured(
                        surface,
                        &outline,
                        polygon.sides,
                        bounds,
                        &source,
                        |_, _, _, texel| {
                            refused = refused.and_then(|()| ink.index(texel, 0).map(drop));
                        },
                    )?;
                    refused?;
                }
                fill::textured(
                    surface,
                    &outline,
                    polygon.sides,
                    bounds,
                    &source,
                    |x, y, pixel, texel| match test.as_deref_mut() {
                        None => {
                            ink.put(pixel, texel);
                        }
                        Some(test) => test.pixel(x, y, || ink.put(pixel, texel)),
                    },
                )
            }
            (Reads::Colour, Paint::Texture { .. }) | (Reads::Texture, Paint::Colour(_)) => {
                Err(Unsupported::Fill(flags).into())
            }
        }
    }

    /// The pixels of page `page`.
    fn page(&self, page: u16) -> Result<&'a [u8; TexturePage::SIZE * TexturePage::SIZE], Error> {
        self.pages
            .get(usize::from(page))
            .and_then(|page| page.0.pixels().try_into().ok())
            .ok_or(Error::Page {
                page,
                count: self.pages.len(),
            })
    }

    /// Draws a flat picture as the original does. The record's first vertex is the middle of
    /// the picture, and its first two texture coordinates are the opposite corners of a
    /// rectangle of its page, which is copied pixel for pixel. A texel of 0 leaves its pixel
    /// alone. Any other texel t is stored, or with [`FaceFlags::BLENDED`] the pixel becomes
    /// B(t, d) over the index d under it, or B(A(t), d) with [`FaceFlags::SHADED`] too, A read
    /// at the record's shade row. [`FaceFlags::DISPLACES`] without `BLENDED` makes the page move
    /// what the surface holds instead.
    ///
    /// The original cuts a picture to columns x0 to x1 − 1 and rows y0 − 1 to y1 − 1 of the
    /// rectangle. Here it is cut to the pixels a polygon is cut to: columns x0 to x1 and rows
    /// y0 to y1.
    fn draw_picture(
        &self,
        surface: &mut Surface,
        polygon: &Polygon,
        test: Option<&mut Test<'_>>,
    ) -> Result<(), Error> {
        let flags = polygon.flags();
        let Paint::Texture {
            page,
            texels: [from, to, ..],
        } = polygon.paint()
        else {
            return Err(Unsupported::Fill(flags).into());
        };
        let [middle, ..] = polygon.vertices;
        let page = self.page(page)?;
        let b = || self.tables.get(table_number(flags, FaceFlags::TABLE_B));
        let blend = match flat::Routine::of(flags) {
            flat::Routine::Copy => None,
            flat::Routine::Displace => return flat::displace(surface, self.clip, page, middle, [from, to]),
            flat::Routine::Blend => Some(Ink::new(Blend::MixedKeyed, b()?, b()?, 0)?),
            flat::Routine::ShadedBlend => {
                let a = self.tables.get(table_number(flags, FaceFlags::TABLE_A))?;
                Some(Ink::new(Blend::ShadedMixedKeyed, a, b()?, polygon.shade_row())?)
            }
        };
        flat::draw(surface, self.clip, (blend, test), page, middle, [from, to])
    }

    /// Draws every polygon of `list` in order, as the original's list routine does once
    /// the list is sorted.
    ///
    /// # Errors
    ///
    /// The first polygon's [`Error`] that [`Painter::draw`] gives. The polygons before it have
    /// been drawn.
    pub fn draw_list(&self, surface: &mut Surface, list: &PolygonList) -> Result<(), Error> {
        list.polygons()
            .iter()
            .try_for_each(|polygon| self.draw(surface, polygon))
    }
}
