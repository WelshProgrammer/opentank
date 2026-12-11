//! A level: one blob of the pack, read front to back.
//!
//! The sections come in this order: header, players, terrain, water, objects, aliases, tank
//! types, triggers. Nothing separates them, so each must be read to find the next. Every level
//! on the retail disc is format version 14, the only one read here. A level's messages are a
//! string table of the language chunk, outside the blob.

mod machine;
mod objects;
mod placement;
mod terrain;
mod triggers;
mod water;

use crate::bytes::{Reader, Truncated};
pub use crate::era::Era;
use crate::era::EraSet;
pub use crate::liquid::Liquid;
pub use crate::objects::Band;
use crate::objects::{Part, PartError};
use crate::parse::Parse;
use crate::raw::Unknown;
use crate::record::{self, Fields, Record};

pub use machine::{Entry, PartOMatic};
#[cfg(any(test, feature = "test-support"))]
pub use objects::section as object_section;
pub use objects::{
    Array, Crane, LoosePart, LoosePartError, Objects, Placed, PlacedPickup, Records, Switch, Tank, TankPart,
    TerrainSprite, TransmitterOrReceiver, Turret,
};
pub use placement::{Placement, Position, StoredTurn, TurnOrder};
pub use terrain::{MapPoint, Terrain};
pub use triggers::{
    Action, Argument, ArgumentType, Condition, Mode, Trigger, TriggerAction, TriggerCondition,
};
pub use water::{Bounds, GridPosition, Pool, Water};

/// The format version of every level on the retail disc.
pub const FORMAT_VERSION: u8 = 14;

