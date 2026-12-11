//! The game's four eras, and the fifth set of things every era shares.

use std::cmp::Ordering;
use std::fmt;
use std::hash::{Hash, Hasher};

use crate::iff::Id;
use crate::raw::raw_enum;

raw_enum! {
    /// One of the game's four eras.
    pub enum Era(u8) as "era" {
        /// The stone age.
        StoneAge = 0,
        /// The medieval era.
        Medieval = 1,
        /// The modern era.
        Modern = 2,
        /// The future.
        Future = 3,
    }
}

impl Era {
    /// The era's number as an index, 0 to 3.
    #[must_use]
    pub fn index(self) -> usize {
        usize::from(self.raw())
    }

    /// The id of the era's chunk in the files that keep one chunk per era.
    #[must_use]
    pub const fn chunk_id(self) -> Id {
        Id(match self {
            Self::StoneAge => *b"STON",
            Self::Medieval => *b"MEDI",
            Self::Modern => *b"MODN",
            Self::Future => *b"FUTU",
        })
    }
}

raw_enum! {
    /// One of the five sets the textures, models, sounds and tank parts come in: one for each
    /// era and one shared by all four.
    #[derive(serde::Serialize, serde::Deserialize)]
    pub enum EraSet(u8) as "era set" {
        /// The stone age.
        StoneAge = 0,
        /// The medieval era.
        Medieval = 1,
        /// The modern era.
        Modern = 2,
        /// The future.
        Future = 3,
        /// What all four eras share.
        Shared = 4,
    }
}

impl EraSet {
    /// The set's number as an index, 0 to 4.
    #[must_use]
    pub fn index(self) -> usize {
        usize::from(self.raw())
    }

    /// The era whose set this is, or `None` for the shared set.
    #[must_use]
    pub fn era(self) -> Option<Era> {
        Era::try_from(self.raw()).ok()
    }
}

impl From<Era> for EraSet {
    fn from(era: Era) -> Self {
        Self::ALL[era.index()]
    }
}

/// An era as a level's records give it: a byte naming one of the five sets, 0 to 4, which
/// picks the type of each piece.
///
/// No level on the disc has a byte past 4, but the data can hold one, so
/// [`EraNumber::Other`] keeps it. The era compares, hashes, serialises and prints as its byte.
#[derive(Clone, Copy)]
pub enum EraNumber {
    /// A byte of 0 to 4: one of the five sets.
    Set(EraSet),
    /// A byte past 4. [`From<u8>`] never puts a set here.
    Other(u8),
}

impl EraNumber {
    /// The byte as the data gives it.
    #[must_use]
    pub const fn raw(self) -> u8 {
        match self {
            Self::Set(set) => set.raw(),
            Self::Other(value) => value,
        }
    }

    /// The byte as an index into a table by era, which a byte past the table's end misses.
    #[must_use]
    pub fn index(self) -> usize {
        usize::from(self.raw())
    }

    /// The set the byte names, `None` past 4.
    #[must_use]
    pub const fn set(self) -> Option<EraSet> {
        match self {
            Self::Set(set) => Some(set),
            Self::Other(_) => None,
        }
    }
}

impl Default for EraNumber {
    fn default() -> Self {
        Self::Set(EraSet::StoneAge)
    }
}

impl From<u8> for EraNumber {
    fn from(value: u8) -> Self {
        EraSet::try_from(value).map_or(Self::Other(value), Self::Set)
    }
}

impl From<EraSet> for EraNumber {
    fn from(set: EraSet) -> Self {
        Self::Set(set)
    }
}

impl From<Era> for EraNumber {
    fn from(era: Era) -> Self {
        Self::Set(era.into())
    }
}

impl From<EraNumber> for u8 {
    fn from(era: EraNumber) -> Self {
        era.raw()
    }
}

impl fmt::Debug for EraNumber {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(&self.raw(), f)
    }
}

impl PartialEq for EraNumber {
    fn eq(&self, other: &Self) -> bool {
        self.raw() == other.raw()
    }
}

impl Eq for EraNumber {}

impl PartialOrd for EraNumber {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for EraNumber {
    fn cmp(&self, other: &Self) -> Ordering {
        self.raw().cmp(&other.raw())
    }
}

impl Hash for EraNumber {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.raw().hash(state);
    }
}

impl serde::Serialize for EraNumber {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_u8(self.raw())
    }
}

impl<'de> serde::Deserialize<'de> for EraNumber {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        u8::deserialize(deserializer).map(Self::from)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn eras_and_sets_agree_with_their_numbers() {
        for (number, era) in (0..).zip(Era::ALL) {
            assert_eq!(Era::try_from(number), Ok(era));
            assert_eq!(era.index(), usize::from(number));
            assert_eq!(EraSet::from(era).era(), Some(era));
        }
        for (number, set) in (0..).zip(EraSet::ALL) {
            assert_eq!(EraSet::try_from(number), Ok(set));
            assert_eq!(set.index(), usize::from(number));
        }
        assert_eq!(EraSet::Shared.era(), None);
        assert_eq!(Era::try_from(4).unwrap_err().to_string(), "era 4 does not exist");
        assert!(EraSet::try_from(5).is_err());
    }

    #[test]
    fn an_era_number_keeps_every_byte_and_saves_and_hashes_as_it() {
        use crate::StableHash;

        for value in 0..=u8::MAX {
            let era = EraNumber::from(value);
            assert_eq!(era.raw(), value);
            assert_eq!(era.index(), usize::from(value));
            assert_eq!(era.set(), EraSet::try_from(value).ok());
            assert_eq!(matches!(era, EraNumber::Other(_)), value > 4, "byte {value}");
            assert_eq!(format!("{era:?}"), value.to_string());
            assert_eq!(era.stable_hash(), value.stable_hash());
            assert_eq!(
                postcard::to_stdvec(&era).unwrap(),
                postcard::to_stdvec(&value).unwrap()
            );
            assert_eq!(postcard::from_bytes::<EraNumber>(&[value]), Ok(era));
        }
        assert_eq!(EraNumber::Other(3), EraNumber::from(Era::Future));
        assert_eq!(EraNumber::default().raw(), 0);
    }
}
