//! What the front end is drawn from: its screens, its text, three fonts and the cursor.

use tt_formats::Parse;
use tt_formats::font::Font;
use tt_formats::frontend::Screen;
use tt_formats::image::IndexedImage;
use tt_formats::kali::{Chunk, FrontEndBitmap, Pack};
use tt_formats::text::{StringTable, TextItem, units};

use crate::font::FrontFont;

/// Why the front end's data could not be read.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// The pack has no such item.
    #[error("the pack has no item {item} of {chunk:?}")]
    Missing {
        /// The chunk.
        chunk: Chunk,
        /// The item.
        item: usize,
    },
    /// A screen does not parse.
    #[error("screen {screen}: {source}")]
    Screen {
        /// The screen's number.
        screen: usize,
        /// Why.
        source: tt_formats::frontend::Error,
    },
    /// A font does not parse.
    #[error(transparent)]
    Font(#[from] tt_formats::font::Error),
    /// The text does not parse.
    #[error(transparent)]
    Text(#[from] tt_formats::text::Error),
    /// The cursor sheet is not the size it should be.
    #[error("the cursor sheet: {0}")]
    Cursor(tt_formats::image::WrongSize),
}

/// The length of a placeholder screen.
const PLACEHOLDER: usize = 2;

/// The front end's data.
#[derive(Debug, Clone)]
pub struct Assets<'a> {
    pub(crate) screens: Vec<Option<Screen<'a>>>,
    pub(crate) strings: Vec<Vec<u16>>,
    fonts: [Font<'a>; 3],
    pub(crate) cursor: IndexedImage<'a>,
    pub(crate) trail: &'a [u8],
}

impl<'a> Assets<'a> {
    /// Reads the data from `pack`: the screens, with none for a placeholder, the front end's
    /// text in `language`, the three fonts, the cursor sheet and the score sheet's 6 by 18
    /// trail.
    ///
    /// # Errors
    ///
    /// When an item is missing or does not parse.
    pub fn read(pack: &Pack<'a>, language: Chunk) -> Result<Self, Error> {
        let item = |chunk: Chunk, item: usize| pack.item(chunk, item).ok_or(Error::Missing { chunk, item });
        let screens = pack
            .items(Chunk::FrontEndScreens)
            .enumerate()
            .map(|(screen, bytes)| {
                if bytes.len() == PLACEHOLDER {
                    return Ok(None);
                }
                Screen::parse(bytes)
                    .map(Some)
                    .map_err(|source| Error::Screen { screen, source })
            })
            .collect::<Result<_, _>>()?;
        let table = StringTable::parse(item(language, TextItem::FrontEnd.index())?)?;
        let strings = table.strings.iter().map(|text| units(text)).collect();
        let font = |number: usize| -> Result<Font<'a>, Error> {
            Ok(Font::parse(
                item(Chunk::FontTables, number)?,
                item(Chunk::FontGlyphs, number)?,
            )?)
        };
        let cursor =
            IndexedImage::cursor_sheet(item(Chunk::FrontEndBitmaps, FrontEndBitmap::Cursor.index())?)
                .map_err(Error::Cursor)?;
        let trail = item(Chunk::FrontEndBitmaps, FrontEndBitmap::BarStep.index())?;
        Ok(Self {
            screens,
            strings,
            fonts: [
                font(FrontFont::Plain.index())?,
                font(FrontFont::Lit.index())?,
                font(FrontFont::Head.index())?,
            ],
            cursor,
            trail,
        })
    }

    /// The data made of its parts: the screens by number, the strings by number, the plain, lit
    /// and head fonts, the cursor sheet and the trail.
    #[must_use]
    pub fn of(
        screens: Vec<Option<Screen<'a>>>,
        strings: Vec<Vec<u16>>,
        fonts: [Font<'a>; 3],
        cursor: IndexedImage<'a>,
        trail: &'a [u8],
    ) -> Self {
        Self {
            screens,
            strings,
            fonts,
            cursor,
            trail,
        }
    }

    /// The front end's font `font`.
    pub(crate) fn font(&self, font: FrontFont) -> &Font<'a> {
        &self.fonts[font.index()]
    }

    /// String `number` of the text, empty when there is none.
    pub(crate) fn string(&self, number: u16) -> &[u16] {
        self.strings.get(usize::from(number)).map_or(&[], Vec::as_slice)
    }
}
