//! The liquids of a frame: the texture page made of a level's liquid textures, and the
//! polygons of the liquids on [`ListNumber::Under`](tt_models::ListNumber::Under).

#[cfg(test)]
mod tests;

use tt_formats::era::{Era, EraSet};
use tt_formats::image::WrongSize;
use tt_formats::kali::{Chunk, ItemError, ItemFailure, Pack};
use tt_formats::liquid::Liquid;
use tt_formats::model::FaceFlags;
use tt_formats::texture::{LiquidTexture, TexturePage};
use tt_formats::{Fixed, Parse as _};
use tt_map::{HEIGHT_UNIT, ScreenPoint};
use tt_models::{Corners, Polygon, PolygonList, Scene, Surface, Texel, Vertex};
use tt_world::{Corner, Liquids, Piece, Pool, Shape, WaveTable};

use crate::pages::LIQUID_PAGE;
use crate::picture;

/// Pixels across for each map point along x: half the width of a square.
const ACROSS_STEP: i32 = 24;

/// Rows down for each map point along x or z: half the rows of a level square.
const DOWN_STEP: i32 = ACROSS_STEP / 2;

/// Rows up for each level of height.
const LEVEL_STEP: i32 = 6;

/// Rows between a point at height 0 and the top of the map's plane.
const HEIGHT_ROWS: i32 = 186;

/// The pixels of the map's plane a piece may lie outside the picture and still be drawn:
/// half a square to the left, 16 pixels to the right, and 10 rows above and below. With the
/// panel shown the columns start at 136.
const PIECE_LEFT: i32 = -ACROSS_STEP;
const PIECE_LEFT_OF_PANEL: i32 = PIECE_LEFT + tt_world::local::view::MapView::PANEL as i32;
const PIECE_RIGHT: i32 = picture::WIDTH as i32 + 16;
const PIECE_TOP: i32 = -10;
const PIECE_BOTTOM: i32 = picture::HEIGHT as i32 + 10;

/// What a piece's key is above the key of the piece before it in a run, the step the
/// liquids' set-up gives at the game's high resolution.
const KEY_STEP: i32 = 37;

/// Texels a square takes of its frame, along u and along v.
const SQUARE_TEXELS: u8 = 16;

/// How far the last texel of a square is from its first.
const SQUARE_SPAN: u8 = SQUARE_TEXELS - 1;

/// Texels in a frame of a liquid's strip, along u and along v: two squares.
const FRAME_TEXELS: u8 = 2 * SQUARE_TEXELS;

/// The first frame of the second row of a strip.
const SECOND_ROW_FRAME: u8 = 8;

/// The flags of a piece of every liquid but acid (66): the textured fill, with no light.
const FLAGS: FaceFlags = FaceFlags::TEXTURED.union(FaceFlags::NO_LIGHT);

/// The flags of a piece of acid: 8,202, the see-through textured fill through light table 1.
const ACID_FLAGS: FaceFlags = FaceFlags::TEXTURED.union(FaceFlags::BLENDED).with_table_b(1);

/// Why a level's liquid page could not be made.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Error {
    /// A texture is missing from the pack or is the wrong size.
    #[error(transparent)]
    Item(#[from] ItemError<WrongSize>),
    /// The level uses more liquids than a page has room for.
    #[error("the level uses {0} liquids; a texture page holds the strips of 4")]
    Liquids(usize),
}

/// The texture page a level's liquids are drawn from: the strip of each liquid the level
/// uses, in order of the liquids' numbers, the first at row 0 and each of the others 64 rows
/// below the one before, over page 15 of the shared set.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LiquidPage {
    pixels: Vec<u8>,
    rows: [Option<u8>; Liquid::COUNT],
}

impl LiquidPage {
    /// The strips a page has room for.
    pub const STRIPS: usize = TexturePage::SIZE / LiquidTexture::HEIGHT;

