//! The first run: with no unpacked game found and no `--data`, opentank offers to set the
//! game up from an image or a mounted CD into the player's own folder, then plays it.

mod console;
pub mod plan;
pub mod search;
mod stage;
#[cfg(test)]
mod tests;
mod windowed;

use std::error::Error;
use std::io::IsTerminal;
use std::path::{Path, PathBuf};

use crate::data::lookup::{self, System};
use crate::data::{DEFAULT_DATA, Data, DataArg};
use plan::{Answer, Front, Next, Question};
use search::Source;

/// How a first run puts its questions to the player and does the slow work. The decisions
/// are [`set_up`]'s; a front only shows them and reports back.
pub trait Asker {
    /// Puts `question` to the player and gives the answer, or the question's
    /// [`Question::dismissed`] answer when the player gives none.
    ///
    /// # Errors
    ///
    /// When the question cannot be shown or answered.
    fn ask(&mut self, question: &Question<Answer>) -> Result<Answer, Box<dyn Error>>;

    /// Has the player choose an image, or a mounted CD's folder where the front allows it.
    /// `None` when the player chose nothing.
    ///
    /// # Errors
    ///
    /// When there is no way to choose.
    fn choose(&mut self) -> Result<Option<PathBuf>, Box<dyn Error>>;

    /// Tells the player of a choice that cannot be used, before the first question comes
    /// again, or of the failure that ends the set-up.
    fn tell(&mut self, message: &str);

    /// Unpacks `source` into `output`, showing how far it has got.
    ///
    /// # Errors
    ///
    /// The unpack's.
    fn unpack(&mut self, source: &Source, output: &Path) -> Result<(), Box<dyn Error>>;

    /// Transcodes the movies unpacked into `output`, asking about ffmpeg when none is found.
    ///
    /// # Errors
    ///
    /// When ffmpeg cannot be run or downloaded as asked.
    fn movies(&mut self, output: &Path) -> Result<(), Box<dyn Error>>;
}

/// The game to play: the one `arg` names or the lookup finds, or else one set up now in the
/// player's own folder. `None` when the player left the set-up.
///
/// # Errors
///
/// When the set-up fails; the player has been told.
pub fn data_or_set_up(arg: &DataArg) -> Result<Option<Data>, Box<dyn Error>> {
    let not_found = match arg.locate() {
        Ok(data) => return Ok(Some(data)),
        Err(not_found) => not_found,
    };
    tracing::info!("{not_found}");
    let target = lookup::user_folder_here().unwrap_or_else(|| PathBuf::from(DEFAULT_DATA));
    let working = std::env::current_dir().ok();
    let executable = std::env::current_exe().ok();
    let found = search::search(
        &search::image_folders(working.as_deref(), executable.as_deref()),
        &search::mounts(System::THIS),
    );
    tracing::info!(found = found.len(), target = %target.display(), "offering to set the game up");
    let front = Front::of(std::io::stdin().is_terminal(), std::io::stdout().is_terminal());
    let set_up_done = match front {
        Front::Console => set_up(&mut console::Console, &found, &target)?,
        Front::Windowed => set_up(&mut windowed::Windowed::new()?, &found, &target)?,
    };
    Ok(set_up_done.then(|| Data::at(&target)))
}

/// Sets the game up in `target` from one of `found` or a place the player chooses, through
/// `asker`: unpacks it and transcodes its movies in a staging folder, then moves them into
/// `target`. `false` when the player left without setting anything up.
///
/// # Errors
///
/// When a question cannot be put, or the unpack, the transcode or the move fails, after
/// `asker` has told the player.
pub fn set_up(asker: &mut dyn Asker, found: &[Source], target: &Path) -> Result<bool, Box<dyn Error>> {
    let result = pick(asker, found, target).and_then(|source| {
        let Some(source) = source else {
            tracing::info!("the set-up was left");
            return Ok(false);
        };
        let staging = stage::staging(target);
        stage::empty(&staging)
            .map_err(|error| format!("{}: {error}", staging.display()).into())
            .and_then(|()| asker.unpack(&source, &staging))
            .and_then(|()| asker.movies(&staging))
            .and_then(|()| {
                stage::merge(&staging, target)
                    .map_err(|error| format!("moving the game into {}: {error}", target.display()).into())
            })
            .map(|()| true)
    });
    match &result {
        Ok(true) => tracing::info!(folder = %target.display(), "the game is set up"),
        Ok(false) => {}
        Err(error) => asker.tell(&format!("The game could not be set up: {error}")),
    }
    result
}

/// Asks until the player picks a place to set the game up from, or leaves.
fn pick(asker: &mut dyn Asker, found: &[Source], target: &Path) -> Result<Option<Source>, Box<dyn Error>> {
    let first = || Next::Ask(plan::first_question(found, target));
    let mut next = first();
    loop {
        next = match next {
            Next::Ask(question) => plan::after(asker.ask(&question)?, target),
            Next::Choose => match asker.choose()? {
                None => first(),
                Some(path) => plan::chosen(&path, target).unwrap_or_else(|message| {
                    asker.tell(&message);
                    first()
                }),
            },
            Next::Unpack(source) => return Ok(Some(source)),
            Next::Quit => return Ok(None),
        };
    }
}

/// Unpacks `source` into `output` as `opentank unpack` does, telling `progress` how far it
/// has got, and says in the log what was written.
///
/// # Errors
///
/// The unpack's.
pub fn unpack(
    source: &Source,
    output: &Path,
    progress: &dyn tt_assets::Progress,
) -> Result<(), Box<dyn Error>> {
    let unpacked = match source {
        Source::Image(image) => tt_assets::unpack(image, output, progress)?,
        Source::Disc(disc) => tt_assets::unpack_folder(disc, output, progress)?,
    };
    crate::unpack::log_unpacked(&unpacked, output);
    if let Source::Disc(_) = source {
        tracing::warn!("set up from a mounted CD, so there is no music until an image is unpacked");
    }
    Ok(())
}
