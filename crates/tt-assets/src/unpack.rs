//! The unpack: disc image in, the game's files and the audio tracks out.

use std::fs::{self, File};
use std::io::{self, BufReader, BufWriter, Read, Seek, Write};
use std::ops::Range;
use std::path::{Path, PathBuf};

use sha2::{Digest as _, Sha256};
use tt_disc::cabinet::{Cabinet, FileEntry};
use tt_disc::disc::{Disc, RAW_SECTOR_BYTES, Track};
use tt_disc::iso9660::{Entry, Volume};
use tt_disc::{bmp, pe};
use tt_formats::Parse;
use tt_formats::hash::Digest;
use tt_formats::parallel;

use crate::error::{Error, Result};
use crate::flac;
use crate::groups::InstallGroup;
use crate::release::Release;

/// The folder of the output the audio tracks go in.
pub const CD_FOLDER: &str = "cd";

const CABINET_HEADER: &str = "Install/data1.hdr";
const CABINET_VOLUME: &str = "Install/data1.cab";

/// What a component's destination starts with when it installs under the game's folder.
const INSTALL_FOLDER: &str = "<TARGETDIR>";

/// The file whose hash names the release.
const TANKDATA: &str = "data/tankdata.bin";

/// What a file is called while it is being written.
const PARTIAL_SUFFIX: &str = ".part";

/// The game's program, which the unpack does not write but takes the movies' frame from.
const PROGRAM: &str = "tanktics.exe";

/// The program's bitmap resource that frames some movies.
const FRAME_RESOURCE: u32 = 122;

/// Where the unpack writes the frame, relative to the output folder.
pub const FRAME_PATH: &str = "movies/frame.bmp";

/// Told how far an unpack has got. Files are written on several threads, so the calls to
/// [`Progress::wrote`] come from any of them and in no fixed order.
pub trait Progress: Sync {
    /// The unpack is about to read `bytes` bytes of files and audio in all.
    fn begin(&self, bytes: u64);
    /// The file at `path`, relative to the output folder, was written from `bytes` of them.
    fn wrote(&self, path: &str, bytes: u64);
    /// The unpack is over, whether or not it worked.
    fn end(&self);
}

/// A [`Progress`] that shows nothing.
#[derive(Debug, Clone, Copy, Default)]
pub struct NoProgress;

impl Progress for NoProgress {
    fn begin(&self, _bytes: u64) {}

    fn wrote(&self, _path: &str, _bytes: u64) {}

    fn end(&self) {}
}

/// One file an unpack wrote.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnpackedFile {
    /// The file's path relative to the output folder, with `/` between its parts.
    pub path: String,
    /// The file's length.
    pub bytes: u64,
    /// The SHA-256 of the file's contents.
    pub sha256: Digest,
}

/// What an unpack wrote.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unpacked {
    /// The release the files are from, or `None` when `tankdata.bin` is not a supported
    /// release's.
    pub release: Option<Release>,
    /// The game's files, in cabinet order.
    pub files: Vec<UnpackedFile>,
    /// The audio tracks as FLAC files, in disc order.
    pub tracks: Vec<UnpackedFile>,
    /// The frame round the framed movies, written to [`FRAME_PATH`], or why it was not.
    pub frame: std::result::Result<UnpackedFile, String>,
}

/// The path of audio track `number`'s FLAC file, relative to the output folder.
#[must_use]
pub fn track_path(number: u8) -> String {
    format!("{CD_FOLDER}/track{number:02}.flac")
}

