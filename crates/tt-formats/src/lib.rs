//! Readers for the data file formats on the Tanktics CD.
//!
//! Every parser takes bytes or a reader the caller supplies and returns plain Rust types. No
//! parser panics on malformed input or allocates more than its input can justify.
//!
//! No game data ships with this crate; players supply their own copy.

#![forbid(unsafe_code)]

pub mod bytes;
pub mod clock;
pub mod dots;
pub mod envelope;
pub mod era;
pub mod fixed;
pub mod font;
pub mod frames;
pub mod frontend;
pub mod hash;
pub mod iff;
pub mod image;
pub mod kali;
pub mod level;
mod lines;
pub mod liquid;
pub mod markers;
pub mod model;
pub mod objects;
pub mod palette;
pub mod panel;
pub mod parallel;
pub mod parse;
pub mod pickup;
pub mod pictures;
pub mod player;
pub mod raw;
pub mod record;
pub mod report;
pub mod shade;
pub mod sound;
#[cfg(any(test, feature = "test-support"))]
pub mod testutil;
pub mod text;
pub mod texture;
pub mod tiles;
pub mod trig;
pub mod waves;

pub use bytes::{Truncated, WrongSize};
pub use fixed::Fixed;
pub use hash::StableHash;
pub use parse::Parse;