    /// The page of `strips`, each with the liquid it shows, over `base`.
    ///
    /// # Errors
    ///
    /// [`Error::Liquids`] for more than four strips.
    pub fn new(base: &TexturePage<'_>, strips: &[(Liquid, LiquidTexture<'_>)]) -> Result<Self, Error> {
        if strips.len() > Self::STRIPS {
            return Err(Error::Liquids(strips.len()));
        }
        let mut pixels = base.0.pixels().to_vec();
        let mut rows = [None; Liquid::COUNT];
        let (places, _) = pixels.as_chunks_mut::<{ LiquidTexture::WIDTH * LiquidTexture::HEIGHT }>();
        for (((liquid, strip), place), row) in strips
            .iter()
            .zip(places)
            .zip((0..).step_by(LiquidTexture::HEIGHT))
        {
            place.copy_from_slice(strip.0.pixels());
            rows[liquid.index()] = Some(row);
        }
        Ok(Self { pixels, rows })
    }

    /// The page of the liquids `in_use`, with the textures of `era`, read from `pack` as
    /// the original reads them: a strip for each liquid the level header flags
    /// ([`tt_formats::level::Header::liquids_in_use`]), whether or not a pool holds it.
    ///
    /// # Errors
    ///
    /// [`Error`] when a texture is missing or the wrong size, or there are more than four
    /// liquids.
    pub fn read(pack: &Pack<'_>, era: Era, in_use: &[Liquid]) -> Result<Self, Error> {
        let missing = |item| ItemError {
            chunk: Chunk::Textures,
            item,
            source: ItemFailure::Missing,
        };
        let page = usize::from(LIQUID_PAGE);
        let item = TexturePage::item(EraSet::Shared, page).ok_or(missing(page))?;
        let base: TexturePage<'_> = pack.parse_item(Chunk::Textures, item)?;
        let strips = in_use
            .iter()
            .map(|&liquid| {
                let item = LiquidTexture::item(era, liquid);
                Ok((liquid, pack.parse_item(Chunk::LiquidTextures, item)?))
            })
            .collect::<Result<Vec<_>, ItemError<WrongSize>>>()?;
        Self::new(&base, &strips)
    }

    /// The page.
    ///
    /// # Panics
    ///
    /// Never: the pixels are those of a whole page.
    #[must_use]
    pub fn page(&self) -> TexturePage<'_> {
        TexturePage::parse(&self.pixels).expect("a liquid page is made from a whole page")
    }

    /// The first row of the strip of `liquid`, or `None` when the level does not use it.
    #[must_use]
    pub fn strip_row(&self, liquid: Liquid) -> Option<u8> {
        self.rows[liquid.index()]
    }
}

/// What the liquids of one frame are placed by.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Placing<'a> {
    pub(crate) scene: &'a Scene,
    pub(crate) page: &'a LiquidPage,
    pub(crate) page_number: u16,
    pub(crate) side: u8,
    pub(crate) view: ScreenPoint,
    pub(crate) panel: bool,
    /// How far a larger picture reaches past the original's on each side, across and down
    /// ([`crate::picture::Layout::shift`]): the tests reach that much further for drawing.
    pub(crate) grown: (i16, i16),
}