/// Unpacks the CD image at `image`, an `.mds` descriptor or a `.cue` sheet, into the folder
/// `output`, which is created if need be. Files already there with the same names are replaced.
///
/// Only game data is written: the files of the groups in [`InstallGroup::UNPACKED`], without
/// the Windows programs. They go where the cabinet's components say the original installer
/// puts them: `tank.ini` and `usamap.txt` at the top, the rest under `data`. The disc's audio
/// tracks are written as 16-bit stereo FLAC files at 44,100 Hz under [`CD_FOLDER`], named by
/// track number. Files and tracks are written in parallel.
///
/// # Errors
///
/// [`Error::Disc`], [`Error::Volume`] or [`Error::Cabinet`] when the image cannot be read,
/// [`Error::NotTanktics`] when it is some other disc, [`Error::UnsafeName`] when the cabinet
/// names a file or a folder that is not a plain name, [`Error::Audio`] when a track cannot be
/// encoded and [`Error::Io`] when a file cannot be written. When several files fail, the error
/// is that of the first in cabinet order, then of the first track in disc order.
pub fn unpack(image: &Path, output: &Path, progress: &dyn Progress) -> Result<Unpacked> {
    let disc = Disc::open(image)?;
    let data_track = disc
        .data_track()
        .ok_or_else(|| Error::NotTanktics("it has no data track".into()))?;
    let mut data = data_track.open_data()?;
    let volume = Volume::read(&mut data)?;
    let find = |path: &str| {
        volume
            .find(path)
            .filter(|entry| !entry.is_directory())
            .ok_or_else(|| Error::NotTanktics(format!("it has no {path}")))
    };
    let header = volume.read_file(&mut data, find(CABINET_HEADER)?)?;
    let cabinet = Cabinet::parse(&header)?;
    let source = Source {
        volume: CabinetVolume::Image {
            data_track,
            volume: &volume,
            entry: find(CABINET_VOLUME)?,
        },
        cabinet: &cabinet,
    };
    unpack_from(&source, disc.audio_tracks(), output, progress)
}

/// Unpacks the game's files from `folder`, the root of a mounted Tanktics CD, into `output`,
/// as [`unpack`] does from an image. A file read cannot reach a CD's audio tracks, so no
/// music is written and [`Unpacked::tracks`] is empty.
///
/// # Errors
///
/// [`Error::NotTanktics`] when the folder does not hold the installer's cabinet
/// ([`is_mounted_cd`]), [`Error::Io`] when a file cannot be read or written, and the rest as
/// [`unpack`].
pub fn unpack_folder(folder: &Path, output: &Path, progress: &dyn Progress) -> Result<Unpacked> {
    let (header, volume) = cabinet_files(folder).ok_or_else(|| {
        Error::NotTanktics(format!(
            "{} has no {CABINET_HEADER} and {CABINET_VOLUME}",
            folder.display()
        ))
    })?;
    let header = fs::read(&header).map_err(|source| Error::Io { path: header, source })?;
    let cabinet = Cabinet::parse(&header)?;
    let source = Source {
        volume: CabinetVolume::File(&volume),
        cabinet: &cabinet,
    };
    unpack_from(&source, std::iter::empty(), output, progress)
}

/// Whether `folder` holds the installer's cabinet as the game's CD lays it out, its names
/// matched without regard to ASCII case: the test for a mounted Tanktics CD.
#[must_use]
pub fn is_mounted_cd(folder: &Path) -> bool {
    cabinet_files(folder).is_some()
}

/// The cabinet's header and volume under `folder`.
fn cabinet_files(folder: &Path) -> Option<(PathBuf, PathBuf)> {
    let file = |path: &str| find_ignoring_case(folder, path).filter(|found| found.is_file());
    Some((file(CABINET_HEADER)?, file(CABINET_VOLUME)?))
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
            .filter_map(std::result::Result::ok)
            .find(|entry| {
                entry
                    .file_name()
                    .to_str()
                    .is_some_and(|name| name.eq_ignore_ascii_case(part))
            })
            .map(|entry| entry.path())
    })
}

