//! CD images: the track table, the data track as 2,048-byte sectors and the audio tracks as PCM.
//!
//! Two kinds of image are read: an Alcohol 120% MDS descriptor with its MDF beside it, and a cue
//! sheet with one BINARY file for the disc or one per track. Both give the same [`Disc`].
//!
//! A data track stored as raw 2,352-byte sectors is read by the mode in its first sector's header,
//! whatever mode the descriptor or the sheet names for it. The header is what a drive goes by.

mod cue;
mod mds;
mod sector;

use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
#[cfg(any(test, feature = "test-support"))]
use std::time::Duration;

pub use cue::{Cue, Error as CueError};
pub use mds::{Error as MdsError, Mds};
use sector::Layout;
pub use sector::{DATA_SECTOR_BYTES, RAW_SECTOR_BYTES, SectorReader};

/// Sectors in a second of playing time, and frames in a second of a cue sheet's times.
pub const FRAMES_PER_SECOND: u32 = 75;

/// Seconds in a minute of a cue sheet's times.
const SECONDS_PER_MINUTE: u32 = 60;

/// The numbers a track of a disc can have. Higher points of a table of contents describe the
/// lead-in.
const TRACK_NUMBERS: std::ops::RangeInclusive<u8> = 1..=99;

/// Sample rate of every audio track, in hertz.
pub const AUDIO_SAMPLE_RATE: u32 = 44_100;

/// Channels of every audio track, interleaved left then right.
pub const AUDIO_CHANNELS: u16 = 2;

/// Bits in a sample of an audio track. Samples are signed and little-endian.
pub const AUDIO_BITS_PER_SAMPLE: u16 = 16;

/// Bytes in a sample of an audio track.
pub const AUDIO_SAMPLE_BYTES: usize = 2;

/// Bytes in a frame of an audio track: a sample for the left channel and one for the right.
pub const AUDIO_FRAME_BYTES: usize = 2 * AUDIO_SAMPLE_BYTES;

/// Why a CD image could not be opened or read.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum Error {
    /// The operating system failed to read a file.
    #[error("cannot read {path}: {source}")]
    Io {
        /// The file.
        path: PathBuf,
        /// What went wrong.
        source: io::Error,
    },
    /// The path has an extension no reader here takes.
    #[error("cannot open {0}: expected an .mds descriptor or a .cue sheet")]
    UnknownImage(PathBuf),
    /// The MDS descriptor could not be understood.
    #[error("{path} is not a usable MDS descriptor: {source}")]
    Mds {
        /// The descriptor.
        path: PathBuf,
        /// What is wrong with it.
        source: MdsError,
    },
    /// The cue sheet could not be understood.
    #[error("cue sheet {path}: {source}")]
    Cue {
        /// The sheet.
        path: PathBuf,
        /// What is wrong with it.
        source: CueError,
    },
    /// The image is cut short, or stored in a form that is not read.
    #[error("{path} is not a usable CD image: {reason}")]
    Image {
        /// The descriptor, sheet or sector file at fault.
        path: PathBuf,
        /// What is wrong with it.
        reason: String,
    },
    /// Sectors of user data were asked of an audio track.
    #[error("track {0} is an audio track and holds no files")]
    NotData(u8),
    /// Samples were asked of a data track.
    #[error("track {0} is a data track and holds no audio")]
    NotAudio(u8),
}

/// Whether a track holds a file system or music.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TrackKind {
    /// Sectors of user data.
    Data,
    /// Red Book audio.
    Audio,
}

/// How an image file stores a data track's sectors.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stored {
    /// 2,352 bytes a sector, header and error correction included.
    Raw,
    /// 2,048 bytes a sector: the user data alone.
    Cooked,
}

impl Stored {
    fn sector_bytes(self) -> u64 {
        match self {
            Self::Raw => RAW_SECTOR_BYTES as u64,
            Self::Cooked => DATA_SECTOR_BYTES as u64,
        }
    }
}

/// One track of a disc and where an image file holds it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Track {
    number: u8,
    kind: TrackKind,
    start_lba: u32,
    sectors: u32,
    file: PathBuf,
    offset: u64,
    stored: Stored,
}

impl Track {
    /// The track's number on the disc, from 1.
    #[must_use]
    pub fn number(&self) -> u8 {
        self.number
    }

    /// Whether the track is data or audio.
    #[must_use]
    pub fn kind(&self) -> TrackKind {
        self.kind
    }

    /// The disc address of the track's first sector, after any pregap.
    #[must_use]
    pub fn start_lba(&self) -> u32 {
        self.start_lba
    }

    /// The track's length in sectors, without its pregap.
    #[must_use]
    pub fn sectors(&self) -> u32 {
        self.sectors
    }

    /// How long the track plays for at 75 sectors a second, for tests.
    #[cfg(any(test, feature = "test-support"))]
    #[must_use]
    pub fn duration(&self) -> Duration {
        const MILLISECONDS_PER_SECOND: u64 = 1_000;
        Duration::from_millis(
            u64::from(self.sectors) * MILLISECONDS_PER_SECOND / u64::from(FRAMES_PER_SECOND),
        )
    }