impl Placing<'_> {
    /// Whether `pool` is in view by the original's test for an instance. It is when its pixel
    /// less the view lies 8 or more inside the picture's 640 columns and 480 rows (160 from the
    /// left with the panel shown), or else when its reach either way meets the 624 columns and
    /// 464 rows from 8 in (the 464 columns from 168 with the panel). A grown picture grows all
    /// of these by as much round the same middle. Only a pool in view can shut the keyboard
    /// player out of its quicksand.
    fn shows(&self, pool: &Pool) -> bool {
        const MARGIN: i32 = 8;
        const PANEL_LEFT: i32 = 160;
        let (gx, gy) = (i32::from(self.grown.0), i32::from(self.grown.1));
        let (width, height) = (
            i32::from(picture::WIDTH) + 2 * gx,
            i32::from(picture::HEIGHT) + 2 * gy,
        );
        let (px, py) = pool.pixel();
        let (rx, ry) = pool.reach();
        let (dx, dy) = (px - i32::from(self.view.x) + gx, py - i32::from(self.view.y) + gy);
        let (left, from) = if self.panel {
            (PANEL_LEFT, PANEL_LEFT + MARGIN)
        } else {
            (MARGIN, MARGIN)
        };
        let (columns, rows) = (width - MARGIN - from, height - 2 * MARGIN);
        let inside = (left..width - MARGIN).contains(&dx) && (MARGIN..height - MARGIN).contains(&dy);
        let (sx, sy) = (dx - from, dy - MARGIN);
        inside || (sx + rx >= 0 && sy + ry >= 0 && sx - rx <= columns && sy - ry <= rows)
    }

    /// The pixel of the picture that shows the middle of the square of `piece` at `level`,
    /// or `None` when the piece is out of view: with the picture grown, its bounds reach as
    /// much further out.
    fn middle(&self, piece: Piece, level: u8) -> Option<(i32, i32)> {
        let (x, z) = (i32::from(piece.x()), i32::from(piece.z()));
        let cx = ACROSS_STEP * (x - z) + ACROSS_STEP * (i32::from(self.side) - 1) - i32::from(self.view.x);
        let cy = DOWN_STEP * (x + z) + HEIGHT_ROWS - i32::from(self.view.y) - LEVEL_STEP * i32::from(level)
            + DOWN_STEP;
        let left = if self.panel {
            PIECE_LEFT_OF_PANEL
        } else {
            PIECE_LEFT
        };
        let (gx, gy) = (i32::from(self.grown.0), i32::from(self.grown.1));
        let seen =
            (left - gx..PIECE_RIGHT + gx).contains(&cx) && (PIECE_TOP - gy..PIECE_BOTTOM + gy).contains(&cy);
        seen.then_some((cx, cy))
    }

    /// The polygon of `piece` about the pixel (`cx`, `cy`) of the picture.
    fn polygon(
        &self,
        pool: &Pool,
        heights: &WaveTable,
        piece: Piece,
        (cx, cy): (i32, i32),
        key: i32,
    ) -> Polygon {
        let column = cx + i32::from(picture::LEFT);
        let row = i32::from(Surface::GAME_HEIGHT) - (cy + i32::from(picture::TOP));
        let strip = self.page.strip_row(pool.liquid()).unwrap_or(0);
        let frame = pool.frame();
        let across_page = (SQUARE_TEXELS * (piece.x() % 2)).wrapping_add(FRAME_TEXELS.wrapping_mul(frame));
        let second_row = if frame >= SECOND_ROW_FRAME {
            FRAME_TEXELS
        } else {
            0
        };
        let down_page = (SQUARE_TEXELS * (piece.z() % 2))
            .wrapping_add(strip)
            .wrapping_add(second_row);
        let corner = |corner: Corner| {
            let (across, along) = corner.offset();
            let wave = if piece.is_on_edge(corner) {
                0
            } else {
                heights.at(
                    u16::from(piece.x()) + u16::from(across),
                    u16::from(piece.z()) + u16::from(along),
                )
            };
            let (right, up) = match corner {
                Corner::C0 => (0, DOWN_STEP),
                Corner::C1 => (ACROSS_STEP, 0),
                Corner::C2 => (0, -DOWN_STEP),
                Corner::C3 => (-ACROSS_STEP, 0),
            };
            let vertex = Vertex {
                x: wrapped(column + right),
                y: wrapped(row + up + wave),
            };
            let texel = Texel {
                u: across_page.wrapping_add(SQUARE_SPAN * across),
                v: down_page.wrapping_add(SQUARE_SPAN * along),
            };
            (vertex, texel)
        };
        let corners = match *piece.shape().corners() {
            [first, second, third] => Corners::Three([first, second, third].map(corner)),
            _ => Corners::Four(Corner::ALL.map(corner)),
        };
        let flags = if pool.liquid() == Liquid::Acid {
            ACID_FLAGS
        } else {
            FLAGS
        };
        Polygon::textured(key, pool.shade_row(), flags, self.page_number, &corners)
    }

    /// The key of a piece that starts a run: the key of the middle of its square at the
    /// pool's level.
    fn key(&self, pool: &Pool, piece: Piece) -> i32 {
        let middle = |point: u8| i32::from(point) * Fixed::ONE.0 + Fixed::ONE.0 / 2;
        self.scene.point_key([
            middle(piece.x()),
            i32::from(pool.level()) * HEIGHT_UNIT.0,
            middle(piece.z()),
        ])
    }
}