/// Writes the cabinet's files of `source` and the audio `tracks` under `output`, then the
/// frame, and names the release.
fn unpack_from<'a>(
    source: &Source<'a>,
    tracks: impl Iterator<Item = &'a Track>,
    output: &Path,
    progress: &dyn Progress,
) -> Result<Unpacked> {
    let files = wanted_files(source.cabinet)?;
    let file_count = files.len();
    let jobs: Vec<Job<'_>> = files
        .into_iter()
        .map(|(path, file)| Job::File { path, file })
        .chain(tracks.map(Job::Track))
        .collect();

    progress.begin(jobs.iter().map(Job::source_bytes).sum());
    let written = parallel::try_map(&jobs, |_, job| -> Result<UnpackedFile> {
        let written = job.run(source, output)?;
        progress.wrote(&written.path, job.source_bytes());
        Ok(written)
    });
    progress.end();
    let mut files = written.map_err(|(_, error)| error)?;
    let tracks = files.split_off(file_count);
    let frame = write_frame(source, output)?;
    let release = files
        .iter()
        .find(|file| file.path == TANKDATA)
        .and_then(|file| Release::identify(&file.sha256));
    Ok(Unpacked {
        release,
        files,
        tracks,
        frame,
    })
}

/// Extract the bitmap resource numbered [`FRAME_RESOURCE`] for framed movies to [`FRAME_PATH`] from a cabinet
///
/// # Errors
///
/// When the program cannot be extracted or the frame cannot be written.
fn write_frame(source: &Source<'_>, output: &Path) -> Result<std::result::Result<UnpackedFile, String>> {
    let cabinet = source.cabinet;
    let program = cabinet
        .group(InstallGroup::RootFiles.name())
        .map_or(&[][..], |group| cabinet.group_files(group))
        .iter()
        .find(|file| file.is_stored() && file.name().eq_ignore_ascii_case(PROGRAM));
    let Some(program) = program else {
        return Ok(Err(format!("the cabinet has no {PROGRAM}")));
    };
    let mut volume = source.volume.open()?;
    let mut bytes = Vec::new();
    cabinet.extract(&mut volume, program, &mut bytes)?;
    let bitmap = pe::resource(&bytes, pe::BITMAP, FRAME_RESOURCE)
        .map_err(|error| format!("{PROGRAM}: {error}"))
        .and_then(|dib| bmp::file_of_dib(dib).map_err(|error| format!("{PROGRAM}'s frame: {error}")));
    match bitmap {
        Ok(bitmap) => write_file(output, FRAME_PATH, |out| {
            out.write_all(&bitmap).map_err(WriteError::Io)
        })
        .map(Ok),
        Err(reason) => Ok(Err(reason)),
    }
}

/// Where the cabinet's files are read from.
struct Source<'a> {
    volume: CabinetVolume<'a>,
    cabinet: &'a Cabinet,
}

/// Where the cabinet's volume, the `.cab` its files are packed in, is read from.
enum CabinetVolume<'a> {
    /// A file in the data track of an image.
    Image {
        data_track: &'a Track,
        volume: &'a Volume,
        entry: Entry<'a>,
    },
    /// A file of a mounted CD.
    File(&'a Path),
}

/// A stream that can be read and moved about in.
trait ReadSeek: Read + Seek {}

impl<T: Read + Seek> ReadSeek for T {}

impl CabinetVolume<'_> {
    /// Opens the volume through a file handle of its own.
    fn open(&self) -> Result<Box<dyn ReadSeek + '_>> {
        match self {
            Self::Image {
                data_track,
                volume,
                entry,
            } => Ok(Box::new(volume.open(data_track.open_data()?, *entry)?)),
            Self::File(path) => match File::open(path) {
                Ok(file) => Ok(Box::new(BufReader::new(file))),
                Err(source) => Err(Error::Io {
                    path: path.to_path_buf(),
                    source,
                }),
            },
        }
    }
}

