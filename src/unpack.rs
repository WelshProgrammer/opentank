//! `opentank unpack`: the game's files and the CD's audio tracks, from the player's disc image.

use std::path::{Path, PathBuf};

use indicatif::{ProgressBar, ProgressDrawTarget, ProgressStyle};
use tt_assets::{Progress, Unpacked};

/// The folder the files go in when none is named.
const DEFAULT_OUTPUT: &str = "data";

/// How the bar looks in a terminal.
const BAR: &str = "{msg} [{bar:40}] {bytes}/{total_bytes}";

/// `opentank unpack`'s arguments.
#[derive(Debug, clap::Args)]
pub struct Args {
    /// The CD image: an Alcohol 120% .mds descriptor with its .mdf beside it, or a .cue sheet
    /// with its .bin files.
    image: PathBuf,
    /// The folder to write the files to.
    #[arg(short, long, default_value = DEFAULT_OUTPUT)]
    output: PathBuf,
    #[command(flatten)]
    movies: crate::movies::Options,
}

/// Runs `opentank unpack`, then transcodes the movies.
///
/// # Errors
///
/// When the image cannot be read, a file cannot be written, or the movies cannot be
/// transcoded as asked.
pub fn run(args: &Args) -> Result<(), Box<dyn std::error::Error>> {
    let unpacked = tt_assets::unpack(&args.image, &args.output, &Bar::new())?;
    log_unpacked(&unpacked, &args.output);
    crate::movies::transcode(&args.output, &args.movies)
}

/// Says in the log what an unpack into `output` wrote, which release it is from and whether
/// the movies have their frame.
pub fn log_unpacked(unpacked: &Unpacked, output: &Path) {
    tracing::info!(
        files = unpacked.files.len(),
        audio_tracks = unpacked.tracks.len(),
        output = %output.display(),
        "the image is unpacked"
    );
    match unpacked.release {
        Some(release) => tracing::info!("the image is {}", release.name()),
        None => {
            tracing::warn!(
                "tankdata.bin is not from a release opentank knows; the game may not play from it"
            );
        }
    }
    if let Err(reason) = &unpacked.frame {
        tracing::warn!("no frame round the movies: {reason}");
    }
}

/// A terminal progress bar for an unpack.
pub struct Bar(ProgressBar);

impl Bar {
    /// A bar that shows once the unpack begins.
    pub fn new() -> Self {
        let bar = ProgressBar::hidden();
        if let Ok(style) = ProgressStyle::with_template(BAR) {
            bar.set_style(style.progress_chars("=> "));
        }
        bar.set_message("unpacking");
        Self(bar)
    }
}

impl Progress for Bar {
    fn begin(&self, bytes: u64) {
        self.0.set_length(bytes);
        self.0.set_draw_target(ProgressDrawTarget::stderr());
    }

    fn wrote(&self, _path: &str, bytes: u64) {
        self.0.inc(bytes);
    }

    fn end(&self) {
        self.0.finish_and_clear();
    }
}
