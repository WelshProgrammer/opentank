//! The KALI pack, `tankdata.bin`: every graphic, model, sound effect, table and level of the
//! game in one file.
//!
//! The file starts with a table of chunks and levels. A chunk is a numbered list of items, each
//! a file the game once loaded on its own. A level is one blob. Nothing is compressed.
//!
//! The game's own reader, which runs once at start-up, goes by position alone: it never compares
//! the magic, the counts, an entry's id or a chunk's size field. This reader checks all four, and
//! that the chunks and levels follow one another to the end of the file with no gaps.

use std::convert::Infallible;
use std::ops::Range;

use crate::bytes::{Reader, Truncated};
#[cfg(any(test, feature = "test-support"))]
use crate::level::Level;
use crate::parallel;
use crate::parse::Parse;
use crate::raw::{number, raw_enum};
use crate::record::{self, Fields, Record};

/// Why a pack could not be read.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum Error {
    /// The file does not start with `KALI`.
    #[error("not a KALI pack")]
    Magic,
    /// The file ends before a table, an item or a level does.
    #[error(transparent)]
    Truncated(#[from] Truncated),
    /// The header counts some other number of chunks or levels than the game has.
    #[error("the pack has {chunks} chunks and {levels} levels; the game's has 37 and 40")]
    Counts {
        /// The header's chunk count.
        chunks: u32,
        /// The header's level count.
        levels: u32,
    },
    /// The header's table length is not 12 bytes for each chunk and level.
    #[error("the entry table is {0} bytes long; 77 entries take 924")]
    TableLength(u32),
    /// An entry's id is not its position among the chunks or the levels.
    #[error("entry {entry} of the table has the id {id}")]
    EntryId {
        /// The entry's position in the table.
        entry: usize,
        /// The id it carries.
        id: u32,
    },
    /// An entry does not start where the one before it ends.
    #[error("entry {entry} of the table starts at byte {found}; the data before it ends at {expected}")]
    Gap {
        /// The entry's position in the table.
        entry: usize,
        /// Where the entry says its data starts.
        found: usize,
        /// Where the data of the entry before it ends.
        expected: usize,
    },
    /// A chunk has more items than the game's item tables have room for.
    #[error("chunk {chunk} has {items} items; the game has room for 50")]
    ItemCount {
        /// The chunk's position in the table.
        chunk: usize,
        /// How many items it counts.
        items: usize,
    },
    /// A chunk's size field is not the sum of its item sizes.
    #[error("chunk {chunk} is {stated} bytes long by its entry, and its items add up to {actual}")]
    ChunkSize {
        /// The chunk's position in the table.
        chunk: usize,
        /// The size its entry gives.
        stated: usize,
        /// The sum of its item sizes.
        actual: usize,
    },
    /// Bytes are left over after the last level.
    #[error("{0} bytes follow the last level")]
    Trailing(usize),
}

raw_enum! {
    /// The 37 chunks of the pack, by what they hold.
    pub enum Chunk(u8) as "chunk" {
        /// In-game panel art, one set per era.
        PanelArt = 0,
        /// The trigonometry tables.
        Trig = 1,
        /// Hit points of each object type.
        HitPoints = 2,
        /// Armour of each object type.
        Armour = 3,
        /// Mass of each object type.
        Mass = 4,
        /// The projectile table.
        Projectiles = 5,
        /// The wheel table.
        Wheels = 6,
        /// The weapon table.
        Weapons = 7,
        /// The fire envelope of each weapon.
        FireEnvelopes = 8,
        /// The surface table.
        Surfaces = 9,
        /// Liquid textures: a strip for each liquid in each era.
        LiquidTextures = 10,
        /// Texture pages of 256 × 256 pixels.
        Textures = 11,
        /// 3D models, one item per set.
        Models = 12,
        /// Sprites.
        Sprites = 13,
        /// Font tables, one per font.
        FontTables = 14,
        /// Font glyphs, one item per font.
        FontGlyphs = 15,
        /// Shade tables.
        ShadeTables = 16,
        /// Light tables.
        LightTables = 17,
        /// Four items of comma-separated numbers. None of the game's chunk loads names it, and
        /// what the numbers are is not known.
        Unused18 = 18,
        /// Sprite rectangles, as text.
        SpriteRectangles = 19,
        /// Animated tile definitions, as text.
        AnimatedTiles = 20,
        /// Sprite type rectangles, as text.
        SpriteTypes = 21,
        /// Water vertex animation presets, as text.
        WaterPresets = 22,
        /// The era of each wheel, engine and weapon.
        Eras = 23,
        /// The engine table.
        Engines = 24,
        /// The front end's palette.
        FrontEndPalette = 25,
        /// Sound effect sample banks.
        SoundBanks = 26,
        /// The sample directory of each sound bank.
        SoundDirectories = 27,
        /// Front end screens.
        FrontEndScreens = 28,
        /// Tile art, one set per era.
        TileArt = 29,
        /// Dialogue box layouts.
        Dialogues = 30,
        /// The English text, language 1. Empty on the retail disc.
        EnglishText = 31,
        /// The French text, language 2. Empty on the retail disc.
        FrenchText = 32,
        /// The US English text, language 3, the only one the retail disc fills.
        UsEnglishText = 33,
        /// The German text, language 4. Empty on the retail disc.
        GermanText = 34,
        /// Front end bitmaps.
        FrontEndBitmaps = 35,
        /// Empty, and no chunk load names it.
        Unused36 = 36,
    }
}

