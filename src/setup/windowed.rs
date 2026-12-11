//! The first run without a terminal, as from a launcher: the system's message boxes for the
//! questions, its file dialog to choose an image, and a small window that shows the
//! progress. The game's font comes from the unpack, so the window says nothing in its
//! picture: the stage and the percentage go in its title and the picture is a plain bar.

use std::error::Error;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::time::Duration;

use tt_assets::ffmpeg::{self, Ffmpeg, Transcode};
use tt_platform::{Display, Event, FileFilter, Platform, Scaling};

use super::Asker;
use super::plan::{self, Answer, Movies, Question, Stage, progress_title};
use super::search::Source;

/// The name the program gives the desktop, as the game's window does.
const APP: &str = "opentank";

/// The title of every message box.
const TITLE: &str = "opentank";

/// The kinds of file the file dialog offers.
const FILTERS: [FileFilter<'static>; 2] = [
    FileFilter {
        name: "Tanktics CD image (.mds, .cue)",
        pattern: "mds;cue;MDS;CUE",
    },
    FileFilter {
        name: "All files",
        pattern: "*",
    },
];

/// The progress window's picture, in its own pixels.
pub const BAR_WIDTH: u32 = 320;
pub const BAR_HEIGHT: u32 = 24;

/// The border round the bar, in pixels.
const BAR_MARGIN: u32 = 4;

/// The progress window: twice the picture's size, in a window.
const BAR_DISPLAY: Display = Display {
    scale: 2,
    full_screen: false,
    scaling: Scaling::Integer,
};

/// The colours of the picture: round the bar, the part of the bar still to go, and the part
/// done.
const BACKGROUND: [u8; 3] = [32, 32, 32];
const TO_GO: [u8; 3] = [72, 72, 72];
const DONE: [u8; 3] = [208, 160, 48];

/// How often the progress window is drawn while the work goes on.
const FRAME: Duration = Duration::from_millis(50);

/// The steps of an ffmpeg download the progress window counts.
const DOWNLOAD_STEPS: u64 = 4;

/// What the process exits with when the player closes the progress window.
const STOPPED: i32 = 1;

/// How far some work has got, shared with the thread that does it.
#[derive(Debug, Default)]
struct Meter {
    done: AtomicU64,
    total: AtomicU64,
}

impl Meter {
    fn of(total: u64) -> Self {
        Self {
            done: AtomicU64::new(0),
            total: AtomicU64::new(total),
        }
    }

    fn add(&self, done: u64) {
        self.done.fetch_add(done, Ordering::Relaxed);
    }

    fn read(&self) -> (u64, u64) {
        (
            self.done.load(Ordering::Relaxed),
            self.total.load(Ordering::Relaxed),
        )
    }
}

impl tt_assets::Progress for Meter {
    fn begin(&self, bytes: u64) {
        self.total.store(bytes, Ordering::Relaxed);
    }

    fn wrote(&self, _path: &str, bytes: u64) {
        self.add(bytes);
    }

    fn end(&self) {}
}

/// The first run's front in windows.
#[derive(Debug)]
pub struct Windowed {
    platform: Platform,
}

impl Windowed {
    /// Starts SDL for the set-up's windows.
    ///
    /// # Errors
    ///
    /// SDL's error when no video driver starts.
    pub fn new() -> Result<Self, Box<dyn Error>> {
        Ok(Self {
            platform: Platform::init(APP)?,
        })
    }

    /// Puts `question` in a message box, and gives the dismissed answer when it is closed.
    fn ask_any<A: Clone>(&self, question: &Question<A>) -> Result<A, Box<dyn Error>> {
        let labels: Vec<&str> = question.answers.iter().map(|(label, _)| label.as_str()).collect();
        let pressed = self.platform.ask(TITLE, &question.text, &labels)?;
        pressed
            .and_then(|index| question.answers.get(index))
            .map(|(_, answer)| answer.clone())
            .or_else(|| question.dismissed())
            .ok_or_else(|| "a question with no answers".into())
    }

    /// Runs `work` on a thread of its own while a progress window shows how far `meter` has
    /// got at `stage`. Closing the window ends the process: what the set-up wrote is in the
    /// staging folder, which the next set-up empties.
    fn with_progress<T: Send>(
        &mut self,
        stage: Stage,
        meter: &Meter,
        work: impl FnOnce() -> T + Send,
    ) -> Result<T, Box<dyn Error>> {
        let mut window =
            self.platform
                .open_window(&progress_title(stage, 0, 0), BAR_WIDTH, BAR_HEIGHT, BAR_DISPLAY)?;
        crate::icon::set_on(&mut window);
        let platform = &mut self.platform;
        std::thread::scope(|scope| {
            let worker = scope.spawn(work);
            let mut shown = None;
            while !worker.is_finished() {
                while let Some(event) = platform.poll_event() {
                    if matches!(event, Event::Quit) {
                        tracing::warn!("the set-up was stopped; it starts again on the next run");
                        std::process::exit(STOPPED);
                    }
                }
                let (done, total) = meter.read();
                let title = progress_title(stage, done, total);
                if shown.as_ref() != Some(&title) {
                    window.set_title(&title)?;
                    shown = Some(title);
                }
                window.show_rgb(&bar_picture(done, total))?;
                platform.wait(FRAME);
            }
            worker
                .join()
                .map_err(|_| Box::<dyn Error>::from("the set-up's work stopped"))
        })
    }

