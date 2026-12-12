//! The game's cabinet as the CD's installer lays it out, and the two places a CD is read from.
//!
//! The 2000 pressing keeps the cabinet's header in a `.hdr` file beside its `.cab`. The 1999
//! pressing has no `.hdr` file: the `.cab` carries its header at its front.
//! [`GameCabinet::open`] reads either.

use std::fs::{self, File};
use std::io::{self, BufReader, Read, Seek, Write};
use std::path::{Path, PathBuf};

use tt_formats::Parse;

use crate::cabinet::{self, Cabinet, FileEntry};
use crate::disc::{self, SectorReader, Track};
use crate::iso9660::{self, Extent, Volume};

/// Why the game's cabinet could not be read.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum Error {
    /// The image's data track could not be read.
    #[error(transparent)]
    Disc(#[from] disc::Error),
    /// The data track's file system could not be read.
    #[error(transparent)]
    Volume(#[from] iso9660::Error),
    /// A file of a mounted CD could not be opened.
    #[error("{path}: {source}")]
    File {
        /// The file.
        path: PathBuf,
        /// What went wrong.
        source: io::Error,
    },
    /// The cabinet's header or one of its files could not be read.
    #[error(transparent)]
    Cabinet(#[from] cabinet::Error),
    /// The CD has no file at this path.
    #[error("the CD has no {0}")]
    Missing(&'static str),
    /// The cabinet's volume, at this path, carries no header and has no `.hdr` file beside it.
    #[error("{0} carries no header and has no .hdr file beside it")]
    NoHeader(&'static str),
}

/// A place the files of the CD are read from.
pub trait Source {
    /// An open file of the source.
    type File: Read + Seek;

    /// Opens the file at `path`, whose parts are separated by `/` and matched without regard
    /// to ASCII case, through a handle of its own. `None` when the source has no such file.
    ///
    /// # Errors
    ///
    /// When the file is there and cannot be opened.
    fn open(&self, path: &str) -> Result<Option<Self::File>, Error>;
}

/// The file system of an image's data track.
#[derive(Debug, Clone)]
pub struct DataTrack<'a> {
    track: &'a Track,
    volume: Volume,
}

impl<'a> DataTrack<'a> {
    /// Reads the directory tree of `track`.
    ///
    /// # Errors
    ///
    /// [`Error::Disc`] when the track is audio or cannot be opened and [`Error::Volume`] when
    /// it holds no readable ISO 9660 volume.
    pub fn read(track: &'a Track) -> Result<Self, Error> {
        let volume = Volume::read(&mut track.open_data()?)?;
        Ok(Self { track, volume })
    }

    /// The directory tree.
    #[must_use]
    pub fn volume(&self) -> &Volume {
        &self.volume
    }
}

impl Source for DataTrack<'_> {
    type File = Extent<SectorReader<File>>;

    fn open(&self, path: &str) -> Result<Option<Self::File>, Error> {
        let Some(entry) = self.volume.find(path).filter(|entry| !entry.is_directory()) else {
            return Ok(None);
        };
        Ok(Some(self.volume.open(self.track.open_data()?, entry)?))
    }
}

/// The CD mounted as a folder.
#[derive(Debug, Clone, Copy)]
pub struct Mounted<'a>(&'a Path);

impl<'a> Mounted<'a> {
    /// The CD whose root is `folder`.
    #[must_use]
    pub fn new(folder: &'a Path) -> Self {
        Self(folder)
    }
}

impl Source for Mounted<'_> {
    type File = BufReader<File>;

    fn open(&self, path: &str) -> Result<Option<Self::File>, Error> {
        let Some(found) = find_ignoring_case(self.0, path).filter(|found| found.is_file()) else {
            return Ok(None);
        };
        match File::open(&found) {
            Ok(file) => Ok(Some(BufReader::new(file))),
            Err(source) => Err(Error::File { path: found, source }),
        }
    }
}

/// The file or folder at `path` under `folder`, its parts separated by `/` and each matched
/// without regard to ASCII case when no name matches exactly.
fn find_ignoring_case(folder: &Path, path: &str) -> Option<PathBuf> {
    path.split('/').try_fold(folder.to_path_buf(), |at, part| {
        let exact = at.join(part);
        if exact.exists() {
            return Some(exact);
        }
        fs::read_dir(&at)
            .ok()?
            .filter_map(Result::ok)
            .find(|entry| {
                entry
                    .file_name()
                    .to_str()
                    .is_some_and(|name| name.eq_ignore_ascii_case(part))
            })
            .map(|entry| entry.path())
    })
}

/// The path on the CD of the volume of the game's cabinet, which holds its files' data.
pub const VOLUME_PATH: &str = "Install/data1.cab";

/// The path on the CD of the header of the game's cabinet where the header is a file of its
/// own.
pub const HEADER_PATH: &str = "Install/data1.hdr";

/// The game's cabinet on a [`Source`]: its header, parsed, and the way to its volume.
#[derive(Debug)]
pub struct GameCabinet<'a, S> {
    source: &'a S,
    cabinet: Cabinet,
}

impl<'a, S: Source> GameCabinet<'a, S> {
    /// Reads the cabinet's header from `source`: the `.hdr` file when the CD has one, or else
    /// the front of the volume.
    ///
    /// # Errors
    ///
    /// [`Error::Missing`] when the CD has no such volume, [`Error::NoHeader`] when neither
    /// place holds a header, [`Error::Cabinet`] when the header does not parse, and the rest
    /// when a file cannot be read.
    pub fn open(source: &'a S) -> Result<Self, Error> {
        let cabinet = Cabinet::parse(&Self::header(source)?)?;
        Ok(Self { source, cabinet })
    }

    /// Whether `source` holds the cabinet's volume and a header for it, in either pressing's
    /// layout. The header is not parsed.
    #[must_use]
    pub fn is_on(source: &S) -> bool {
        Self::header(source).is_ok()
    }

    /// The cabinet's file table, file groups and components.
    #[must_use]
    pub fn cabinet(&self) -> &Cabinet {
        &self.cabinet
    }

    /// Extracts `file`, an entry of [`Self::cabinet`], to `out` as [`Cabinet::extract`] does.
    /// Each call reads the volume through a handle of its own, so calls may run in parallel.
    ///
    /// # Errors
    ///
    /// As [`Cabinet::extract`], and when the volume cannot be opened.
    pub fn extract<W: Write>(&self, file: &FileEntry, out: &mut W) -> Result<(), Error> {
        let mut volume = Self::volume(self.source)?;
        Ok(self.cabinet.extract(&mut volume, file, out)?)
    }

    /// The bytes of the cabinet's header.
    fn header(source: &S) -> Result<Vec<u8>, Error> {
        let mut volume = Self::volume(source)?;
        if let Some(mut file) = source.open(HEADER_PATH)? {
            let mut header = Vec::new();
            file.read_to_end(&mut header).map_err(cabinet::Error::Io)?;
            return Ok(header);
        }
        cabinet::volume_header(&mut volume)?.ok_or(Error::NoHeader(VOLUME_PATH))
    }

    fn volume(source: &S) -> Result<S::File, Error> {
        source.open(VOLUME_PATH)?.ok_or(Error::Missing(VOLUME_PATH))
    }
}

#[cfg(test)]
mod tests;