impl Chunk {
    /// How many chunks the pack has.
    pub const COUNT: usize = Self::ALL.len();

    /// The chunk's position in the pack's table.
    #[must_use]
    pub fn index(self) -> usize {
        usize::from(self.raw())
    }
}

/// An item of [`Chunk::FrontEndBitmaps`], by its number there.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FrontEndBitmap {
    /// The loading bar's step (item 0, `trail.raw`), 6 by 18.
    BarStep = 0,
    /// The cursors (item 1, `fendcur.raw`).
    Cursor = 1,
    /// The logo shown while a level loads (item 2, `llogo.raw`), 640 by 480.
    LoadingLogo = 2,
    /// The small explosions' sheet (item 3), 640 by 480.
    SmallExplosions = 3,
    /// The medium explosions' sheet (item 4), 640 by 480.
    MediumExplosions = 4,
    /// The large explosions' sheet (item 5), 640 by 480.
    LargeExplosions = 5,
}

impl FrontEndBitmap {
    /// Every bitmap, in the order of the chunk.
    pub const ALL: [Self; 6] = [
        Self::BarStep,
        Self::Cursor,
        Self::LoadingLogo,
        Self::SmallExplosions,
        Self::MediumExplosions,
        Self::LargeExplosions,
    ];

    /// The bitmap's item number in the chunk.
    #[must_use]
    pub const fn index(self) -> usize {
        self as usize
    }
}

raw_enum! {
    /// One of the four languages the game has text chunks for. The settings file's `LANGUAGE`
    /// picks the key map, the key codes and the time text, and `DLANG` the text chunk, the
    /// fonts' character map and the yes key; both take these numbers.
    pub enum Language(u8) as "language" {
        /// English (language 1): key map `engmap.txt`, no file suffix and English start-up
        /// messages. Its text chunk is empty.
        English = 1,
        /// French (language 2): `fremap.txt`, suffix `FRE`, yes key O.
        French = 2,
        /// US English (language 3): `usamap.txt`, suffix `USA`, the only language the retail disc
        /// fills.
        UsEnglish = 3,
        /// German (language 4): `germap.txt`, suffix `GER`, yes key J.
        German = 4,
    }
}

impl Language {
    /// The language's text chunk, as the game's loader picks it.
    #[must_use]
    pub fn chunk(self) -> Chunk {
        match self {
            Self::English => Chunk::EnglishText,
            Self::French => Chunk::FrenchText,
            Self::UsEnglish => Chunk::UsEnglishText,
            Self::German => Chunk::GermanText,
        }
    }
}

raw_enum! {
    /// A game mode, which picks a run of levels. Modes 0 to 3 are the campaigns of the four
    /// eras, mode 4 training and mode 5 the time trial.
    pub enum GameMode(u8) as "game mode" {
        /// The stone age campaign.
        StoneAge = 0,
        /// The medieval campaign.
        Medieval = 1,
        /// The modern campaign.
        Modern = 2,
        /// The future campaign.
        Future = 3,
        /// Training (mode 4): eight levels from pack level 24, which the campaign menu's PLAY
        /// TRAINING icon starts.
        Training = 4,
        /// The time trial (mode 5): eight levels from pack level 32, which PLAY TIMETRIAL
        /// starts.
        TimeTrial = 5,
    }
}

impl GameMode {
    const CAMPAIGN_LEVELS: u8 = 6;
    const LATE_MODE_LEVELS: u8 = 8;

    /// How many levels the mode has.
    #[must_use]
    pub fn level_count(self) -> u8 {
        match self {
            Self::StoneAge | Self::Medieval | Self::Modern | Self::Future => Self::CAMPAIGN_LEVELS,
            Self::Training | Self::TimeTrial => Self::LATE_MODE_LEVELS,
        }
    }

    /// The position in the pack of level `level` of the mode, as the game
    /// works it out: the levels of the modes follow one another in the table. `None` for a
    /// level the mode does not have.
    #[must_use]
    pub fn level(self, level: u8) -> Option<LevelNumber> {
        let before: u8 = Self::ALL
            .iter()
            .take_while(|mode| **mode != self)
            .map(|mode| mode.level_count())
            .sum();
        (level < self.level_count())
            .then(|| LevelNumber::try_from(before + level).ok())
            .flatten()
    }
}