    /// Downloads ffmpeg into `output` with a progress window.
    fn download(&mut self, output: &Path) -> Result<Ffmpeg, Box<dyn Error>> {
        let build = ffmpeg::this_build()?;
        let meter = Meter::of(DOWNLOAD_STEPS);
        let downloaded = self.with_progress(Stage::Downloading, &meter, || {
            ffmpeg::download(build, output, &mut |_| meter.add(1))
        })?;
        Ok(downloaded?)
    }

    /// Transcodes the movies unpacked into `output` with `found`, with a progress window.
    fn transcode(&mut self, found: &Ffmpeg, output: &Path) -> Result<(), Box<dyn Error>> {
        let movies = u64::try_from(ffmpeg::movies(output)?.len())?;
        let meter = Meter::of(movies);
        let failed = AtomicUsize::new(0);
        tracing::info!("transcoding the movies with {}", found.path().display());
        let transcoded = self.with_progress(Stage::Transcoding, &meter, || {
            ffmpeg::transcode_movies(found, output, false, &mut |name, step| match step {
                Transcode::Running => {}
                Transcode::Done | Transcode::Kept => meter.add(1),
                Transcode::Failed(error) => {
                    tracing::warn!("{name}: {error}");
                    failed.fetch_add(1, Ordering::Relaxed);
                    meter.add(1);
                }
            })
        })?;
        transcoded?;
        let failed = failed.into_inner();
        if failed > 0 {
            tracing::warn!("{failed} movies were not transcoded; the game goes straight past them");
        }
        Ok(())
    }
}

impl Asker for Windowed {
    fn ask(&mut self, question: &Question<Answer>) -> Result<Answer, Box<dyn Error>> {
        self.ask_any(question)
    }

    fn choose(&mut self) -> Result<Option<PathBuf>, Box<dyn Error>> {
        self.platform.choose_file(&FILTERS).map_err(|error| {
            format!(
                "no file dialog opens on this system ({error}). Run `opentank unpack <image>` from \
                 a terminal instead."
            )
            .into()
        })
    }

    fn tell(&mut self, message: &str) {
        tracing::warn!("{message}");
        if let Err(error) = self.platform.show_error(TITLE, message) {
            tracing::warn!("the message box does not open: {error}");
        }
    }

    fn unpack(&mut self, source: &Source, output: &Path) -> Result<(), Box<dyn Error>> {
        let meter = Meter::default();
        let unpacked = self.with_progress(Stage::Unpacking, &meter, || {
            super::unpack(source, output, &meter).map_err(|error| error.to_string())
        })?;
        Ok(unpacked?)
    }

    fn movies(&mut self, output: &Path) -> Result<(), Box<dyn Error>> {
        let found = Ffmpeg::on_path().or_else(|| Ffmpeg::at(&output.join(ffmpeg::PROGRAM)).ok());
        let found = match found {
            Some(found) => found,
            None => match self.ask_any(&plan::movies_question())? {
                Movies::Skip => {
                    tracing::warn!(
                        "no ffmpeg: the movies are not transcoded; the game goes straight past each"
                    );
                    return Ok(());
                }
                Movies::Download => match self.download(output) {
                    Ok(found) => found,
                    Err(error) => {
                        self.tell(&format!(
                            "ffmpeg could not be downloaded: {error}. The game goes straight past \
                             each movie, and `opentank movies` can transcode them later."
                        ));
                        return Ok(());
                    }
                },
            },
        };
        self.transcode(&found, output)
    }
}

/// The progress window's picture, three bytes of colour a pixel in rows from the top: a bar
/// filled from the left as far as `done` of `total`.
pub fn bar_picture(done: u64, total: u64) -> Vec<u8> {
    let inner = BAR_WIDTH - 2 * BAR_MARGIN;
    let filled = (u128::from(done.min(total)) * u128::from(inner))
        .checked_div(u128::from(total))
        .map_or(0, |filled| u32::try_from(filled).unwrap_or(inner));
    let mut picture = Vec::with_capacity((BAR_WIDTH * BAR_HEIGHT * 3) as usize);
    for y in 0..BAR_HEIGHT {
        for x in 0..BAR_WIDTH {
            let inside = (BAR_MARGIN..BAR_WIDTH - BAR_MARGIN).contains(&x)
                && (BAR_MARGIN..BAR_HEIGHT - BAR_MARGIN).contains(&y);
            let colour = match inside {
                false => BACKGROUND,
                true if x - BAR_MARGIN < filled => DONE,
                true => TO_GO,
            };
            picture.extend(colour);
        }
    }
    picture
}
