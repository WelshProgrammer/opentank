//! The unpack: disc image in, the game's files and the audio tracks out.

use std::fs::{self, File};
use std::io::{self, BufWriter, Write};
use std::ops::Range;
use std::path::{Path, PathBuf};

use sha2::{Digest as _, Sha256};
use tt_disc::cabinet::{Cabinet, FileEntry};
use tt_disc::disc::{Disc, RAW_SECTOR_BYTES, Track};
use tt_disc::installer::{self, DataTrack, GameCabinet, Mounted, Source};
use tt_disc::{bmp, pe};
use tt_formats::hash::{Digest, hex};
use tt_formats::parallel;

use crate::error::{Error, Result};
use crate::flac;
use crate::groups::InstallGroup;
use crate::release::{KnownFile, Release, known_file};

/// The folder of the output the audio tracks go in.
pub const CD_FOLDER: &str = "cd";

/// What a component's destination starts with when it installs under the game's folder.
const INSTALL_FOLDER: &str = "<TARGETDIR>";

/// What a file is called while it is being written.
const PARTIAL_SUFFIX: &str = ".part";

/// The game's program, which the unpack does not write but takes the movies' frame from. It
/// installs at the top of the game's folder, so this is its installed path too.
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
    /// The game's files, in the order of the cabinet's file table.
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
/// An image of either pressing of the retail CD gives the same files.
///
/// Only game data is written: the files of the groups in [`InstallGroup::UNPACKED`], without
/// the Windows programs, the readme and the two files of [`InstallGroup::LEFT_TO_ENGINE`].
/// They go where the cabinet's components and each file's own folder say the original
/// installer puts them: `usamap.txt` at the top, the rest under `data`. The disc's audio tracks
/// are written as 16-bit stereo FLAC files at 44,100 Hz under [`CD_FOLDER`], named by track
/// number. Files and tracks are written in parallel.
///
/// Every file is checked before it takes its name. The 2000 pressing's cabinet records the MD5
/// of each file. The 1999 pressing's records no checksum, so each of its files, and the
/// program the frame is cut from, has to be the retail release's ([`Release::files`]).
///
/// # Errors
///
/// [`Error::Disc`], [`Error::Volume`] or [`Error::Cabinet`] when the image cannot be read,
/// [`Error::NotTanktics`] when it is some other disc, [`Error::UnsafeName`] when a cabinet
/// names a file or a folder that is not a plain name, [`Error::Unchecked`] and
/// [`Error::Mismatch`] when a file with no checksum is not the retail release's,
/// [`Error::Audio`] when a track cannot be encoded and [`Error::Io`] when a file cannot be
/// written. When several files fail, the error is that of the first in the order of
/// [`Unpacked::files`], then of the first track in disc order.
pub fn unpack(image: &Path, output: &Path, progress: &dyn Progress) -> Result<Unpacked> {
    unpack_against(image, output, Release::Retail.files(), progress)
}