number! {
    /// The position of a level in the pack's table.
    pub struct LevelNumber(u8), 40, "level"
}

/// One 12-byte entry of the pack's table.
struct Entry {
    offset: u32,
    id: u32,
    size: u32,
}

impl Entry {
    const OFFSET_AT: usize = 0;
    const ID_AT: usize = 4;
    const SIZE_AT: usize = 8;
}

impl Record for Entry {
    const NAME: &'static str = "entry table";
    type Bytes = [u8; 12];
    type Error = Infallible;

    fn read(bytes: &Self::Bytes) -> Result<Self, Infallible> {
        Ok(Self {
            offset: bytes.u32_at::<{ Self::OFFSET_AT }>(),
            id: bytes.u32_at::<{ Self::ID_AT }>(),
            size: bytes.u32_at::<{ Self::SIZE_AT }>(),
        })
    }
}

/// An item of the pack that failed to parse.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("item {item} of the {chunk:?} chunk: {source}")]
pub struct ItemError<E> {
    /// The item's chunk.
    pub chunk: Chunk,
    /// The item's position in the chunk.
    pub item: usize,
    /// Why it did not parse.
    pub source: ItemFailure<E>,
}

/// Why an item of the pack did not parse.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum ItemFailure<E> {
    /// The chunk has fewer items.
    #[error("the chunk has no such item")]
    Missing,
    /// The item is malformed.
    #[error(transparent)]
    Malformed(E),
}

/// A type the pack holds in one item that is always the same.
pub trait PackItem<'a>: Parse<'a> {
    /// The chunk the item is in.
    const CHUNK: Chunk;

    /// The item's position in the chunk.
    const ITEM: usize = 0;
}

/// A level of the pack that failed to parse.
#[cfg(any(test, feature = "test-support"))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("level {level}: {source}")]
pub struct LevelError {
    /// The level's position in the pack.
    pub level: usize,
    /// Why it did not parse.
    pub source: crate::level::Error,
}

/// A parsed pack, borrowing the file's bytes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pack<'a> {
    data: &'a [u8],
    chunks: Vec<Vec<Range<usize>>>,
    levels: Vec<Range<usize>>,
}

impl<'a> Pack<'a> {
    const MAGIC: &'static [u8; 4] = b"KALI";
    const ITEM_SIZE_BYTES: usize = 4;

    /// The most items a chunk has: the room the game's tables give each chunk.
    pub const MAX_ITEMS: usize = 50;

    /// The items of `chunk`, in order.
    pub fn items(&self, chunk: Chunk) -> impl ExactSizeIterator<Item = &'a [u8]> + '_ {
        let data = self.data;
        self.chunks[chunk.index()]
            .iter()
            .map(move |item| &data[item.clone()])
    }

    /// How many items `chunk` has.
    #[must_use]
    pub fn item_count(&self, chunk: Chunk) -> usize {
        self.chunks[chunk.index()].len()
    }

