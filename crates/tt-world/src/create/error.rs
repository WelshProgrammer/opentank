//! Why a level's objects could not be made.

use std::fmt;

use tt_formats::level::Array;
use tt_formats::objects::{PartError, TypeNumber};
use tt_formats::player::Player;
use tt_formats::raw::Unknown;

use super::{MAX_ENTRIES, MAX_TANK_PARTS};
use crate::object::ObjectNumber;

/// A record of one of a level's object arrays.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Record {
    /// The array.
    pub array: Array,
    /// The record's place in the array, from 0.
    pub index: usize,
}

impl fmt::Display for Record {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "record {} of object array {}", self.index, self.array.raw())
    }
}

/// Why a level's objects could not be made.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum Error {
    /// A record names a player the level does not have.
    #[error("{record} belongs to player {player}; the level has {players} players")]
    NoPlayer {
        /// The record.
        record: Record,
        /// The player it names.
        player: Player,
        /// How many players the level has.
        players: usize,
    },
    /// The player a record names has an era byte above 4.
    #[error("{record} belongs to player {player}: {source}")]
    PlayerEra {
        /// The record.
        record: Record,
        /// The player it names.
        player: Player,
        /// The era byte.
        source: Unknown,
    },
    /// No object type answers to what the record names.
    #[error("{record} names a thing that has no object type")]
    NoType {
        /// The record.
        record: Record,
    },
    /// The type the record makes has no model to take a box from.
    #[error("{record} makes object type {}, which has no model", number.get())]
    NoModel {
        /// The record.
        record: Record,
        /// The type.
        number: TypeNumber,
    },
    /// A terrain sprite's type is 49 or above 122, which have no model.
    #[error("{record} has sprite type {sprite_type}, which has no model")]
    SpriteType {
        /// The record.
        record: Record,
        /// The type.
        sprite_type: u32,
    },
    /// A terrain sprite stands on a point the map does not have.
    #[error("{record} stands on map point ({x}, {z}), which is off the map")]
    SpritePoint {
        /// The record.
        record: Record,
        /// The point's x.
        x: u16,
        /// The point's z.
        z: u16,
    },
    /// A terrain sprite stands on a point that already has one. The original's placer
    /// leaves such a sprite where its record was made.
    #[error("{record} stands on map point ({x}, {z}), which already has a sprite")]
    SpriteTaken {
        /// The record.
        record: Record,
        /// The point's x.
        x: u8,
        /// The point's z.
        z: u8,
    },
    /// The model of a terrain sprite has no flat picture.
    #[error("{record} has model {}, which is no flat picture", number.get())]
    NoPicture {
        /// The record.
        record: Record,
        /// The model.
        number: TypeNumber,
    },
    /// A tank's part has a number past the end of its kind's table.
    #[error("{record}: {source}")]
    Part {
        /// The record.
        record: Record,
        /// What is wrong with the part.
        source: PartError,
    },
    /// A tank has more parts than the [`MAX_TANK_PARTS`] a tank takes, which leaves the
    /// rest loose.
    #[error("{record} has {parts} parts; a tank takes {MAX_TANK_PARTS}")]
    TankParts {
        /// The tank's record.
        record: Record,
        /// How many parts it counts.
        parts: usize,
    },
    /// The tanks count more parts than the level has records for.
    #[error("{record} counts parts past the last of the level's {parts}")]
    NoParts {
        /// The tank's record.
        record: Record,
        /// How many part records the level has.
        parts: usize,
    },
    /// The level makes more objects than the game has numbers for.
    #[error("{record} lists {count} entries; a part-o-matic's record has room for {MAX_ENTRIES}")]
    ListTooLong {
        /// The record.
        record: Record,
        /// The count of entries it gives.
        count: u8,
    },
    /// The world has no room for another object.
    #[error("{record} makes more than {} objects", ObjectNumber::MAX)]
    Full {
        /// The record that had no room.
        record: Record,
    },
}