    /// Opens a data track as a stream of its 2,048-byte sectors' user data.
    ///
    /// # Errors
    ///
    /// [`Error::NotData`] for an audio track, [`Error::Io`] when the image file cannot be read,
    /// and [`Error::Image`] when a raw track's first sector has no Mode 1 or Mode 2 header.
    pub fn open_data(&self) -> Result<SectorReader<File>, Error> {
        if self.kind != TrackKind::Data {
            return Err(Error::NotData(self.number));
        }
        let mut file = self.open_file()?;
        let layout = match self.stored {
            Stored::Cooked => Layout::COOKED,
            Stored::Raw => {
                let mut first = [0; RAW_SECTOR_BYTES];
                file.seek(SeekFrom::Start(self.offset))
                    .and_then(|_| file.read_exact(&mut first))
                    .map_err(|source| self.io(source))?;
                Layout::of_raw_sector(&first).ok_or_else(|| Error::Image {
                    path: self.file.clone(),
                    reason: format!(
                        "the first sector of track {} has no Mode 1 or Mode 2 header",
                        self.number
                    ),
                })?
            }
        };
        Ok(SectorReader::new(
            file,
            layout,
            self.offset,
            u64::from(self.sectors),
        ))
    }

    /// Opens an audio track as a stream of signed 16-bit little-endian stereo samples at
    /// 44,100 Hz, 2,352 bytes to a sector.
    ///
    /// # Errors
    ///
    /// [`Error::NotAudio`] for a data track and [`Error::Io`] when the image file cannot be
    /// opened.
    pub fn open_audio(&self) -> Result<SectorReader<File>, Error> {
        if self.kind != TrackKind::Audio {
            return Err(Error::NotAudio(self.number));
        }
        let file = self.open_file()?;
        Ok(SectorReader::new(
            file,
            Layout::AUDIO,
            self.offset,
            u64::from(self.sectors),
        ))
    }

    fn open_file(&self) -> Result<File, Error> {
        File::open(&self.file).map_err(|source| self.io(source))
    }

    fn io(&self, source: io::Error) -> Error {
        Error::Io {
            path: self.file.clone(),
            source,
        }
    }
}

/// The tracks of a CD image.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Disc {
    tracks: Vec<Track>,
}

/// A kind of CD image: how the file a player points at lists the disc's tracks.
pub trait ImageFormat {
    /// The extension of the file that describes an image of this kind, in lower case.
    const EXTENSION: &'static str;

    /// Reads the track table from the descriptor or sheet at `path` and finds the files that
    /// hold the sectors.
    ///
    /// # Errors
    ///
    /// Any [`Error`] of opening an image.
    fn tracks(path: &Path) -> Result<Vec<Track>, Error>;
}

impl Disc {
    /// Opens an image by its `.mds` descriptor or its `.cue` sheet.
    ///
    /// # Errors
    ///
    /// [`Error::UnknownImage`] for any other extension, and whatever [`Disc::open_as`] fails
    /// with.
    pub fn open(path: impl AsRef<Path>) -> Result<Self, Error> {
        let path = path.as_ref();
        let extension = path.extension().and_then(|e| e.to_str()).unwrap_or_default();
        if extension.eq_ignore_ascii_case(Mds::EXTENSION) {
            Self::open_as::<Mds>(path)
        } else if extension.eq_ignore_ascii_case(Cue::EXTENSION) {
            Self::open_as::<Cue>(path)
        } else {
            Err(Error::UnknownImage(path.to_owned()))
        }
    }

    /// Opens an image of the kind `F`, whatever the file is called.
    ///
    /// # Errors
    ///
    /// Whatever [`ImageFormat::tracks`] fails with.
    pub fn open_as<F: ImageFormat>(path: impl AsRef<Path>) -> Result<Self, Error> {
        F::tracks(path.as_ref()).map(|tracks| Self { tracks })
    }

    /// Every track, in disc order.
    #[must_use]
    pub fn tracks(&self) -> &[Track] {
        &self.tracks
    }

    /// The first data track, which holds the disc's file system.
    #[must_use]
    pub fn data_track(&self) -> Option<&Track> {
        self.tracks.iter().find(|track| track.kind == TrackKind::Data)
    }

    /// The audio tracks, in disc order.
    pub fn audio_tracks(&self) -> impl Iterator<Item = &Track> {
        self.tracks.iter().filter(|track| track.kind == TrackKind::Audio)
    }
}

fn io_at(path: &Path, source: io::Error) -> Error {
    Error::Io {
        path: path.to_owned(),
        source,
    }
}

fn file_len(path: &Path) -> Result<u64, Error> {
    std::fs::metadata(path)
        .map(|meta| meta.len())
        .map_err(|source| io_at(path, source))
}

/// The file called `name` in the folder `sheet` is in, matching the name exactly if such a file
/// exists and ignoring ASCII case otherwise.
fn beside(sheet: &Path, name: &str) -> Option<PathBuf> {
    let folder = match sheet.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent,
        _ => Path::new("."),
    };
    let exact = folder.join(name);
    if exact.is_file() {
        return Some(exact);
    }
    std::fs::read_dir(folder)
        .ok()?
        .filter_map(Result::ok)
        .find(|entry| {
            entry
                .file_name()
                .to_str()
                .is_some_and(|found| found.eq_ignore_ascii_case(name))
        })
        .map(|entry| entry.path())
        .filter(|path| path.is_file())
}

#[cfg(test)]
mod tests;
