//! Terrain tile art: the tile sets and the game palette of each era, and how a map square is
//! drawn from them.
//!
//! The tile art item is a `FORM` of type `CDAT` with one chunk per era, `STON`, `MEDI`, `MODN`
//! and `FUTU`. Each wraps a `BODY` that is a further `FORM CDAT` of 13 `TILE` chunks and a
//! `CPAL` chunk, each with its contents in a `BODY`. The loaders keep the 13 tile sets in file
//! order, and the palette.
//!
//! A tile set is a whole number of variants of 5,184 bytes. A variant holds the pixels of a map
//! square already cut to shape: four pieces of 1,296 bytes, each holding nine piece shapes back
//! to back as rows of palette indexes with no padding. The game draws a square as four
//! pieces, each from a variant of its own.

mod square;

use crate::era::Era;
use crate::iff::{self, Form, Id};
use crate::kali::{self, PackItem};
use crate::objects::Band;
use crate::palette::{self, Palette};
use crate::parse::Parse;
use crate::raw::number;
use crate::record::Key;

pub use square::{Piece, SQUARE_WIDTH, Span, Square, SquareShape};

/// Bytes in one variant of a tile set.
pub const VARIANT_BYTES: usize = 5184;

/// Bytes of a variant that belong to one piece.
pub const PIECE_BYTES: usize = VARIANT_BYTES / Piece::ALL.len();

/// One variant of a tile set.
pub type Variant = [u8; VARIANT_BYTES];

number! {
    /// The number of a tile set within an era.
    pub struct TileSetNumber(u8), 13, "tile set"
}

/// The chunk that holds one tile set.
const TILE: Id = Id(*b"TILE");

/// The chunk that holds the palette.
const CPAL: Id = Id(*b"CPAL");

/// Why the tile art could not be read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum Error {
    /// The item is not the IFF file expected.
    #[error(transparent)]
    Iff(#[from] iff::Error),
    /// An era does not have 13 tile sets.
    #[error("{era:?} has {found} tile sets; there should be 13")]
    SetCount {
        /// The era.
        era: Era,
        /// How many `TILE` chunks it has.
        found: usize,
    },
    /// A tile set is not a whole number of variants.
    #[error(
        "tile set {set} of {era:?} is {bytes} bytes long, which is not a whole number of 5184-byte variants"
    )]
    SetSize {
        /// The era.
        era: Era,
        /// The set's number.
        set: usize,
        /// The set's length.
        bytes: usize,
    },
    /// An era has more than one palette.
    #[error("{0:?} has more than one palette")]
    SecondPalette(Era),
    /// An era's palette is malformed.
    #[error("the palette of {era:?}: {source}")]
    Palette {
        /// The era.
        era: Era,
        /// What is wrong with it.
        source: palette::Error,
    },
}

/// One tile set: its variants.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TileSet<'a> {
    variants: &'a [Variant],
}

impl<'a> TileSet<'a> {
    /// The set's variants. The plain sets of the retail disc have two and the mixed sets four.
    #[must_use]
    pub fn variants(&self) -> &'a [Variant] {
        self.variants
    }
}

bitflags::bitflags! {
    /// The top three bits of a ground byte.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
    pub struct GroundFlags: u8 {
        /// The piece has no tile.
        const NO_TILE = 1 << 5;
        const _ = 0b1110_0000;
    }
}

/// The byte that says what one piece of a map square is drawn from. A map point has four, one
/// for each piece.
///
/// The low 2 bits are the variant and the next 3 the height band, which together make the
/// piece's terrain value, band × 4 + variant. The top three bits are [`GroundFlags`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Ground(pub u8);

impl Ground {
    const VARIANT_MASK: u8 = 0b0000_0011;
    const BAND_MASK: u8 = 0b0001_1100;
    const TERRAIN_MASK: u8 = Self::BAND_MASK | Self::VARIANT_MASK;

    /// What a band is multiplied by to sit above the variant bits, which is also how many
    /// variants a band has.
    pub const BAND_UNIT: u8 = Self::VARIANT_MASK + 1;

    /// The byte for a band and a variant from 0 to 3. Higher bits of `variant` are dropped.
    #[must_use]
    pub fn new(band: Band, variant: u8) -> Self {
        Self(band.get() * Self::BAND_UNIT + (variant & Self::VARIANT_MASK))
    }

    /// The top three bits.
    #[must_use]
    pub fn flags(self) -> GroundFlags {
        GroundFlags::from_bits_truncate(self.0)
    }

    /// Whether the piece has a tile.
    #[must_use]
    pub fn has_tile(self) -> bool {
        !self.flags().contains(GroundFlags::NO_TILE)
    }