    /// Item `item` of `chunk`, or `None` past the chunk's last item.
    #[must_use]
    pub fn item(&self, chunk: Chunk, item: usize) -> Option<&'a [u8]> {
        let range = self.chunks[chunk.index()].get(item)?;
        Some(&self.data[range.clone()])
    }

    /// The blob of a level, which the game seeks to before the level's loaders read it.
    #[must_use]
    pub fn level(&self, level: LevelNumber) -> &'a [u8] {
        &self.data[self.levels[usize::from(level.get())].clone()]
    }

    /// Item `item` of `chunk`, parsed as a `T`.
    ///
    /// # Errors
    ///
    /// [`ItemError`] when the chunk has no such item or the item is malformed.
    pub fn parse_item<T: Parse<'a>>(&self, chunk: Chunk, item: usize) -> Result<T, ItemError<T::Error>> {
        let failed = |source| ItemError { chunk, item, source };
        let bytes = self.item(chunk, item).ok_or(failed(ItemFailure::Missing))?;
        T::parse(bytes).map_err(|error| failed(ItemFailure::Malformed(error)))
    }

    /// The item that holds a `T`, parsed.
    ///
    /// # Errors
    ///
    /// [`ItemError`] when the chunk has no such item or the item is malformed.
    pub fn read<T: PackItem<'a>>(&self) -> Result<T, ItemError<T::Error>> {
        self.parse_item(T::CHUNK, T::ITEM)
    }

    /// Every item of `chunk` parsed as a `T`, in order. The items are parsed in parallel.
    ///
    /// # Errors
    ///
    /// [`ItemError`] for the first item in order that is malformed.
    pub fn parse_items<T>(&self, chunk: Chunk) -> Result<Vec<T>, ItemError<T::Error>>
    where
        T: Parse<'a> + Send,
        T::Error: Send,
    {
        let items: Vec<&'a [u8]> = self.items(chunk).collect();
        parallel::try_map(&items, |_, item| T::parse(item)).map_err(|(item, error)| ItemError {
            chunk,
            item,
            source: ItemFailure::Malformed(error),
        })
    }

    /// All 40 levels, parsed in parallel and given in table order, for tests.
    ///
    /// # Errors
    ///
    /// [`LevelError`] for the first level in order that is malformed.
    #[cfg(any(test, feature = "test-support"))]
    pub fn parse_levels(&self) -> Result<Vec<Level<'a>>, LevelError> {
        let data = self.data;
        parallel::try_map(&self.levels, |_, level| Level::parse(&data[level.clone()]))
            .map_err(|(level, source)| LevelError { level, source })
    }

    /// Reads one chunk: its item table, then the items back to back. Returns the items and
    /// where the chunk ends.
    fn read_chunk(data: &'a [u8], chunk: usize, entry: &Entry) -> Result<(Vec<Range<usize>>, usize), Error> {
        let mut reader = Reader::at(data, crate::bytes::to_usize(entry.offset))?;
        let item_count = reader.size()?;
        if item_count > Self::MAX_ITEMS {
            return Err(Error::ItemCount {
                chunk,
                items: item_count,
            });
        }
        let mut sizes = Reader::new(reader.bytes(item_count.saturating_mul(Self::ITEM_SIZE_BYTES))?);
        let mut items = Vec::with_capacity(item_count);
        for _ in 0..item_count {
            let start = reader.position();
            reader.skip(sizes.size()?)?;
            items.push(start..reader.position());
        }
        let actual: usize = items.iter().map(Range::len).sum();
        let stated = crate::bytes::to_usize(entry.size);
        if actual != stated {
            return Err(Error::ChunkSize {
                chunk,
                stated,
                actual,
            });
        }
        Ok((items, reader.position()))
    }
}

impl<'a> Parse<'a> for Pack<'a> {
    type Error = Error;

    /// Reads the tables of a pack and checks that the chunks and levels fill the file.
    fn parse(data: &'a [u8]) -> Result<Self, Error> {
        let mut header = Reader::new(data);
        if header.bytes(Self::MAGIC.len()).ok() != Some(Self::MAGIC) {
            return Err(Error::Magic);
        }
        let chunks = header.u32()?;
        let levels = header.u32()?;
        if usize::try_from(chunks) != Ok(Chunk::COUNT) || usize::try_from(levels) != Ok(LevelNumber::COUNT) {
            return Err(Error::Counts { chunks, levels });
        }
        let entry_count = Chunk::COUNT + LevelNumber::COUNT;
        let table_bytes = header.u32()?;
        if usize::try_from(table_bytes) != Ok(entry_count * record::size_of::<Entry>()) {
            return Err(Error::TableLength(table_bytes));
        }
        let entries: Vec<Entry> = record::read_all(header.records::<Entry>(entry_count)?);
        let (chunk_entries, level_entries) = entries.split_at(Chunk::COUNT);
        let ids = (0..chunks).chain(0..levels);
        if let Some((entry, (found, _))) = entries
            .iter()
            .zip(ids)
            .enumerate()
            .find(|(_, (entry, id))| entry.id != *id)
        {
            return Err(Error::EntryId { entry, id: found.id });
        }

        let mut end = header.position();
        let mut chunk_items = Vec::with_capacity(Chunk::COUNT);
        let mut level_ranges = Vec::with_capacity(LevelNumber::COUNT);
        for (index, entry) in chunk_entries.iter().enumerate() {
            follows(index, entry, end)?;
            let (items, chunk_end) = Self::read_chunk(data, index, entry)?;
            chunk_items.push(items);
            end = chunk_end;
        }
        for (index, entry) in level_entries.iter().enumerate() {
            follows(Chunk::COUNT + index, entry, end)?;
            let mut reader = Reader::at(data, end)?;
            reader.skip(crate::bytes::to_usize(entry.size))?;
            level_ranges.push(end..reader.position());
            end = reader.position();
        }
        if end != data.len() {
            return Err(Error::Trailing(data.len() - end));
        }
        Ok(Self {
            data,
            chunks: chunk_items,
            levels: level_ranges,
        })
    }
}

fn follows(entry: usize, found: &Entry, end: usize) -> Result<(), Error> {
    let found = crate::bytes::to_usize(found.offset);
    if found == end {
        Ok(())
    } else {
        Err(Error::Gap {
            entry,
            found,
            expected: end,
        })
    }
}

#[cfg(test)]
mod tests;
