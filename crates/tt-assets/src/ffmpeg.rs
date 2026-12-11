//! The movies as the engine plays them: each of the disc's Indeo 5 movies transcoded once by
//! an external `ffmpeg` into Motion JPEG, with its sound copied as it is.
//!
//! The engine has no Indeo decoder. [`Ffmpeg`] finds or checks an `ffmpeg` to run,
//! [`download`] fetches a pinned static build when the player has none, and
//! [`transcode_movies`] writes every movie of an unpacked game to [`TRANSCODED`].

mod download;

use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

pub use download::{BUILDS, Build, Step, build_for, download, this_build};

/// Where the unpack puts the disc's movies, relative to the output folder.
pub const ORIGINALS: &str = "data/movies";

/// Where the transcoded movies go, relative to the output folder.
pub const TRANSCODED: &str = "movies";

/// The file name of an `ffmpeg` program on this system.
pub const PROGRAM: &str = if cfg!(windows) { "ffmpeg.exe" } else { "ffmpeg" };

/// The extension of a movie, original or transcoded.
const MOVIE_EXTENSION: &str = "avi";

/// What a transcode is called while `ffmpeg` writes it.
const PARTIAL_SUFFIX: &str = ".part";

/// The most of `ffmpeg`'s error output kept in an error.
const KEPT_OUTPUT: usize = 2_000;

/// Why `ffmpeg` could not be found, fetched or run.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum Error {
    /// The program could not be started.
    #[error("{path}: {source}")]
    Start {
        /// The program.
        path: PathBuf,
        /// What went wrong.
        source: std::io::Error,
    },
    /// The program ran and failed.
    #[error("{path} failed ({status}): {output}")]
    Failed {
        /// The program.
        path: PathBuf,
        /// How it ended.
        status: std::process::ExitStatus,
        /// The end of what it wrote to its error output.
        output: String,
    },
    /// No build is pinned for this system.
    #[error("no ffmpeg build is pinned for {0}")]
    NoBuild(String),
    /// A download failed.
    #[error("{url}: {reason}")]
    Download {
        /// What was fetched.
        url: String,
        /// What went wrong.
        reason: String,
    },
    /// A download did not have the size or the SHA-256 pinned for it.
    #[error("{file} has SHA-256 {actual} and {bytes} bytes; {expected} was pinned")]
    Checksum {
        /// The file fetched.
        file: String,
        /// The pinned hash.
        expected: String,
        /// The hash of what came.
        actual: String,
        /// The bytes that came.
        bytes: usize,
    },
    /// A file could not be read or written.
    #[error("{path}: {source}")]
    Io {
        /// The file.
        path: PathBuf,
        /// What went wrong.
        source: std::io::Error,
    },
}

/// An `ffmpeg` program that answered `-version`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ffmpeg {
    path: PathBuf,
}

impl Ffmpeg {
    /// The `ffmpeg` at `path`, once it has run with `-version`.
    ///
    /// # Errors
    ///
    /// [`Error::Start`] when it cannot be run and [`Error::Failed`] when it fails.
    pub fn at(path: &Path) -> Result<Self, Error> {
        let ffmpeg = Self {
            path: path.to_path_buf(),
        };
        ffmpeg.run(["-version"])?;
        Ok(ffmpeg)
    }

    /// The first `ffmpeg` on the system's path that answers `-version`.
    #[must_use]
    pub fn on_path() -> Option<Self> {
        let paths = std::env::var_os("PATH")?;
        std::env::split_paths(&paths)
            .map(|folder| folder.join(PROGRAM))
            .filter(|path| path.is_file())
            .find_map(|path| Self::at(&path).ok())
    }

