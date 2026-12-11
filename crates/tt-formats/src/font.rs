//! Fonts: a table of glyph sizes and offsets, and the glyphs' pixels in a second pack item.
//!
//! Font *n* is item *n* of the font table chunk and item *n* of the glyph chunk.

use std::convert::Infallible;

use crate::bytes::slice;
use crate::record::{self, Fields, Record};

/// Why a font could not be read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum Error {
    /// The table is not a whole number of 8-byte records.
    #[error("the font table is {0} bytes long, which is not a whole number of 8-byte records")]
    TableSize(usize),
    /// A glyph's pixels run past the end of the glyph data.
    #[error("glyph {glyph} is {width} × {height} at offset {offset}, past the end of the glyph data")]
    Glyph {
        /// The glyph's position in the table.
        glyph: usize,
        /// Its width in pixels.
        width: u16,
        /// Its height in pixels.
        height: u16,
        /// Where its pixels start.
        offset: u32,
    },
}

/// One record of a font table: a glyph's size and where its pixels start.
struct GlyphRecord {
    width: u16,
    height: u16,
    offset: u32,
}

impl GlyphRecord {
    const WIDTH_AT: usize = 0;
    const HEIGHT_AT: usize = 2;
    const OFFSET_AT: usize = 4;
}

impl Record for GlyphRecord {
    const NAME: &'static str = "font table";
    type Bytes = [u8; 8];
    type Error = Infallible;

    fn read(bytes: &Self::Bytes) -> Result<Self, Infallible> {
        Ok(Self {
            width: bytes.u16_at::<{ Self::WIDTH_AT }>(),
            height: bytes.u16_at::<{ Self::HEIGHT_AT }>(),
            offset: bytes.u32_at::<{ Self::OFFSET_AT }>(),
        })
    }
}

/// One character's bitmap.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Glyph<'a> {
    /// The width in pixels.
    pub width: u16,
    /// The height in pixels.
    pub height: u16,
    /// One byte per pixel, in rows from the top.
    pub pixels: &'a [u8],
}

/// A font, borrowing its glyph data.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Font<'a> {
    glyphs: Vec<Glyph<'a>>,
}

impl<'a> Font<'a> {
    /// Reads a font from its table and its glyph data.
    ///
    /// # Errors
    ///
    /// [`Error::TableSize`] when the table has a part record, and [`Error::Glyph`] when a record
    /// points outside `glyph_data`.
    pub fn parse(table: &[u8], glyph_data: &'a [u8]) -> Result<Self, Error> {
        let records = record::split_whole::<GlyphRecord>(table).ok_or(Error::TableSize(table.len()))?;
        let glyphs = record::read_all::<GlyphRecord>(records)
            .into_iter()
            .enumerate()
            .map(
                |(
                    glyph,
                    GlyphRecord {
                        width,
                        height,
                        offset,
                    },
                )| {
                    let size = usize::from(width) * usize::from(height);
                    let pixels = slice(glyph_data, crate::bytes::to_usize(offset), size).map_err(|_| {
                        Error::Glyph {
                            glyph,
                            width,
                            height,
                            offset,
                        }
                    })?;
                    Ok(Glyph {
                        width,
                        height,
                        pixels,
                    })
                },
            )
            .collect::<Result<_, Error>>()?;
        Ok(Self { glyphs })
    }

    /// Every glyph, in table order.
    #[must_use]
    pub fn glyphs(&self) -> &[Glyph<'a>] {
        &self.glyphs
    }

    /// The glyph at position `index` of the table.
    #[must_use]
    pub fn glyph(&self, index: usize) -> Option<Glyph<'a>> {
        self.glyphs.get(index).copied()
    }

    /// The glyph of `character`, when it has one, as [`record()`] maps it.
    #[must_use]
    pub fn character(&self, character: u16) -> Option<Glyph<'a>> {
        record(character).and_then(|at| self.glyph(usize::from(at)))
    }

    /// The line height: the greatest height of the font's glyphs, kept to a byte.
    #[must_use]
    pub fn line_height(&self) -> i32 {
        let greatest = self.glyphs.iter().map(|glyph| glyph.height).max();
        i32::from(greatest.unwrap_or(0).to_le_bytes()[0])
    }

    /// The width of `text`: the sum of the widths of its characters that have
    /// a glyph, kept to 16 bits.
    #[must_use]
    pub fn width(&self, text: &[u16]) -> u16 {
        text.iter()
            .filter_map(|character| self.character(*character))
            .fold(0_u16, |width, glyph| width.wrapping_add(glyph.width))
    }
}

