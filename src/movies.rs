//! `opentank movies`, also the last step of `opentank unpack`: the disc's movies transcoded by
//! an external `ffmpeg` into files the engine plays.

use std::error::Error;
use std::io::{BufRead, IsTerminal, Write};
use std::path::{Path, PathBuf};

use tt_assets::ffmpeg::{self, Ffmpeg, Step, Transcode};

use crate::data::DataArg;

/// What the player is told when no `ffmpeg` is found.
const NOT_FOUND: &str = "Transcoding videos failed: can't locate ffmpeg.\n\n\
    We were not able to locate `ffmpeg` on your system path, please provide the path to an \
    `ffmpeg` executable.\n\nLeave blank if none is installed.\n";

/// The questions asked when no `ffmpeg` is found.
const PATH_QUESTION: &str = "Path: ";
const DOWNLOAD_QUESTION: &str =
    "Would you like us to try and download ffmpeg for you and place it in the game's install path, Y/N? : ";

/// The warning when the movies are left as they are.
const SKIPPED: &str = "the movies are not transcoded; the game goes straight past each";

/// How the movies are transcoded, for `opentank unpack` and `opentank movies` alike. The
/// default is what neither option gives: ffmpeg found or asked for, and a transcode kept.
#[derive(Debug, Default, clap::Args)]
pub struct Options {
    /// The ffmpeg to transcode the movies with, in place of one on the system's path.
    #[arg(long, value_name = "PATH")]
    ffmpeg: Option<PathBuf>,
    /// Download a pinned static build of ffmpeg into the output folder when none is found.
    #[arg(long, conflicts_with = "no_movies")]
    download_ffmpeg: bool,
    /// Leave the movies as they are, so the game goes straight past each.
    #[arg(long, conflicts_with = "ffmpeg")]
    no_movies: bool,
    /// Transcode each movie again, even one transcoded already.
    #[arg(long)]
    force: bool,
}

/// `opentank movies`' arguments.
#[derive(Debug, clap::Args)]
pub struct Args {
    /// The folder `opentank unpack` wrote to. Without it the game is looked for where
    /// `opentank` looks for it.
    #[arg(short, long)]
    output: Option<PathBuf>,
    #[command(flatten)]
    options: Options,
}

/// Runs `opentank movies`.
///
/// # Errors
///
/// When no folder is named and no unpacked game is found, and as [`transcode`].
pub fn run(args: &Args) -> Result<(), Box<dyn Error>> {
    let output = match &args.output {
        Some(output) => output.clone(),
        None => DataArg::default().locate()?.folder(),
    };
    transcode(&output, &args.options)
}

/// Transcodes the movies of the game unpacked to `output` as `options` say. The `ffmpeg`
/// named is used, else one on the system's path or one downloaded to `output` before, else
/// one downloaded now when asked for. With none, a player at a terminal is asked for one;
/// without a terminal the movies are skipped with a warning.
///
/// # Errors
///
/// When the `ffmpeg` named does not run, a download fails, or the movies cannot be listed.
pub fn transcode(output: &Path, options: &Options) -> Result<(), Box<dyn Error>> {
    if options.no_movies {
        tracing::warn!("{SKIPPED}");
        return Ok(());
    }
    let found = match &options.ffmpeg {
        Some(path) => Some(Ffmpeg::at(path)?),
        None => Ffmpeg::on_path().or_else(|| Ffmpeg::at(&output.join(ffmpeg::PROGRAM)).ok()),
    };
    let found = match found {
        Some(found) => Some(found),
        None if options.download_ffmpeg => Some(download(output)?),
        None if std::io::stdin().is_terminal() => ask(output)?,
        None => None,
    };
    let Some(found) = found else {
        tracing::warn!("no ffmpeg: {SKIPPED}");
        return Ok(());
    };
    tracing::info!("transcoding the movies with {}", found.path().display());
    let terminal = std::io::stdout().is_terminal();
    println!("Transcoding videos:");
    let mut failed = 0_usize;
    ffmpeg::transcode_movies(&found, output, options.force, &mut |name, step| {
        let ending = match step {
            Transcode::Running => {
                if terminal {
                    print!("* {name} : Running...");
                    let _ = std::io::stdout().flush();
                }
                return;
            }
            Transcode::Done => "OK!",
            Transcode::Kept => "OK! (transcoded before)",
            Transcode::Failed(error) => {
                failed += 1;
                tracing::warn!("{name}: {error}");
                "FAILED"
            }
        };
        let start = if terminal { "\r\x1b[2K" } else { "" };
        println!("{start}* {name} : {ending}");
    })?;
    if failed > 0 {
        tracing::warn!("{failed} movies were not transcoded; the game goes straight past them");
    }
    Ok(())
}

/// Asks the player for an `ffmpeg`, then whether to download one. `None` when the player
/// wants neither or the terminal closes.
fn ask(output: &Path) -> Result<Option<Ffmpeg>, Box<dyn Error>> {
    println!("{NOT_FOUND}");
    loop {
        let Some(answer) = read_answer(PATH_QUESTION)? else {
            return Ok(None);
        };
        if answer.is_empty() {
            break;
        }
        match Ffmpeg::at(Path::new(&answer)) {
            Ok(found) => return Ok(Some(found)),
            Err(error) => println!("That ffmpeg does not run: {error}\n"),
        }
    }
    loop {
        let Some(answer) = read_answer(DOWNLOAD_QUESTION)? else {
            return Ok(None);
        };
        match answer.to_ascii_uppercase().as_str() {
            "Y" | "YES" => return download(output).map(Some),
            "N" | "NO" => return Ok(None),
            _ => {}
        }
    }
}

/// Prints `question` and reads a line, trimmed. `None` at the end of the input.
///
/// # Errors
///
/// When standard output cannot be written or standard input cannot be read.
pub fn read_answer(question: &str) -> std::io::Result<Option<String>> {
    print!("{question}");
    std::io::stdout().flush()?;
    let mut line = String::new();
    if std::io::stdin().lock().read_line(&mut line)? == 0 {
        println!();
        return Ok(None);
    }
    Ok(Some(line.trim().to_owned()))
}

/// Downloads the build pinned for this system into `output`, telling the player of each step.
fn download(output: &Path) -> Result<Ffmpeg, Box<dyn Error>> {
    let build = ffmpeg::this_build()?;
    std::fs::create_dir_all(output)?;
    let mut next = "Downloading";
    let downloaded = ffmpeg::download(build, output, &mut |step| match step {
        Step::Downloading(file) => println!("Downloading: {file}"),
        Step::Verified => {
            println!("Verifying checksums: OK!");
            next = "Unpacking archive";
        }
        Step::Unpacked => {
            println!("Unpacking archive: OK!");
            next = "Testing ffmpeg";
        }
        Step::Tested => println!("Testing ffmpeg: OK!"),
    });
    downloaded.map_err(|error| {
        let step = match error {
            ffmpeg::Error::Checksum { .. } => "Verifying checksums",
            _ => next,
        };
        println!("{step}: FAILED");
        error.into()
    })
}