/// One file to write.
enum Job<'a> {
    /// A file of the cabinet, with its path relative to the output folder.
    File { path: String, file: &'a FileEntry },
    /// An audio track.
    Track(&'a Track),
}

impl Job<'_> {
    /// How many bytes the job reads: a file's unpacked length or a track's samples.
    fn source_bytes(&self) -> u64 {
        match self {
            Self::File { file, .. } => file.len(),
            Self::Track(track) => u64::from(track.sectors()) * RAW_SECTOR_BYTES as u64,
        }
    }

    /// Writes the job's file under `output`. Each job reads the image through a file handle
    /// of its own.
    fn run(&self, source: &Source<'_>, output: &Path) -> Result<UnpackedFile> {
        match self {
            Self::File { path, file } => {
                let mut volume = source.volume.open()?;
                write_file(output, path, |out| {
                    source
                        .cabinet
                        .extract(&mut volume, file, out)
                        .map_err(|error| match error {
                            tt_disc::cabinet::Error::Io(source) => WriteError::Io(source),
                            other => WriteError::Other(other.into()),
                        })
                })
            }
            Self::Track(track) => {
                let flac = flac::encode(track.open_audio()?).map_err(|source| Error::Audio {
                    track: track.number(),
                    source,
                })?;
                write_file(output, &track_path(track.number()), |out| {
                    out.write_all(&flac).map_err(WriteError::Io)
                })
            }
        }
    }
}

/// The cabinet's files the unpack writes, each with its path relative to the output folder, in
/// the order of the cabinet's file table. A file group installs where the first component that
/// names it says. Groups outside [`InstallGroup::UNPACKED`], groups of some other installer and
/// components that install outside the game's folder are left out.
fn wanted_files(cabinet: &Cabinet) -> Result<Vec<(String, &FileEntry)>> {
    let mut folders: Vec<(Range<usize>, InstallGroup, String)> = Vec::new();
    let mut seen: Vec<&str> = Vec::new();
    for component in cabinet.components() {
        let folder = install_folder(component.destination())?;
        for name in component.groups() {
            if seen.contains(&name.as_str()) {
                continue;
            }
            seen.push(name);
            let files = cabinet
                .group(name)
                .ok_or_else(|| Error::NotTanktics(format!("its cabinet has no file group \"{name}\"")))?
                .files();
            let group = InstallGroup::try_from(name.as_str()).ok();
            if let Some((group, folder)) = group.zip(folder.clone()) {
                folders.push((files, group, folder));
            }
        }
    }
    let mut wanted = Vec::new();
    for (index, file) in cabinet
        .files()
        .iter()
        .enumerate()
        .filter(|(_, file)| file.is_stored())
    {
        let Some((_, group, folder)) = folders.iter().find(|(files, ..)| files.contains(&index)) else {
            continue;
        };
        if group.take().is_none() {
            continue;
        }
        let (Some(file_name), true) = (plain_name(file.name()), file.directory().is_empty()) else {
            return Err(Error::UnsafeName(file.name().to_owned()));
        };
        if group.unpacks(file_name) {
            wanted.push((format!("{folder}{file_name}"), file));
        }
    }
    if wanted.is_empty() {
        return Err(Error::NotTanktics("its cabinet installs no files".into()));
    }
    Ok(wanted)
}

/// The folder a component's destination names under the game's folder, as a prefix for a file
/// name: empty or ending in `/`. `None` when the destination is somewhere else on the machine.
fn install_folder(destination: &str) -> Result<Option<String>> {
    let Some(rest) = destination.strip_prefix(INSTALL_FOLDER) else {
        return Ok(None);
    };
    if !rest.is_empty() && !rest.starts_with('\\') {
        return Err(Error::UnsafeName(destination.to_owned()));
    }
    let mut folder = String::new();
    for part in rest.split('\\').filter(|part| !part.is_empty()) {
        let part = plain_name(part).ok_or_else(|| Error::UnsafeName(destination.to_owned()))?;
        folder.push_str(part);
        folder.push('/');
    }
    Ok(Some(folder))
}