/// The font record of `character` in the character map of
/// [`Language::UsEnglish`](crate::kali::Language::UsEnglish), or `None` when it has none. A
/// character below 128 is its own record, as are some of the Latin-1 ones, and é and some
/// punctuation map to records of their own.
#[must_use]
pub fn record(character: u16) -> Option<u16> {
    const OWN: [u16; 26] = [
        128, 129, 141, 142, 144, 154, 160, 161, 162, 163, 181, 182, 183, 210, 211, 212, 214, 215, 216, 224,
        225, 226, 227, 234, 235, 245,
    ];
    const MAPPED: [(u16, u16); 21] = [
        (233, 130),
        (338, 140),
        (352, 138),
        (353, 154),
        (381, 142),
        (402, 131),
        (710, 136),
        (8_211, 150),
        (8_212, 151),
        (8_216, 145),
        (8_217, 146),
        (8_218, 130),
        (8_220, 147),
        (8_221, 148),
        (8_222, 132),
        (8_225, 135),
        (8_226, 149),
        (8_230, 133),
        (8_240, 137),
        (8_249, 139),
        (8_482, 153),
    ];
    if character < 128 || OWN.contains(&character) {
        return Some(character);
    }
    MAPPED
        .iter()
        .find(|(from, _)| *from == character)
        .map(|(_, to)| *to)
}

#[cfg(test)]
mod tests {
    #[test]
    fn characters_below_128_and_some_others_have_records() {
        assert_eq!(super::record(65), Some(65));
        assert_eq!(super::record(160), Some(160));
        assert_eq!(super::record(233), Some(130));
        assert_eq!(super::record(8_482), Some(153));
        assert_eq!(super::record(232), None);
        assert_eq!(super::record(65_408), None);
    }

    use super::*;

    fn record(width: u16, height: u16, offset: u32) -> Vec<u8> {
        [
            &width.to_le_bytes()[..],
            &height.to_le_bytes(),
            &offset.to_le_bytes(),
        ]
        .concat()
    }

    #[test]
    fn glyphs_are_cut_from_the_glyph_data() {
        let table = [record(2, 2, 0), record(0, 0, 4), record(3, 1, 4)].concat();
        let pixels = [1, 2, 3, 4, 5, 6, 7];
        let font = Font::parse(&table, &pixels).unwrap();
        assert_eq!(font.glyphs().len(), 3);
        assert_eq!(font.glyph(0).unwrap().pixels, [1, 2, 3, 4]);
        assert_eq!(font.glyph(1).unwrap().pixels, [] as [u8; 0]);
        assert_eq!(
            font.glyph(2),
            Some(Glyph {
                width: 3,
                height: 1,
                pixels: &[5, 6, 7]
            })
        );
        assert_eq!(font.glyph(3), None);
        assert_eq!(Font::parse(&[], &[]).unwrap().glyphs().len(), 0);
    }

    #[test]
    fn part_records_and_glyphs_outside_the_data_are_errors() {
        let table = record(2, 2, 0);
        assert_eq!(Font::parse(&table[..7], &[0; 4]), Err(Error::TableSize(7)));
        assert!(matches!(
            Font::parse(&table, &[0; 3]),
            Err(Error::Glyph { glyph: 0, .. })
        ));
        let far = [record(1, 1, 0), record(1, 1, u32::MAX)].concat();
        assert!(matches!(
            Font::parse(&far, &[0; 4]),
            Err(Error::Glyph { glyph: 1, .. })
        ));
        let huge = record(u16::MAX, u16::MAX, 0);
        assert!(matches!(Font::parse(&huge, &[0; 4]), Err(Error::Glyph { .. })));
    }
}