/// Unpacks as [`unpack`] does, with `known` in place of the retail release's files as what a
/// file with no checksum in its cabinet has to be.
///
/// # Errors
///
/// As [`unpack`].
pub fn unpack_against(
    image: &Path,
    output: &Path,
    known: &[KnownFile<'_>],
    progress: &dyn Progress,
) -> Result<Unpacked> {
    let disc = Disc::open(image)?;
    let data_track = disc
        .data_track()
        .ok_or_else(|| Error::NotTanktics("it has no data track".into()))?;
    let source = DataTrack::read(data_track)?;
    unpack_from(&source, disc.audio_tracks(), output, known, progress)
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
    unpack_folder_against(folder, output, Release::Retail.files(), progress)
}

/// Unpacks as [`unpack_folder`] does, with `known` in place of the retail release's files as
/// what a file with no checksum in its cabinet has to be.
///
/// # Errors
///
/// As [`unpack_folder`].
pub fn unpack_folder_against(
    folder: &Path,
    output: &Path,
    known: &[KnownFile<'_>],
    progress: &dyn Progress,
) -> Result<Unpacked> {
    unpack_from(&Mounted::new(folder), std::iter::empty(), output, known, progress)
}

/// Whether `folder` holds the game's cabinet as either pressing of the CD lays it out, its
/// names matched without regard to ASCII case: the test for a mounted Tanktics CD. The 2000
/// pressing has the cabinet's volume with its header in a file beside it, and the 1999
/// pressing a volume that carries its own header.
#[must_use]
pub fn is_mounted_cd(folder: &Path) -> bool {
    GameCabinet::is_on(&Mounted::new(folder))
}

/// Writes the game's files of `source` and the audio `tracks` under `output`, then the frame,
/// and names the release. A file with no checksum in the cabinet has to be one of `known`.
fn unpack_from<'a, S: Source + Sync>(
    source: &S,
    tracks: impl Iterator<Item = &'a Track>,
    output: &Path,
    known: &[KnownFile<'_>],
    progress: &dyn Progress,
) -> Result<Unpacked> {
    let game = GameCabinet::open(source)?;
    let files = game_files(game.cabinet(), known)?;
    let file_count = files.len();
    let jobs: Vec<Job<'_, '_, '_>> = files
        .into_iter()
        .map(Job::File)
        .chain(tracks.map(Job::Track))
        .collect();

    progress.begin(jobs.iter().map(Job::source_bytes).sum());
    let written = parallel::try_map(&jobs, |_, job| -> Result<UnpackedFile> {
        let written = job.run(&game, output)?;
        progress.wrote(&written.path, job.source_bytes());
        Ok(written)
    });
    progress.end();
    let mut files = written.map_err(|(_, error)| error)?;
    let tracks = files.split_off(file_count);
    let frame = write_frame(&game, output, known)?;
    let release = files
        .iter()
        .find(|file| file.path == Release::TANKDATA)
        .and_then(|file| Release::identify(&file.sha256));
    Ok(Unpacked {
        release,
        files,
        tracks,
        frame,
    })
}

/// Writes the bitmap resource numbered [`FRAME_RESOURCE`] of the game's program, which the
/// `game` cabinet holds, to [`FRAME_PATH`]. The inner result says why there is no frame. A
/// program with no checksum in the cabinet has to be the one of `known`.
///
/// # Errors
///
/// When the program cannot be extracted or is not the known one, or the frame cannot be
/// written.
fn write_frame<S: Source>(
    game: &GameCabinet<'_, S>,
    output: &Path,
    known: &[KnownFile<'_>],
) -> Result<std::result::Result<UnpackedFile, String>> {
    let cabinet = game.cabinet();
    let program = InstallGroup::WITH_PROGRAM
        .iter()
        .filter_map(|group| cabinet.group(group.name()))
        .flat_map(|group| cabinet.group_files(group))
        .find(|file| file.is_stored() && file.name().eq_ignore_ascii_case(PROGRAM));
    let Some(program) = program else {
        return Ok(Err(format!("the cabinet has no {PROGRAM}")));
    };
    let expected = expectation(program, PROGRAM, known)?;
    let mut bytes = Vec::new();
    game.extract(program, &mut bytes)?;
    check(
        PROGRAM,
        bytes.len() as u64,
        &Sha256::digest(&bytes).into(),
        expected,
    )?;
    let bitmap = pe::resource(&bytes, pe::BITMAP, FRAME_RESOURCE)
        .map_err(|error| format!("{PROGRAM}: {error}"))
        .and_then(|dib| bmp::file_of_dib(dib).map_err(|error| format!("{PROGRAM}'s frame: {error}")));
    match bitmap {
        Ok(bitmap) => write_file(output, FRAME_PATH, None, |out| {
            out.write_all(&bitmap).map_err(WriteError::Io)
        })
        .map(Ok),
        Err(reason) => Ok(Err(reason)),
    }
}

/// A file of the game's cabinet that the unpack writes.
struct Wanted<'cabinet, 'known> {
    /// Where the file goes, relative to the output folder.
    path: String,
    file: &'cabinet FileEntry,
    /// What the file has to be, when the cabinet records no checksum for it.
    expected: Option<&'known KnownFile<'known>>,
}

/// One file to write.
enum Job<'cabinet, 'known, 'track> {
    /// A file of the game's cabinet.
    File(Wanted<'cabinet, 'known>),
    /// An audio track.
    Track(&'track Track),
}

/// What the file `file` of a cabinet, installed at `path`, has to be: nothing more for one the
/// cabinet records a checksum for, which the extraction checks, and otherwise its entry in
/// `known`.
///
/// # Errors
///
/// [`Error::Unchecked`] for a file with no checksum that `known` does not list.
fn expectation<'known>(
    file: &FileEntry,
    path: &str,
    known: &'known [KnownFile<'known>],
) -> Result<Option<&'known KnownFile<'known>>> {
    if file.md5().is_some() {
        return Ok(None);
    }
    known_file(known, path)
        .map(Some)
        .ok_or_else(|| Error::Unchecked(path.to_owned()))
}

/// Checks that the file at `path`, `bytes` long with the hash `sha256`, is the `expected` one
/// when there is one.
///
/// # Errors
///
/// [`Error::Mismatch`] when it is some other file.
fn check(path: &str, bytes: u64, sha256: &Digest, expected: Option<&KnownFile<'_>>) -> Result<()> {
    if expected.is_none_or(|known| known.matches(bytes, sha256)) {
        return Ok(());
    }
    Err(Error::Mismatch {
        path: path.to_owned(),
        bytes,
        sha256: hex(sha256),
    })
}

impl Job<'_, '_, '_> {
    /// How many bytes the job reads: a file's unpacked length or a track's samples.
    fn source_bytes(&self) -> u64 {
        match self {
            Self::File(wanted) => wanted.file.len(),
            Self::Track(track) => u64::from(track.sectors()) * RAW_SECTOR_BYTES as u64,
        }
    }

    /// Writes the job's file under `output`, a file of the `game` cabinet or a track. Each job
    /// reads the image through a file handle of its own.
    fn run<S: Source>(&self, game: &GameCabinet<'_, S>, output: &Path) -> Result<UnpackedFile> {
        match self {
            Self::File(wanted) => write_file(output, &wanted.path, wanted.expected, |out| {
                game.extract(wanted.file, out).map_err(|error| match error {
                    installer::Error::Cabinet(tt_disc::cabinet::Error::Io(source)) => WriteError::Io(source),
                    other => WriteError::Other(other.into()),
                })
            }),
            Self::Track(track) => {
                let flac = flac::encode(track.open_audio()?).map_err(|source| Error::Audio {
                    track: track.number(),
                    source,
                })?;
                write_file(output, &track_path(track.number()), None, |out| {
                    out.write_all(&flac).map_err(WriteError::Io)
                })
            }
        }
    }
}

