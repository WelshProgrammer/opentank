//! The state of a Tanktics level in play: the map, the objects on it and its liquids, built
//! from a level's water section and object arrays as the loader of `tanktics.exe` builds them
//! and stepped as the game steps them.
//!
//! A [`World`] holds no pictures and knows nothing of the screen. What draws it reads each
//! [`Object`]'s model number and its world matrix, each [`Sprite`]'s model number and
//! position, and each [`Pool`]'s pieces, texture frame and wave preset.

#![forbid(unsafe_code)]

pub mod animation;
pub mod armour;
mod array;
pub mod cheat_mode;
pub mod chrome;
mod create;
pub mod drawing;
pub mod drive;
pub mod effect;
pub mod faces;
pub mod hit;
pub mod liquid;
pub mod local;
mod machine;
pub mod magnet;
pub mod marker;
pub mod material;
mod object;
pub mod order;
pub mod script;
mod seen;
pub mod shade;
pub mod shake;
pub mod shot;
pub mod sound;
mod sprite;
mod tables;
#[cfg(any(test, feature = "test-support"))]
pub mod testutil;
pub mod weapon;
mod world;

pub use create::{Error, MAX_ENTRIES, MAX_TANK_PARTS, Record, Setting};
pub use liquid::{Corner, Liquids, Piece, Pool, Shape, WaveTable, Wet};
pub use machine::{ListBits, Machine, MachineBits, Sheep, SheepState};
pub use object::{
    Boulder, Bounds, BubbleHolder, Drop, Fire, Flags, GateBits, GateHolder, Glow, HitBits, Kind,
    MarkerColour, NO_OBJECT, Object, ObjectNumber, PartBits, PartMarks, Pickup, Reaches, Receiver,
    ReceiverPiece, Side, Soak, Switch, SwitchMode, TeamColour, TopBits, Transmitter, TurretHolder, TurretTop,
};
pub use sprite::{Sprite, SpriteBits};
pub use tables::{LevelTables, TablesError};
pub use tt_formats::player::Player;
pub use world::score::{Explosion, POP_UPS, PopUp};
pub use world::{
    CAMPAIGN_PLAYER, Dot, DotKind, FrameReport, HUMAN_PLAYER, Inputs, Instance, LOCAL_PLAYER, Name, Observed,
    PanelFrame, QuicksandShifts, Saved, Sim, Tables, Tally, Warning, World,
};