/// Why a level could not be read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum Error {
    /// The blob ends inside a section.
    #[error(transparent)]
    Truncated(#[from] Truncated),
    /// A section carries a format version other than 14.
    #[error("the {section} is format version {found}; only version 14 is read")]
    Version {
        /// The section that carries the version.
        section: &'static str,
        /// The version found.
        found: u8,
    },
    /// A field that is 0 in every level of the retail disc holds something else.
    #[error("{what} is {found}; it should be 0")]
    Reserved {
        /// The field.
        what: &'static str,
        /// What it holds.
        found: u32,
    },
    /// One of the header's three era numbers is above 3.
    #[error("the level header: {0}")]
    Era(Unknown),
    /// One of the header's seven flag bytes is neither 0 nor 1.
    #[error("flag {index} of the level header is {value}; a flag is 0 or 1")]
    HeaderFlag {
        /// The flag's position among the seven.
        index: usize,
        /// The byte.
        value: u8,
    },
    /// A player's name is not valid UTF-16.
    #[error("the name of player {0} is not valid UTF-16")]
    PlayerName(usize),
    /// The terrain grid is wider or taller than the game's map array.
    #[error("the terrain is {width} by {height} points; the game's map has room for 128 a side")]
    MapSize {
        /// The grid's width.
        width: u8,
        /// The grid's height.
        height: u8,
    },
    /// The terrain grid is not the size the header gives.
    #[error("the terrain is {width} by {height} points and the header gives a map of {map_size} a side")]
    TerrainSize {
        /// The grid's width.
        width: u8,
        /// The grid's height.
        height: u8,
        /// The header's map size.
        map_size: u8,
    },
    /// A grid was given some other number of points than its width times its height.
    #[error("a terrain of {width} by {height} points was given {found}")]
    PointCount {
        /// The grid's width.
        width: u8,
        /// The grid's height.
        height: u8,
        /// How many points were given.
        found: usize,
    },
    /// A byte of the terrain grid is above the highest a point can be.
    #[error("terrain point {index} is {value}; a point is at most 31")]
    TerrainPoint {
        /// The byte's position in the grid.
        index: usize,
        /// The byte.
        value: u8,
    },
    /// The floors of the five height bands do not rise, or one is above 31.
    #[error("the height bands start at {0:?}; they should rise and stay within 31")]
    BandFloors([u8; Band::COUNT]),
    /// The water header counts more systems than the game reads.
    #[error("the water header counts {0} systems; the game reads at most 255")]
    SystemCount(u32),
    /// A count of the water header is not what the pools hold.
    #[error("the water header counts {stated} {what} and the pools hold {actual}")]
    WaterCount {
        /// What is counted.
        what: &'static str,
        /// The count the header gives.
        stated: u32,
        /// The count the pools hold.
        actual: usize,
    },
    /// A pool's box is not the extent of its two lists.
    #[error("the box of pool {pool} is not the extent of its edge and cell lists")]
    PoolBounds {
        /// The pool's position in the section.
        pool: usize,
    },
    /// A pool names a liquid above 6.
    #[error("pool {pool}: {source}")]
    Liquid {
        /// The pool's position in the section.
        pool: usize,
        /// The number.
        source: Unknown,
    },
    /// A loose part names no part.
    #[error("loose part {index}: {source}")]
    LoosePart {
        /// The record's position in array 1.
        index: usize,
        /// What is wrong with it.
        source: PartError,
    },
    /// A record's turn has an order above 6, which the original's turn routine does not know.
    #[error("record {index} of object array {}: {source}", .array.raw())]
    TurnOrder {
        /// The array that holds the record.
        array: Array,
        /// The record's position in the array.
        index: usize,
        /// The order.
        source: Unknown,
    },
    /// The level has more terrain sprites than the game keeps.
    #[error("the level has {0} terrain sprites; the game keeps 512")]
    TerrainSprites(usize),
    /// The alias count does not fit the byte the game reads it as.
    #[error("the level counts {0} aliases; the game reads at most 255")]
    AliasCount(u32),
    /// An alias's name is not ASCII.
    #[error("the name of alias {0} is not ASCII")]
    AliasName(usize),
    /// A tank type lists more parts than the game's record of a tank type holds.
    #[error("tank type {tank_type} has {parts} parts; the game has room for 10")]
    TankTypeParts {
        /// The tank type's number.
        tank_type: usize,
        /// How many parts it lists.
        parts: usize,
    },
    /// A tank type names no part.
    #[error("tank type {tank_type}: {source}")]
    TankTypePart {
        /// The tank type's number.
        tank_type: usize,
        /// What is wrong with the part.
        source: PartError,
    },
    /// A trigger's mode is neither 1 nor 2.
    #[error("trigger {trigger}: {source}")]
    TriggerMode {
        /// The trigger's position in the section.
        trigger: usize,
        /// The mode found.
        source: Unknown,
    },
    /// A condition or an action has a type above the byte the game keeps it in.
    #[error("trigger {trigger} has a condition or action of type {kind}; the game keeps a byte")]
    StatementType {
        /// The trigger's position in the section.
        trigger: usize,
        /// The type.
        kind: u32,
    },
    /// A trigger argument has a type the game's loader stops at: 0, 2 or above 7.
    #[error("trigger {trigger}: {source}")]
    ArgumentType {
        /// The trigger's position in the section.
        trigger: usize,
        /// The type found.
        source: Unknown,
    },
    /// A trigger argument's value is not 4 bytes.
    #[error("trigger {trigger} has an argument with a {size}-byte value; values are 4 bytes")]
    ArgumentSize {
        /// The trigger's position in the section.
        trigger: usize,
        /// The value size the argument gives.
        size: u32,
    },
    /// A trigger has more conditions, actions or arguments than the game's record of a trigger
    /// holds.
    #[error("trigger {trigger} has {count} {what}; the game has room for {limit}")]
    TriggerLimit {
        /// The trigger's position in the section.
        trigger: usize,
        /// What there are too many of.
        what: &'static str,
        /// How many the trigger has.
        count: u32,
        /// How many fit.
        limit: usize,
    },
    /// A trigger's stated size is not its length less 4.
    #[error("trigger {trigger} says its size is {stated} and its fields give {actual}")]
    TriggerSize {
        /// The trigger's position in the section.
        trigger: usize,
        /// The size the trigger gives.
        stated: u32,
        /// The trigger's length in bytes, less 4.
        actual: usize,
    },
    /// The trigger section's stated length is not the length of its contents.
    #[error("the trigger section says it is {stated} bytes long and its triggers end after {actual}")]
    TriggerSectionLength {
        /// The length the section gives.
        stated: u32,
        /// The length of the count, the length field and the triggers.
        actual: usize,
    },
    /// Bytes are left over after the triggers.
    #[error("{0} bytes follow the last trigger")]
    Trailing(usize),
}

fn check_version(section: &'static str, found: u8) -> Result<(), Error> {
    if found == FORMAT_VERSION {
        Ok(())
    } else {
        Err(Error::Version { section, found })
    }
}

fn reserved(what: &'static str, found: impl Into<u32>) -> Result<(), Error> {
    match found.into() {
        0 => Ok(()),
        found => Err(Error::Reserved { what, found }),
    }
}

/// The 15-byte header at the start of the blob.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Header {
    /// The level's era.
    pub era: Era,
    /// Byte 1: the era whose models, texture pages and sound banks 0 to 3 the level loads.
    /// Equal to [`Header::era`] in every retail level.
    pub model_era: Era,
    /// Byte 2: the era whose panel art the level shows. Equal to [`Header::era`] in every
    /// retail level.
    pub panel_era: Era,
    /// Bytes 3 to 9: one flag for each of the seven liquids, in the order of their numbers.
    /// [`Header::liquids_in_use`] reads them.
    pub liquids: [bool; Header::FLAGS],
    /// The size of the square map, in points along a side.
    pub map_size: u8,
    /// Byte 11, equal to the map size in every retail level.
    pub byte_11: u8,
    /// How many player records follow the header.
    pub player_count: u8,
}

