//! What the first run asks and what it does with each answer. Nothing here shows anything:
//! the console and the windowed fronts put the questions to the player.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use super::search::{Source, is_image};

/// The most places found that are offered as answers; any more wait for a later run.
pub const MOST_OFFERED: usize = 4;

/// The data files an image's descriptor names, by extension, each with the descriptor's
/// extension: an `.mdf` has an `.mds` beside it and a `.bin` a `.cue`.
const COMPANIONS: [(&str, &str); 2] = [("mdf", "mds"), ("bin", "cue")];

/// How the first run is shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Front {
    /// Prompts on standard output, answers from standard input.
    Console,
    /// Message boxes, a file dialog and a progress window.
    Windowed,
}

impl Front {
    /// The console when standard input and output are both a terminal, else the windows.
    pub fn of(terminal_in: bool, terminal_out: bool) -> Self {
        if terminal_in && terminal_out {
            Self::Console
        } else {
            Self::Windowed
        }
    }
}

/// A question with the answers the player may give, in the order they are offered. The
/// last answer is the one given when the player closes the question without answering.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Question<A> {
    /// What the player is told and asked.
    pub text: String,
    /// Each answer's label and what it means.
    pub answers: Vec<(String, A)>,
}

impl<A: Clone> Question<A> {
    /// The answer given when the question is closed without one.
    pub fn dismissed(&self) -> Option<A> {
        self.answers.last().map(|(_, answer)| answer.clone())
    }
}

/// An answer to a question about where the game is set up from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Answer {
    /// Set the game up from this place.
    Use(Source),
    /// Set the game up from the mounted CD in this folder, without its music.
    UseWithoutMusic(PathBuf),
    /// Let the player choose an image.
    Choose,
    /// Leave without setting anything up.
    Quit,
}

/// What the first run does next.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Next {
    /// Ask this.
    Ask(Question<Answer>),
    /// Have the player choose an image.
    Choose,
    /// Set the game up from this place.
    Unpack(Source),
    /// Leave.
    Quit,
}

/// An answer to the question asked when no ffmpeg is found in the windowed front.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Movies {
    /// Download ffmpeg, as `--download-ffmpeg` does.
    Download,
    /// Leave the movies as they are.
    Skip,
}

/// The step of the set-up a progress window shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stage {
    /// Unpacking the image or the CD.
    Unpacking,
    /// Downloading ffmpeg.
    Downloading,
    /// Transcoding the movies.
    Transcoding,
}

impl Stage {
    /// What the stage is called in a progress window's title.
    pub fn name(self) -> &'static str {
        match self {
            Self::Unpacking => "unpacking the game",
            Self::Downloading => "downloading ffmpeg",
            Self::Transcoding => "transcoding the movies",
        }
    }
}

/// A whole in percent.
const PERCENT: u128 = 100;

/// A progress window's title: the stage and how far it has got, in whole percent, from
/// `done` of `total`. A total of 0 is no progress yet.
pub fn progress_title(stage: Stage, done: u64, total: u64) -> String {
    let percent = (u128::from(done.min(total)) * PERCENT)
        .checked_div(u128::from(total))
        .unwrap_or(0);
    format!("opentank set-up: {} {percent}%", stage.name())
}

/// The question asked in the windowed front when no ffmpeg is found.
pub fn movies_question() -> Question<Movies> {
    Question {
        text: "opentank needs ffmpeg to transcode the game's movies, and found none on this \
               computer. It can download a build of ffmpeg into the game's folder. Without one \
               the game goes straight past each movie, and `opentank movies` can transcode them \
               later."
            .to_owned(),
        answers: vec![
            ("Download ffmpeg".to_owned(), Movies::Download),
            ("Skip the movies".to_owned(), Movies::Skip),
        ],
    }
}

/// The answer `line` picks by its number, from 1, or `None` when it is no answer's number.
pub fn numbered<A: Clone>(question: &Question<A>, line: &str) -> Option<A> {
    let number: usize = line.trim().parse().ok()?;
    let (_, answer) = question.answers.get(number.checked_sub(1)?)?;
    Some(answer.clone())
}

/// The path typed in `line`, without the quotes a pasted path may have round it. `None`
/// when nothing was typed.
pub fn typed_path(line: &str) -> Option<PathBuf> {
    let line = line.trim();
    let unquoted = ['"', '\'']
        .iter()
        .find_map(|quote| line.strip_prefix(*quote)?.strip_suffix(*quote))
        .unwrap_or(line);
    (!unquoted.is_empty()).then(|| PathBuf::from(unquoted))
}

