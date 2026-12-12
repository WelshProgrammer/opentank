//! The error type of the unpack.

use std::io;
use std::path::PathBuf;

use tt_disc::{cabinet, disc, installer, iso9660};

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
    /// A file the cabinet records no checksum for is not one of the known release's, so
    /// nothing says what its contents should be.
    #[error(
        "{0} has no checksum in the cabinet and is not a file of the known release, so its contents cannot be checked"
    )]
    Unchecked(String),
    /// A file the cabinet records no checksum for differs from the known release's.
    #[error(
        "{path} ({bytes} bytes, SHA-256 {sha256}) matches neither a checksum, since the cabinet records \
         none, nor the known release: the image is damaged or holds a release that is not supported"
    )]
    Mismatch {
        /// The file's installed path.
        path: String,
        /// The length of what the cabinet gave.
        bytes: u64,
        /// The SHA-256 of what the cabinet gave, as lower-case hex.
        sha256: String,
    },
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

impl From<installer::Error> for Error {
    fn from(error: installer::Error) -> Self {
        match error {
            installer::Error::Disc(error) => Self::Disc(error),
            installer::Error::Volume(error) => Self::Volume(error),
            installer::Error::Cabinet(error) => Self::Cabinet(error),
            installer::Error::File { path, source } => Self::Io { path, source },
            installer::Error::Missing(path) => Self::NotTanktics(format!("it has no {path}")),
            other => Self::NotTanktics(other.to_string()),
        }
    }
}

/// Shorthand for results carrying this crate's [`Error`].
pub type Result<T, E = Error> = std::result::Result<T, E>;