    /// The program's path.
    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Transcodes the movie `from` into `to`: Motion JPEG at the original's size and frame
    /// rate at the best quality, with the first sound stream copied as it is. The file is
    /// written beside `to` and renamed once `ffmpeg` succeeds.
    ///
    /// # Errors
    ///
    /// When `ffmpeg` cannot be run or fails, or the file cannot be renamed.
    pub fn transcode(&self, from: &Path, to: &Path) -> Result<(), Error> {
        let mut partial = to.as_os_str().to_owned();
        partial.push(PARTIAL_SUFFIX);
        let partial = PathBuf::from(partial);
        let args: [&OsStr; 22] = [
            "-nostdin".as_ref(),
            "-hide_banner".as_ref(),
            "-loglevel".as_ref(),
            "error".as_ref(),
            "-y".as_ref(),
            "-i".as_ref(),
            from.as_os_str(),
            "-map".as_ref(),
            "0:v:0".as_ref(),
            "-map".as_ref(),
            "0:a:0?".as_ref(),
            "-c:v".as_ref(),
            "mjpeg".as_ref(),
            "-q:v".as_ref(),
            "2".as_ref(),
            "-pix_fmt".as_ref(),
            "yuvj420p".as_ref(),
            "-c:a".as_ref(),
            "copy".as_ref(),
            "-f".as_ref(),
            "avi".as_ref(),
            partial.as_os_str(),
        ];
        let ran = self.run(args);
        if ran.is_err() {
            let _ = std::fs::remove_file(&partial);
        }
        ran?;
        std::fs::rename(&partial, to).map_err(|source| Error::Io {
            path: to.to_path_buf(),
            source,
        })
    }

    fn run<I, S>(&self, args: I) -> Result<(), Error>
    where
        I: IntoIterator<Item = S>,
        S: AsRef<OsStr>,
    {
        let output = Command::new(&self.path)
            .args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .output()
            .map_err(|source| Error::Start {
                path: self.path.clone(),
                source,
            })?;
        if output.status.success() {
            return Ok(());
        }
        let text = String::from_utf8_lossy(&output.stderr);
        let start = text.len().saturating_sub(KEPT_OUTPUT);
        let start = (start..text.len())
            .find(|at| text.is_char_boundary(*at))
            .unwrap_or(text.len());
        Err(Error::Failed {
            path: self.path.clone(),
            status: output.status,
            output: text[start..].trim().to_owned(),
        })
    }
}

/// What happened to one movie in [`transcode_movies`].
#[derive(Debug)]
pub enum Transcode {
    /// The movie is being transcoded.
    Running,
    /// The movie was transcoded.
    Done,
    /// A transcode was there already and was kept.
    Kept,
    /// The transcode failed.
    Failed(Error),
}

/// The movies the unpack wrote under `output`, in order of name: the ones
/// [`transcode_movies`] transcodes.
///
/// # Errors
///
/// [`Error::Io`] when the movies cannot be listed.
pub fn movies(output: &Path) -> Result<Vec<PathBuf>, Error> {
    let originals = output.join(ORIGINALS);
    let mut movies: Vec<PathBuf> = std::fs::read_dir(&originals)
        .map_err(|source| Error::Io {
            path: originals.clone(),
            source,
        })?
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .filter(|path| {
            path.is_file()
                && path
                    .extension()
                    .is_some_and(|extension| extension == MOVIE_EXTENSION)
        })
        .collect();
    movies.sort();
    Ok(movies)
}

/// Transcodes every movie the unpack wrote under `output`, in order of name, to
/// [`TRANSCODED`] under the same name, telling `report` of each by name as it starts and as
/// it ends. A transcode already there is kept unless `force` is set.
///
/// # Errors
///
/// [`Error::Io`] when the movies cannot be listed or the folder cannot be made. A movie that
/// fails is reported and the rest go on.
pub fn transcode_movies(
    ffmpeg: &Ffmpeg,
    output: &Path,
    force: bool,
    report: &mut dyn FnMut(&str, Transcode),
) -> Result<(), Error> {
    let movies = movies(output)?;
    let folder = output.join(TRANSCODED);
    std::fs::create_dir_all(&folder).map_err(|source| Error::Io {
        path: folder.clone(),
        source,
    })?;
    for original in movies {
        let Some(file) = original.file_name() else {
            continue;
        };
        let name = Path::new(file).with_extension("");
        let name = name.to_string_lossy();
        let to = folder.join(file);
        if !force && to.is_file() {
            report(&name, Transcode::Kept);
            continue;
        }
        report(&name, Transcode::Running);
        match ffmpeg.transcode(&original, &to) {
            Ok(()) => report(&name, Transcode::Done),
            Err(error) => report(&name, Transcode::Failed(error)),
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;