    /// The terrain value, band × 4 + variant, from 0 to 31.
    #[must_use]
    pub fn terrain(self) -> u8 {
        self.0 & Self::TERRAIN_MASK
    }

    /// The byte with the low 5 bits of `terrain` as its terrain value and its flags kept.
    #[must_use]
    pub fn with_terrain(self, terrain: u8) -> Self {
        Self(self.flags().bits() | (terrain & Self::TERRAIN_MASK))
    }

    /// The height band, or `None` for one of the three values above the five bands.
    #[must_use]
    pub fn band(self) -> Option<Band> {
        Band::new(self.terrain() / Self::BAND_UNIT)
    }

    /// The variant within the tile set, 0 to 3.
    #[must_use]
    pub fn variant(self) -> usize {
        usize::from(self.0 & Self::VARIANT_MASK)
    }
}

/// The `other` number of a piece of a square, 0 to 15, which with the piece's band picks the
/// tile set it is drawn from. Each blending step adds 1 or 2 within its 4 bits, so a piece
/// mixed from two sides can reach 5 or 6 on bands 0 to 3. The names describe the one-step case,
/// which is what the sets were drawn for. Values outside 2 to 6 give no tile on bands 0 to 3.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Other(u8);

impl Other {
    /// The band's plain set on bands 0 to 3 (2).
    pub const PLAIN: Self = Self(2);

    /// Plain plus 1 (3): the piece on the higher band of a border, drawn mixed with the band
    /// below.
    pub const MIXED_BELOW: Self = Self(3);

    /// Plain plus 2 (4): the piece on the lower band of a border, drawn mixed with the band
    /// above.
    pub const MIXED_ABOVE: Self = Self(4);

    /// Band 4's plain set, set 12 (5).
    pub const TOP_PLAIN: Self = Self(5);

    /// Band 4's piece on a border with band 3, set 10 (6, which is 5 plus 1).
    pub const TOP_MIXED: Self = Self(6);

    /// The number `value` modulo [`OtherPair::HALF_VALUES`], as a half byte keeps it.
    #[must_use]
    pub const fn new(value: u8) -> Self {
        Self(value % OtherPair::HALF_VALUES)
    }

    /// The number itself.
    #[must_use]
    pub const fn get(self) -> u8 {
        self.0
    }
}

/// A byte that holds two `other` numbers, one in each half. A map point has two, holding its
/// four pieces' numbers in this order: low half of the first, high half of the first, low half
/// of the second, high half of the second.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct OtherPair(pub u8);

impl OtherPair {
    /// How many values half a byte takes, so an `other` runs from 0 to 15.
    pub const HALF_VALUES: u8 = 16;

    /// The byte for two numbers. Each is taken modulo [`OtherPair::HALF_VALUES`].
    #[must_use]
    pub fn new(low: u8, high: u8) -> Self {
        Self(high % Self::HALF_VALUES * Self::HALF_VALUES + low % Self::HALF_VALUES)
    }

    /// The number in the low half.
    #[must_use]
    pub fn low(self) -> Other {
        Other::new(self.0 % Self::HALF_VALUES)
    }

    /// The number in the high half.
    #[must_use]
    pub fn high(self) -> Other {
        Other::new(self.0 / Self::HALF_VALUES)
    }

    /// The byte with `other` in its low half.
    #[must_use]
    pub fn with_low(self, other: Other) -> Self {
        Self::new(other.get(), self.high().get())
    }

    /// The byte with `other` in its high half.
    #[must_use]
    pub fn with_high(self, other: Other) -> Self {
        Self::new(self.low().get(), other.get())
    }
}

/// Which variant of which tile set a piece is drawn from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Choice {
    /// The tile set.
    pub set: TileSetNumber,
    /// The variant within the set, 0 to 3.
    pub variant: usize,
}

impl Choice {
    /// The lowest `other` number that picks a set for bands 0 to 3.
    const FIRST_OTHER: Other = Other::PLAIN;

    /// The tile set for each of height bands 0 to 3 and each `other` from 2 to 6.
    const SET_OF: [[u8; 5]; 4] = [
        [0, 0, 2, 12, 11],
        [3, 1, 5, 12, 10],
        [6, 4, 8, 12, 10],
        [9, 7, 11, 12, 10],
    ];

    /// The set of band 4 for an `other` of 5, [`Other::TOP_PLAIN`].
    const HIGHEST_BAND_ODD_SET: u8 = 12;

    /// The set of band 4 for every other `other`.
    const HIGHEST_BAND_SET: u8 = 10;