impl Header {
    /// Flag bytes in the header.
    pub const FLAGS: usize = 7;

    /// The most liquids a level can use.
    pub const LIQUIDS_IN_USE: usize = 4;

    /// The liquids the level uses: those whose flag is set, in the order of their numbers, up
    /// to four. A fifth is passed over. With none set the original reports an assertion failure
    /// and carries on with none.
    #[must_use]
    pub fn liquids_in_use(&self) -> Vec<Liquid> {
        Liquid::ALL
            .into_iter()
            .zip(self.liquids)
            .filter_map(|(liquid, set)| set.then_some(liquid))
            .take(Self::LIQUIDS_IN_USE)
            .collect()
    }

    const ERA_AT: usize = 0;
    const MODEL_ERA_AT: usize = 1;
    const PANEL_ERA_AT: usize = 2;
    const FLAGS_AT: usize = 3;
    const MAP_SIZE_AT: usize = 10;
    const BYTE_11_AT: usize = 11;
    const BYTE_12_AT: usize = 12;
    const PLAYER_COUNT_AT: usize = 13;
    const VERSION_AT: usize = 14;
}

impl Record for Header {
    const NAME: &'static str = "level header";
    type Bytes = [u8; 15];
    type Error = Error;

    fn read(bytes: &Self::Bytes) -> Result<Self, Error> {
        check_version("header", bytes.u8_at::<{ Self::VERSION_AT }>())?;
        reserved(
            "byte 12 of the level header",
            bytes.u8_at::<{ Self::BYTE_12_AT }>(),
        )?;
        let mut flags = [false; Self::FLAGS];
        let bytes_of_flags: [u8; Self::FLAGS] = bytes.bytes_at::<{ Self::FLAGS_AT }, { Self::FLAGS }>();
        for (index, (flag, value)) in flags.iter_mut().zip(bytes_of_flags).enumerate() {
            *flag = match value {
                0 => false,
                1 => true,
                _ => return Err(Error::HeaderFlag { index, value }),
            };
        }
        Ok(Self {
            era: bytes.u8_at::<{ Self::ERA_AT }>().try_into().map_err(Error::Era)?,
            model_era: bytes
                .u8_at::<{ Self::MODEL_ERA_AT }>()
                .try_into()
                .map_err(Error::Era)?,
            panel_era: bytes
                .u8_at::<{ Self::PANEL_ERA_AT }>()
                .try_into()
                .map_err(Error::Era)?,
            liquids: flags,
            map_size: bytes.u8_at::<{ Self::MAP_SIZE_AT }>(),
            byte_11: bytes.u8_at::<{ Self::BYTE_11_AT }>(),
            player_count: bytes.u8_at::<{ Self::PLAYER_COUNT_AT }>(),
        })
    }
}

/// A player's name is not valid UTF-16.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("the name is not valid UTF-16")]
pub struct BadName;

/// One player's 44-byte record, which follows the header.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Player {
    /// The player's name: the record's first 16 bytes as UTF-16LE, up to the first zero.
    pub name: String,
    /// The whole record. The loader keeps bytes 0 to 33, 36 to 41 and 43.
    pub record: [u8; Player::BYTES],
}

impl Player {
    /// The size of a player record.
    pub const BYTES: usize = 44;

    const NAME_AT: usize = 0;
    const NAME_BYTES: usize = 16;
    const NAME_UNIT_BYTES: usize = 2;
    const ERA_AT: usize = 36;
    const COLOUR_AT: usize = 38;

    /// The player's era set, read from byte 36, which picks every object type that goes by era.
    /// A player can have the fifth set, though no level gives one.
    ///
    /// # Errors
    ///
    /// [`Unknown`] for a byte above 4.
    pub fn era_set(&self) -> Result<EraSet, Unknown> {
        EraSet::try_from(self.record.u8_at::<{ Self::ERA_AT }>())
    }

    /// The player's colour number, read from byte 38: 0 to 3 for red, green, blue and yellow.
    #[must_use]
    pub fn colour_number(&self) -> u8 {
        self.record.u8_at::<{ Self::COLOUR_AT }>()
    }
}

impl Record for Player {
    const NAME: &'static str = "player list";
    type Bytes = [u8; Self::BYTES];
    type Error = BadName;

