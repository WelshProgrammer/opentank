//! The text of the language chunk: string tables and name lists.
//!
//! Items 0 to 41 are string tables: the messages of levels 0 to 39, then the front end's text
//! and the in-game status text.
//!
//! Items 42 to 46 are name lists, which the game loads at level set-up: one list of weapon
//! names per era, then one list shared by all eras.

use crate::bytes::{Reader, Truncated};
use crate::era::Era;
use crate::kali::LevelNumber;
use crate::parse::Parse;

/// The 16-bit units of `text`, as the game's string tables hold text and its fonts draw it.
#[must_use]
pub fn units(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

/// Bytes in a UTF-16 unit.
const UNIT_BYTES: usize = 2;

/// An item of a language chunk, by what it holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TextItem {
    /// The messages of a level, a string table.
    LevelMessages(LevelNumber),
    /// The front end's text, a string table.
    FrontEnd,
    /// The in-game status text, a string table.
    Status,
    /// The weapon names of an era, a name list.
    WeaponNames(Era),
    /// The names shared by all eras, a name list.
    SharedNames,
}

impl TextItem {
    /// How many items a language chunk has.
    pub const COUNT: usize = Self::SHARED_NAMES + 1;

    const FRONT_END: usize = 40;
    const STATUS: usize = 41;
    const FIRST_WEAPON_NAMES: usize = 42;
    const SHARED_NAMES: usize = 46;

    /// The item's position in the chunk.
    #[must_use]
    pub fn index(self) -> usize {
        match self {
            Self::LevelMessages(level) => usize::from(level.get()),
            Self::FrontEnd => Self::FRONT_END,
            Self::Status => Self::STATUS,
            Self::WeaponNames(era) => Self::FIRST_WEAPON_NAMES + era.index(),
            Self::SharedNames => Self::SHARED_NAMES,
        }
    }
}

/// Why a string table could not be read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum Error {
    /// The item ends inside its header or a string.
    #[error(transparent)]
    Truncated(#[from] Truncated),
    /// The header's byte count is not the length of what follows it.
    #[error("the header counts {stated} bytes of strings and {actual} follow it")]
    Length {
        /// The count in the header.
        stated: usize,
        /// The bytes after the header.
        actual: usize,
    },
    /// The table has more strings than the game's tables hold.
    #[error("the table has {0} strings; the game has room for 1,024")]
    TooMany(usize),
    /// A string has no terminating zero as its last character.
    #[error("string {0} does not end with a zero")]
    Unterminated(usize),
    /// A string is not valid UTF-16.
    #[error("string {0} is not valid UTF-16")]
    Encoding(usize),
    /// Bytes are left over after the last string.
    #[error("{0} bytes follow the last string")]
    Trailing(usize),
}

/// A string table: the strings of one item, in order.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct StringTable {
    /// The strings, without their terminating zeros.
    pub strings: Vec<String>,
}

impl StringTable {
    /// The most strings a table has: what the game's tables in memory hold.
    pub const MAX_STRINGS: usize = 1024;
}

impl Parse<'_> for StringTable {
    type Error = Error;

    /// Reads a string table: a count, the byte length of the rest, then each string as a length
    /// in characters, counting its terminating zero, and that many UTF-16LE characters.
    fn parse(item: &[u8]) -> Result<Self, Error> {
        let mut reader = Reader::new(item);
        let count = reader.size()?;
        let stated = reader.size()?;
        if stated != reader.remaining() {
            return Err(Error::Length {
                stated,
                actual: reader.remaining(),
            });
        }
        if count > Self::MAX_STRINGS {
            return Err(Error::TooMany(count));
        }
        let mut strings = Vec::with_capacity(count);
        for index in 0..count {
            let characters = reader.size()?;
            let (units, _) = reader
                .bytes(characters.saturating_mul(UNIT_BYTES))?
                .as_chunks::<UNIT_BYTES>();
            let Some((&[0, 0], text)) = units.split_last() else {
                return Err(Error::Unterminated(index));
            };
            let text: Vec<u16> = text.iter().copied().map(u16::from_le_bytes).collect();
            strings.push(String::from_utf16(&text).map_err(|_| Error::Encoding(index))?);
        }
        if !reader.is_empty() {
            return Err(Error::Trailing(reader.remaining()));
        }
        Ok(Self { strings })
    }
}

/// Why a name list could not be read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum NamesError {
    /// The item is not a whole number of 16-bit units.
    #[error("the name list is {0} bytes long, which is not a whole number of 16-bit units")]
    OddLength(usize),
    /// A line is longer than the game's line buffer, which the game's parser would overrun.
    #[error("name {0} is longer than the 50 units the game has room for")]
    LineTooLong(usize),
    /// A name is not valid UTF-16.
    #[error("name {0} is not valid UTF-16")]
    Encoding(usize),
}

/// A name list: the names of one item, in order.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct NameList {
    /// The names.
    pub names: Vec<String>,
}

impl NameList {
    /// Names the game makes room for in an era's list of weapon names.
    pub const WEAPON_NAMES: usize = 7;

    /// Names the game makes room for in the shared list.
    pub const SHARED_NAMES: usize = 46;

    /// Units the game's line buffer holds while it reads a name.
    pub const LINE_UNITS: usize = 50;

    /// The unit that ends a line: a line feed.
    const LINE_END: u16 = 10;

    /// The unit that ends the list: an asterisk.
    const LIST_END: u16 = 42;

    /// The units kept at the end of a name: printable ASCII.
    const PRINTABLE: std::ops::RangeInclusive<u16> = 32..=126;
}

impl Parse<'_> for NameList {
    type Error = NamesError;

    /// Reads a name list: 16-bit little-endian units, one name a line, with empty lines skipped
    /// and `*` ending the list. The game stops only at the `*` and would read past an item
    /// without one, though every retail list has it. Here the end of the item ends the list
    /// too, and units after the last line feed are not a name.
    ///
    /// The game keeps every unit of a line, so each retail name ends in a carriage return and
    /// other stray units. Trailing units outside 32 to 126 are dropped here.
    fn parse(item: &[u8]) -> Result<Self, NamesError> {
        let (units, rest) = item.as_chunks::<UNIT_BYTES>();
        if !rest.is_empty() {
            return Err(NamesError::OddLength(item.len()));
        }
        let mut names = Vec::new();
        let mut line: Vec<u16> = Vec::new();
        for unit in units.iter().copied().map(u16::from_le_bytes) {
            match unit {
                Self::LIST_END => break,
                Self::LINE_END if line.is_empty() => {}
                Self::LINE_END => {
                    let kept = line
                        .iter()
                        .rposition(|unit| Self::PRINTABLE.contains(unit))
                        .map_or(0, |last| last + 1);
                    let name =
                        String::from_utf16(&line[..kept]).map_err(|_| NamesError::Encoding(names.len()))?;
                    names.push(name);
                    line.clear();
                }
                _ if line.len() == Self::LINE_UNITS => return Err(NamesError::LineTooLong(names.len())),
                _ => line.push(unit),
            }
        }
        Ok(Self { names })
    }
}

#[cfg(test)]
mod tests;