/// `name` if it is safe to create inside a folder on any system: one path component, no drive
/// or stream separators and no control characters.
fn plain_name(name: &str) -> Option<&str> {
    let reserved =
        |c: char| c.is_control() || matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|');
    let plain =
        !name.is_empty() && !name.contains(reserved) && name != "." && name != ".." && !name.ends_with('.');
    plain.then_some(name)
}

enum WriteError {
    Io(io::Error),
    Other(Error),
}

impl From<io::Error> for WriteError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

/// Writes the file at `path` under `output` with what `fill` puts in it. The file takes its name
/// only once it is whole.
fn write_file(
    output: &Path,
    path: &str,
    fill: impl FnOnce(&mut Hashed<BufWriter<File>>) -> Result<(), WriteError>,
) -> Result<UnpackedFile> {
    let target = path
        .split('/')
        .fold(output.to_owned(), |folder, part| folder.join(part));
    let partial = PathBuf::from(format!("{}{PARTIAL_SUFFIX}", target.display()));
    let io_error = |at: &Path| {
        let at = at.to_owned();
        move |source| Error::Io { path: at, source }
    };
    let folder = target.parent().unwrap_or(output);
    fs::create_dir_all(folder).map_err(io_error(folder))?;
    let mut out = Hashed {
        inner: BufWriter::new(File::create(&partial).map_err(io_error(&partial))?),
        hash: Sha256::new(),
        bytes: 0,
    };
    let filled = fill(&mut out).and_then(|()| out.inner.flush().map_err(WriteError::Io));
    if let Err(error) = filled {
        drop(out);
        let _ = fs::remove_file(&partial);
        return Err(match error {
            WriteError::Io(source) => Error::Io { path: target, source },
            WriteError::Other(error) => error,
        });
    }
    let Hashed { inner, hash, bytes } = out;
    drop(inner);
    fs::rename(&partial, &target).map_err(io_error(&target))?;
    Ok(UnpackedFile {
        path: path.to_owned(),
        bytes,
        sha256: hash.finalize().into(),
    })
}

/// A writer that hashes and counts what passes through it.
struct Hashed<W> {
    inner: W,
    hash: Sha256,
    bytes: u64,
}

impl<W: Write> Write for Hashed<W> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        let written = self.inner.write(bytes)?;
        self.hash.update(&bytes[..written]);
        self.bytes += written as u64;
        Ok(written)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.inner.flush()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_plain_names_pass() {
        for name in ["tankdata.bin", "hstable", "tank sm logo.bmp"] {
            assert_eq!(plain_name(name), Some(name));
        }
        for name in [
            "",
            ".",
            "..",
            "a/b",
            "..\\evil",
            "c:evil",
            "evil.",
            "new\nline",
            "what?",
        ] {
            assert_eq!(plain_name(name), None, "{name:?}");
        }
    }

    #[test]
    fn destinations_under_the_game_folder_become_relative_folders() {
        let folder = |destination| install_folder(destination).unwrap();
        assert_eq!(folder("<TARGETDIR>").as_deref(), Some(""));
        assert_eq!(folder("<TARGETDIR>\\data").as_deref(), Some("data/"));
        assert_eq!(
            folder("<TARGETDIR>\\data\\movies\\").as_deref(),
            Some("data/movies/")
        );
        assert_eq!(folder("<WINSYSDIR>\\drivers"), None);
        assert_eq!(folder("C:\\somewhere"), None);
        for destination in [
            "<TARGETDIR>\\..\\up",
            "<TARGETDIR>\\a/b",
            "<TARGETDIR>\\c:d",
            "<TARGETDIR>x",
        ] {
            let result = install_folder(destination);
            assert!(
                matches!(result, Err(Error::UnsafeName(_))),
                "{destination}: {result:?}"
            );
        }
    }

    #[test]
    fn tracks_are_named_by_number() {
        assert_eq!(track_path(2), "cd/track02.flac");
        assert_eq!(track_path(12), "cd/track12.flac");
    }
}