/// The box an acid piece at the pixel (`cx`, `cy`) of the picture puts on acid's list,
/// in surface pixels with rows counted from the top: right, bottom, left and
/// top, the wave heights left out. Shapes 1, 2 and 5 give the box of the flat polygon.
/// Shape 3's triangle covers the top half and shape 4's the bottom, and the list holds the
/// other half for each, as the original's does.
#[must_use]
pub(crate) fn acid_box(shape: Shape, (cx, cy): (i32, i32)) -> [i32; 4] {
    let column = cx + i32::from(picture::LEFT);
    let row = cy + i32::from(picture::TOP);
    let (left, right) = match shape {
        Shape::WithoutC1 => (column - ACROSS_STEP, column),
        Shape::WithoutC3 => (column, column + ACROSS_STEP),
        Shape::WithoutC2 | Shape::WithoutC0 | Shape::Whole => (column - ACROSS_STEP, column + ACROSS_STEP),
    };
    let (top, bottom) = match shape {
        Shape::WithoutC2 => (row, row + DOWN_STEP),
        Shape::WithoutC0 => (row - DOWN_STEP, row),
        Shape::WithoutC1 | Shape::WithoutC3 | Shape::Whole => (row - DOWN_STEP, row + DOWN_STEP),
    };
    [right, bottom, left, top]
}

/// What the liquids of a frame leave besides their polygons.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Noted {
    /// The systems of the pools of quicksand in view with their stage above 0, the last
    /// system first.
    pub(crate) stirred: Vec<u8>,
    /// Acid's list of boxes, one for each acid piece in view.
    pub(crate) acid: Vec<[i32; 4]>,
}

/// A value kept to 16 bits, as the polygon record keeps a position.
fn wrapped(value: i32) -> i16 {
    let [low, high, ..] = value.to_le_bytes();
    i16::from_le_bytes([low, high])
}

/// Puts the pieces of `liquids` that are in view onto `list`, as the original does, and
/// gives how many went on.
///
/// Systems go on from the last to the first, and a pool's pieces in their stored order. A
/// piece is a polygon of its square's corners at the pool's level, each lifted by the pool's
/// wave preset there unless it lies on the pool's edge, textured from the pool's frame of its
/// liquid's strip. A piece that starts a run, or follows one out of view, takes the key of
/// its square's middle; any other takes the key of the piece before it plus [`KEY_STEP`].
///
/// Each pool of quicksand in view with a stage above 0 puts its system's number on
/// `noted.stirred`, so the world can shut the keyboard player out of it. Each acid piece in
/// view puts its box on `noted.acid` ([`acid_box`]).
pub(crate) fn add(
    list: &mut PolygonList,
    placing: &Placing<'_>,
    liquids: &Liquids,
    noted: &mut Noted,
) -> usize {
    let mut added = 0;
    for (system, pool) in (0..=u8::MAX).zip(liquids.pools()).rev() {
        let Some(heights) = liquids.heights(pool.preset()) else {
            continue;
        };
        if !placing.shows(pool) {
            continue;
        }
        if pool.liquid() == Liquid::Quicksand && pool.stage() != 0 {
            noted.stirred.push(system);
        }
        let mut before: Option<i32> = None;
        for piece in pool.pieces() {
            let Some(middle) = placing.middle(*piece, pool.level()) else {
                before = None;
                continue;
            };
            let key = match before {
                Some(before) if !piece.starts_run() => before.wrapping_add(KEY_STEP),
                _ => placing.key(pool, *piece),
            };
            before = Some(key);
            if pool.liquid() == Liquid::Acid {
                noted.acid.push(acid_box(piece.shape(), middle));
            }
            if list.push(placing.polygon(pool, heights, *piece, middle, key)) {
                added += 1;
            }
        }
    }
    added
}
