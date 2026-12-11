//! The error type of the unpack.

use std::io;
use std::path::PathBuf;

use tt_disc::{cabinet, disc, iso9660};

use crate::flac;

/// Why an image could not be unpacked.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum Error {
    /// The image could not be opened or a track could not be read.
    #[error(transparent)]
    Disc(#[from] disc::Error),
    /// The data track's file system could not be read.
    #[error("the data track: {0}")]
    Volume(#[from] iso9660::Error),
    /// The installer's cabinet could not be read.
    #[error("the installer's cabinet: {0}")]
    Cabinet(#[from] cabinet::Error),
    /// The image is a readable CD that does not hold the game.
    #[error("the image is not the Tanktics CD: {0}")]
    NotTanktics(String),
    /// The cabinet names a file or a folder that would be written outside the output folder.
    #[error("the cabinet names {0:?}, which does not stay inside the output folder")]
    UnsafeName(String),
    /// An audio track could not be encoded.
    #[error("audio track {track}: {source}")]
    Audio {
        /// The track's number.
        track: u8,
        /// What went wrong.
        source: flac::Error,
    },
    /// A file could not be written, or the image could not be read while writing it.
    #[error("{path}: {source}")]
    Io {
        /// The file being written, or the output folder.
        path: PathBuf,
        /// What went wrong.
        source: io::Error,
    },
}

/// Shorthand for results carrying this crate's [`Error`].
pub type Result<T, E = Error> = std::result::Result<T, E>;