    /// The tile the game picks for a ground byte and an `other` number, or `None` for no
    /// tile.
    ///
    /// For bands 0 to 3 `other` runs from 2 to 6 and any other value gives no tile. Band 4 has
    /// one set for an `other` of 5 and another for every other value, in or out of that range.
    ///
    /// A band above 4 gives `None`. The game gives no tile there for variant 0 and reads a bad
    /// address for the others. Nothing on the retail disc is known to reach it.
    #[must_use]
    pub fn of(ground: Ground, other: Other) -> Option<Self> {
        if !ground.has_tile() {
            return None;
        }
        let band = ground.band()?;
        let set = match Self::SET_OF.get(band.index()) {
            Some(sets) => *sets.get(usize::from(other.get().checked_sub(Self::FIRST_OTHER.get())?))?,
            None if other == Other::TOP_PLAIN => Self::HIGHEST_BAND_ODD_SET,
            None => Self::HIGHEST_BAND_SET,
        };
        Some(Self {
            set: TileSetNumber::try_from(set).ok()?,
            variant: ground.variant(),
        })
    }
}

/// The tile sets and the palette of one era.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct EraTiles<'a> {
    sets: [TileSet<'a>; TileSetNumber::COUNT],
    palette: Palette,
}

impl<'a> EraTiles<'a> {
    /// The 13 tile sets in file order.
    #[must_use]
    pub fn sets(&self) -> &[TileSet<'a>; TileSetNumber::COUNT] {
        &self.sets
    }

    /// One tile set.
    #[must_use]
    pub fn set(&self, set: TileSetNumber) -> TileSet<'a> {
        self.sets[set.index()]
    }

    /// The game palette. The four eras of the retail disc hold the same one.
    #[must_use]
    pub fn palette(&self) -> &Palette {
        &self.palette
    }

    /// The variant [`Choice::of`] picks for `ground` and `other`, or `None` for no tile or a
    /// variant the set does not have. The game does not check the variant against the set and
    /// would read past the set's data.
    #[must_use]
    pub fn variant(&self, ground: Ground, other: Other) -> Option<&'a Variant> {
        let choice = Choice::of(ground, other)?;
        self.set(choice.set).variants.get(choice.variant)
    }
}

/// The tile art of the four eras: item 0 of [`kali::Chunk::TileArt`], which the game loads
/// for the level's set-up.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct TileArt<'a> {
    eras: [EraTiles<'a>; Era::ALL.len()],
}

impl<'a> TileArt<'a> {
    /// The tile sets and palette of `era`.
    #[must_use]
    pub fn era(&self, era: Era) -> &EraTiles<'a> {
        &self.eras[era.index()]
    }
}

impl<'a> PackItem<'a> for TileArt<'a> {
    const CHUNK: kali::Chunk = kali::Chunk::TileArt;
}

impl<'a> Parse<'a> for TileArt<'a> {
    type Error = Error;

    /// Reads the tile art from its pack item.
    fn parse(item: &'a [u8]) -> Result<Self, Error> {
        let file = Form::parse(item, Id::CDAT)?;
        let [stone_age, medieval, modern, future] = Era::ALL;
        Ok(Self {
            eras: [
                read_era(&file, stone_age)?,
                read_era(&file, medieval)?,
                read_era(&file, modern)?,
                read_era(&file, future)?,
            ],
        })
    }
}

fn read_era<'a>(file: &Form<'a>, era: Era) -> Result<EraTiles<'a>, Error> {
    let inner = file.era(era)?;
    let mut sets = Vec::with_capacity(TileSetNumber::COUNT);
    let mut palette = None;
    for chunk in inner.chunks() {
        let chunk = chunk?;
        if chunk.id == TILE {
            let bytes = chunk.child(Id::BODY)?.data;
            let (variants, rest) = bytes.as_chunks::<VARIANT_BYTES>();
            if !rest.is_empty() {
                return Err(Error::SetSize {
                    era,
                    set: sets.len(),
                    bytes: bytes.len(),
                });
            }
            sets.push(TileSet { variants });
        } else if chunk.id == CPAL {
            if palette.is_some() {
                return Err(Error::SecondPalette(era));
            }
            let colours = chunk.child(Id::BODY)?.data;
            palette = Some(Palette::parse(colours).map_err(|source| Error::Palette { era, source })?);
        }
    }
    let found = sets.len();
    let sets = sets.try_into().map_err(|_| Error::SetCount { era, found })?;
    let palette = palette.ok_or(iff::Error::Missing(CPAL))?;
    Ok(EraTiles { sets, palette })
}

#[cfg(test)]
mod tests;
