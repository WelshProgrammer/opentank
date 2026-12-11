//! Unpacks the Tanktics CD image into the files the engine plays from.
//!
//! The game's files are inside an InstallShield cabinet on the disc's data track, and its music
//! is the disc's audio tracks, so both come out of the one image. [`unpack`] writes them to a
//! folder laid out as the original installer lays out the game, with the audio tracks beside it.
//!
//! No game data ships with this crate; players supply their own copy.

#![forbid(unsafe_code)]

mod error;
pub mod ffmpeg;
pub mod flac;
mod groups;
mod release;
mod unpack;

pub use error::{Error, Result};
pub use groups::{InstallGroup, Take, UnknownGroup};
pub use release::Release;
pub use unpack::{
    CD_FOLDER, FRAME_PATH, NoProgress, Progress, Unpacked, UnpackedFile, is_mounted_cd, track_path, unpack,
    unpack_folder,
};
