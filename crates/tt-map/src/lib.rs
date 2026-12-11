//! The map of a Tanktics level as `tanktics.exe` builds it when the level loads: a record for
//! each point of the height grid, the point's place on the screen, the shape of each square,
//! the ground each square is drawn with, the height of the ground under a position, and the
//! tilt of a box that rests on it.
//!
//! [`Map::load`] runs the game's passes in order from a level's terrain. Every pass reads only
//! the level and what earlier passes wrote: the game's map array and band table keep what the
//! level loaded before left in them, and here both start as zeros, which is what the game sees
//! in a fresh process.

#![forbid(unsafe_code)]

mod blend;
mod ground;
mod height;
mod map;
mod pixel;
mod project;
mod record;
mod shape;
#[cfg(test)]
mod testutil;
mod tilt;

pub use ground::is_plain;
pub use height::{GroundAt, HEIGHT_UNIT, Quadrant, Slope};
pub use map::Map;
pub use pixel::map_pixel;
pub use project::ScreenPoint;
pub use record::{PieceGround, PointRecord};
pub use shape::{NoShape, Rise};
pub use tilt::{GroundBox, STEEPEST_ENTRY, Tilt, slope, slope_angle};