    fn read(bytes: &[u8; Self::BYTES]) -> Result<Self, BadName> {
        let name: [u8; Self::NAME_BYTES] = bytes.bytes_at::<{ Self::NAME_AT }, { Self::NAME_BYTES }>();
        let (units, _) = name.as_chunks::<{ Self::NAME_UNIT_BYTES }>();
        let units: Vec<u16> = units
            .iter()
            .copied()
            .map(u16::from_le_bytes)
            .take_while(|&unit| unit != 0)
            .collect();
        Ok(Self {
            name: String::from_utf16(&units).map_err(|_| BadName)?,
            record: *bytes,
        })
    }
}

/// A name the level gives to a number, which the triggers refer to. The game keeps only the
/// low 16 bits of the number, and drops the name.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Alias {
    /// The name.
    pub name: String,
    /// The number.
    pub number: u32,
}

impl Alias {
    /// The most aliases a level has: the game reads only the low byte of the count.
    pub const MAX: u32 = 255;

    const NAME_AT: usize = 0;
    const NAME_BYTES: usize = 40;
    const NUMBER_AT: usize = 40;
}

impl Record for Alias {
    const NAME: &'static str = "alias list";
    type Bytes = [u8; 44];
    type Error = BadName;

    fn read(bytes: &Self::Bytes) -> Result<Self, BadName> {
        let name: [u8; Self::NAME_BYTES] = bytes.bytes_at::<{ Self::NAME_AT }, { Self::NAME_BYTES }>();
        let length = name.iter().position(|&byte| byte == 0).unwrap_or(name.len());
        let name = &name[..length];
        if !name.is_ascii() {
            return Err(BadName);
        }
        Ok(Self {
            name: name.iter().copied().map(char::from).collect(),
            number: bytes.u32_at::<{ Self::NUMBER_AT }>(),
        })
    }
}

/// A design of tank: its parts from the bottom of the stack up.
#[derive(Debug, Clone, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub struct TankType {
    /// The parts, in file order.
    pub parts: Vec<Part>,
}

impl TankType {
    /// The most parts a tank type has room for in the game's own record of it.
    pub const MAX_PARTS: usize = 10;
}

/// A parsed level, borrowing the blob.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Level<'a> {
    /// The header.
    pub header: Header,
    /// The players, as many as the header counts.
    pub players: Vec<Player>,
    /// The terrain.
    pub terrain: Terrain<'a>,
    /// The water.
    pub water: Water,
    /// The object arrays.
    pub objects: Objects<'a>,
    /// The aliases.
    pub aliases: Vec<Alias>,
    /// The tank types, indexed by tank type number.
    pub tank_types: Vec<TankType>,
    /// The triggers.
    pub triggers: Vec<Trigger>,
}

impl<'a> Parse<'a> for Level<'a> {
    type Error = Error;

    /// Parses a level blob, which must end on the last trigger's last byte.
    fn parse(blob: &'a [u8]) -> Result<Self, Error> {
        let mut reader = Reader::new(blob);
        let header = Header::read(&reader.array()?)?;
        let players = record::try_read_all(reader.records::<Player>(usize::from(header.player_count))?)
            .map_err(|(index, BadName)| Error::PlayerName(index))?;
        let terrain = terrain::read(&mut reader, header.map_size)?;
        let water = water::read(&mut reader)?;
        let objects = objects::read(&mut reader)?;
        let aliases = read_aliases(&mut reader)?;
        let tank_types = read_tank_types(&mut reader)?;
        let triggers = triggers::read(&mut reader)?;
        if !reader.is_empty() {
            return Err(Error::Trailing(reader.remaining()));
        }
        Ok(Self {
            header,
            players,
            terrain,
            water,
            objects,
            aliases,
            tank_types,
            triggers,
        })
    }
}

/// Reads the aliases as the game does: a 32-bit count, then that many 44-byte entries.
fn read_aliases(reader: &mut Reader<'_>) -> Result<Vec<Alias>, Error> {
    let count = reader.u32()?;
    if count > Alias::MAX {
        return Err(Error::AliasCount(count));
    }
    let entries = reader.records::<Alias>(crate::bytes::to_usize(count))?;
    record::try_read_all(entries).map_err(|(index, BadName)| Error::AliasName(index))
}

/// Reads the tank types as the game does: a count byte, then for each type a part count byte and
/// that many 16-bit part codes.
fn read_tank_types(reader: &mut Reader<'_>) -> Result<Vec<TankType>, Error> {
    let count = reader.u8()?;
    (0..usize::from(count))
        .map(|tank_type| {
            let parts = usize::from(reader.u8()?);
            if parts > TankType::MAX_PARTS {
                return Err(Error::TankTypeParts { tank_type, parts });
            }
            let parts = (0..parts)
                .map(|_| {
                    let code = reader.u16()?;
                    Part::from_code(code).map_err(|source| Error::TankTypePart { tank_type, source })
                })
                .collect::<Result<_, _>>()?;
            Ok(TankType { parts })
        })
        .collect()
}

#[cfg(test)]
mod tests;