/// The first question, about the places `found` and setting the game up in `target`.
pub fn first_question(found: &[Source], target: &Path) -> Question<Answer> {
    let mut text = String::from("opentank has no unpacked game yet. ");
    let mut answers = Vec::new();
    if found.is_empty() {
        text.push_str(
            "To set one up it needs an image of the Tanktics CD: an .mds with its .mdf, or a .cue \
             with its .bin files. There was none in the folder opentank started in, beside the \
             program or on a CD drive.",
        );
    } else {
        let _ = writeln!(text, "It can set one up in {} from:", target.display());
        for source in found.iter().take(MOST_OFFERED) {
            let _ = write!(text, "\n  {}", describe(source));
            answers.push((label(source, found), Answer::Use(source.clone())));
        }
    }
    answers.push(("Choose an image".to_owned(), Answer::Choose));
    answers.push(("Quit".to_owned(), Answer::Quit));
    Question { text, answers }
}

/// What the first run does with `answer`, setting the game up in `target`.
pub fn after(answer: Answer, target: &Path) -> Next {
    match answer {
        Answer::Use(Source::Disc(disc)) => Next::Ask(disc_question(&disc, target)),
        Answer::Use(image @ Source::Image(_)) => Next::Unpack(image),
        Answer::UseWithoutMusic(disc) => Next::Unpack(Source::Disc(disc)),
        Answer::Choose => Next::Choose,
        Answer::Quit => Next::Quit,
    }
}

/// What the first run does with `path`, chosen by the player: an image is unpacked, and a
/// mounted CD leads to the question about its music.
///
/// # Errors
///
/// What to tell the player when `path` is neither.
pub fn chosen(path: &Path, target: &Path) -> Result<Next, String> {
    match source_of(path)? {
        Source::Disc(disc) => Ok(Next::Ask(disc_question(&disc, target))),
        image @ Source::Image(_) => Ok(Next::Unpack(image)),
    }
}

/// The place `path` names: an image by its `.mds` or `.cue`, or by an `.mdf` or a `.bin`
/// whose descriptor of the same name is beside it, or a folder that holds a mounted CD.
///
/// # Errors
///
/// What to tell the player when `path` is none of these.
pub fn source_of(path: &Path) -> Result<Source, String> {
    if path.is_dir() {
        return if tt_assets::is_mounted_cd(path) {
            Ok(Source::Disc(path.to_path_buf()))
        } else {
            Err(format!(
                "{} is a folder without the Tanktics CD's files. Choose the image's .mds or .cue.",
                path.display()
            ))
        };
    }
    if !path.is_file() {
        return Err(format!("{} is not there.", path.display()));
    }
    if is_image(path) {
        return Ok(Source::Image(path.to_path_buf()));
    }
    let extension = path.extension().and_then(|extension| extension.to_str());
    let descriptor = COMPANIONS
        .iter()
        .find(|(data, _)| extension.is_some_and(|extension| extension.eq_ignore_ascii_case(data)))
        .and_then(|(_, descriptor)| beside(path, descriptor));
    descriptor.map(Source::Image).ok_or_else(|| {
        format!(
            "{} is not an image opentank reads. Choose the image's .mds or .cue.",
            path.display()
        )
    })
}

/// The file beside `path` with its name and the extension `extension`, in any case.
fn beside(path: &Path, extension: &str) -> Option<PathBuf> {
    let stem = path.file_stem()?;
    let folder = path.parent()?;
    std::fs::read_dir(folder)
        .ok()?
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .find(|other| {
            other.is_file()
                && other.file_stem() == Some(stem)
                && other
                    .extension()
                    .and_then(|other| other.to_str())
                    .is_some_and(|other| other.eq_ignore_ascii_case(extension))
        })
}

/// The question about setting the game up from the mounted CD in `disc` without its music.
pub fn disc_question(disc: &Path, target: &Path) -> Question<Answer> {
    let text = format!(
        "The CD in {} holds the game's files and movies, but its music is on audio tracks that \
         opentank reads only from an image of the disc. Set the game up without the music? An \
         image adds it later, with:\n\n  opentank unpack <image> --output \"{}\"",
        disc.display(),
        target.display()
    );
    Question {
        text,
        answers: vec![
            (
                "Set up without music".to_owned(),
                Answer::UseWithoutMusic(disc.to_path_buf()),
            ),
            ("Choose an image".to_owned(), Answer::Choose),
            ("Quit".to_owned(), Answer::Quit),
        ],
    }
}

/// How `source` is listed in the first question.
fn describe(source: &Source) -> String {
    match source {
        Source::Image(image) => format!("the image {}", image.display()),
        Source::Disc(disc) => format!("the CD in {} (without its music)", disc.display()),
    }
}

/// The label of the answer that picks `source` out of `found`: the image's file name, or
/// the CD, named by its folder when several CDs were found.
fn label(source: &Source, found: &[Source]) -> String {
    let name = |path: &Path| {
        path.file_name().map_or_else(
            || path.display().to_string(),
            |name| name.to_string_lossy().into_owned(),
        )
    };
    match source {
        Source::Image(image) => format!("Use {}", name(image)),
        Source::Disc(disc) => {
            let discs = found
                .iter()
                .filter(|other| matches!(other, Source::Disc(_)))
                .count();
            if discs > 1 {
                format!("Use the CD in {}", name(disc))
            } else {
                "Use the CD".to_owned()
            }
        }
    }
}
