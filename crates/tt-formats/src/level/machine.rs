//! Array 15 of the object section: a level's part-o-matic.

use super::objects::{Array, ArrayRecord};
use super::placement::Placement;
use crate::era::EraNumber;
use crate::player::Player;
use crate::raw::Unknown;
use crate::record::{Fields, Record};

/// One entry of a part-o-matic's list: 4 bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, serde::Serialize, serde::Deserialize)]
pub struct Entry {
    /// Byte 0, which nothing reads.
    pub unused_0: u8,
    /// Byte 1: the class of what the entry makes, 0 for a tank part, 1 for a projectile and 20
    /// for a pickup.
    pub class: u8,
    /// Byte 2: a part's kind, a projectile's number or a pickup's type.
    pub kind: u8,
    /// Byte 3: a part's number, read for a tank part only.
    pub number: u8,
}

impl Entry {
    /// The size of an entry in a record.
    pub const BYTES: usize = 4;
}

/// A record of array 15: where a part-o-matic stands, whose it is and what it builds.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct PartOMatic {
    /// Byte 0: the player that owns the machine.
    pub owner: Player,
    /// Byte 1: the machine's era, which picks the types of its ring, hopper and funnel.
    pub era: EraNumber,
    /// Byte 2: how many entries the list has.
    pub count: u8,
    /// Byte 3: the list's flag bits. Bit 0 starts the list again once it reaches its end.
    pub list_bits: u8,
    /// Where the machine stands and how it is turned.
    pub placement: Placement,
    /// The entries the record has room for, of which the first `count` are the list.
    pub entries: Vec<Entry>,
}

impl PartOMatic {
    /// How many entries a record has room for.
    pub const ROOM: usize = (552 - Self::ENTRIES_AT) / Entry::BYTES;

    const OWNER_AT: usize = 0;
    const ERA_AT: usize = 1;
    const COUNT_AT: usize = 2;
    const LIST_BITS_AT: usize = 3;
    const PLACEMENT_AT: usize = 8;
    const ENTRIES_AT: usize = 32;

    /// The list: the first `count` entries, or every entry the record has room for when the
    /// count is larger.
    #[must_use]
    pub fn list(&self) -> &[Entry] {
        &self.entries[..usize::from(self.count).min(self.entries.len())]
    }
}

impl Record for PartOMatic {
    const NAME: &'static str = "part-o-matic";
    type Bytes = [u8; 552];
    type Error = Unknown;

    fn read(bytes: &Self::Bytes) -> Result<Self, Unknown> {
        let (entries, _) = bytes[Self::ENTRIES_AT..].as_chunks::<{ Entry::BYTES }>();
        Ok(Self {
            owner: Player::new(bytes.u8_at::<{ Self::OWNER_AT }>()),
            era: EraNumber::from(bytes.u8_at::<{ Self::ERA_AT }>()),
            count: bytes.u8_at::<{ Self::COUNT_AT }>(),
            list_bits: bytes.u8_at::<{ Self::LIST_BITS_AT }>(),
            placement: Placement::read(bytes.bytes_at::<{ Self::PLACEMENT_AT }, { Placement::BYTES }>())?,
            entries: entries
                .iter()
                .map(|&[unused_0, class, kind, number]| Entry {
                    unused_0,
                    class,
                    kind,
                    number,
                })
                .collect(),
        })
    }
}

impl ArrayRecord for PartOMatic {
    const ARRAY: Array = Array::PartOMatics;
}