/// The files of the game's `cabinet` the unpack writes, in the order of its file table. A file
/// group installs where the first component that names it says, and each file goes in its own
/// folder under there. Groups outside [`InstallGroup::UNPACKED`], groups of some other
/// installer and components that install outside the game's folder are left out. A file with
/// no checksum in the cabinet has to be one of `known`.
fn game_files<'cabinet, 'known>(
    cabinet: &'cabinet Cabinet,
    known: &'known [KnownFile<'known>],
) -> Result<Vec<Wanted<'cabinet, 'known>>> {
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
        let (Some(file_name), Some(subfolder)) = (plain_name(file.name()), subfolder(file.directory()))
        else {
            let named = [file.directory(), file.name()];
            return Err(Error::UnsafeName(named.join("\\")));
        };
        if group.unpacks(file_name) {
            let path = format!("{folder}{subfolder}{file_name}");
            let expected = expectation(file, &path, known)?;
            wanted.push(Wanted { path, file, expected });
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
    subfolder(rest)
        .map(Some)
        .ok_or_else(|| Error::UnsafeName(destination.to_owned()))
}

/// The folder `directory` names, its parts separated by backslashes, as a prefix for a file
/// name: empty or ending in `/`. `None` when a part is not a plain name.
fn subfolder(directory: &str) -> Option<String> {
    let mut folder = String::new();
    for part in directory.split('\\').filter(|part| !part.is_empty()) {
        folder.push_str(plain_name(part)?);
        folder.push('/');
    }
    Some(folder)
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
/// only once it is whole and, when there is an `expected` file, is that one.
fn write_file(
    output: &Path,
    path: &str,
    expected: Option<&KnownFile<'_>>,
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
    let sha256 = hash.finalize().into();
    if let Err(error) = check(path, bytes, &sha256, expected) {
        let _ = fs::remove_file(&partial);
        return Err(error);
    }
    fs::rename(&partial, &target).map_err(io_error(&target))?;
    Ok(UnpackedFile {
        path: path.to_owned(),
        bytes,
        sha256,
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
