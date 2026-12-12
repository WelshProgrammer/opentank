//! What opentank keeps in the game's folder in a save of its own where the original keeps a
//! file of another layout: the campaign saves and the high scores.

use tt_formats::envelope::{Refused, Save};
use tt_formats::report::{self, Scope};

use crate::FrontEnd;

/// A value kept in a save of opentank's that the original keeps in a file of its own layout.
pub(crate) trait Imported: Save {
    /// The value of `bytes`, a file in the original's layout.
    ///
    /// # Errors
    ///
    /// Why the file is not one the original could have written.
    fn from_original(bytes: &[u8]) -> Result<Self, String>;
}

/// The number the first file set aside takes.
const FIRST_ASIDE: u32 = 1;

/// The name file `name` takes when it is set aside as number `number`: `bad_N_` before its
/// own name, in the same folder.
fn aside_name(name: &str, number: u32) -> String {
    let (folder, file) = name.split_at(name.rfind('\\').map_or(0, |at| at + 1));
    format!("{folder}bad_{number}_{file}")
}

impl FrontEnd<'_> {
    /// The value kept in file `own`, opentank's save. With no such file the original's,
    /// `original`, is imported: the value is written out as `own`, and `original` is left as
    /// it is. Neither file, or an original's that is not imported, gives nothing. A file
    /// `own` that is refused is set aside ([`FrontEnd::set_aside`]) and the read goes on
    /// as with none, so the next write makes a new one and the player's results are kept
    /// again without a look at the log. An import and a file set aside are logged, and a
    /// file that is not imported or cannot be set aside is warned of once a screen.
    ///
    /// # Errors
    ///
    /// [`Refused`] when `own` does not open as a save of the value's kind and cannot be set
    /// aside. The file is then still there and is not to be written over.
    pub(crate) fn read_kept<T: Imported>(&mut self, own: &str, original: &str) -> Result<Option<T>, Refused> {
        let first = || report::first(Scope::Screen, file!(), line!(), &own);
        if let Some(bytes) = self.storage.read(own) {
            let value = T::KIND.open(&bytes).and_then(|opened| {
                tracing::debug!(file = own, "the save was written by opentank {}", opened.engine);
                T::of(&opened)
            });
            let refused = match value {
                Ok(value) => return Ok(Some(value)),
                Err(refused) => refused,
            };
            let Some(aside) = self.set_aside(own) else {
                if first() {
                    tracing::warn!(file = own, "the save is not loaded: {refused}");
                }
                return Err(refused);
            };
            tracing::warn!(
                file = own,
                "the save is not loaded and is kept as {aside}: {refused}"
            );
        }
        let Some(bytes) = self.storage.read(original) else {
            return Ok(None);
        };
        match T::from_original(&bytes) {
            Ok(value) => {
                tracing::info!(file = original, "the original game's file is imported as {own}");
                self.write_kept(own, &value);
                Ok(Some(value))
            }
            Err(why) => {
                if first() {
                    tracing::warn!(file = original, "the original game's file is not imported: {why}");
                }
                Ok(None)
            }
        }
    }

    /// Moves file `name` out of the way, to the first name [`aside_name`] gives that no file
    /// has: `bad_1_` before its name, or `bad_2_` when that is taken, and so on. The name it
    /// took, or none when it cannot be moved.
    fn set_aside(&mut self, name: &str) -> Option<String> {
        let aside = (FIRST_ASIDE..=u32::MAX)
            .map(|number| aside_name(name, number))
            .find(|aside| !self.storage.holds(aside))?;
        self.storage.rename(name, &aside).then_some(aside)
    }

    /// Writes `value` as the whole of file `own`, a save of its kind.
    pub(crate) fn write_kept<T: Save>(&mut self, own: &str, value: &T) {
        match value.seal([]) {
            Ok(bytes) => self.storage.write(own, &bytes),
            Err(error) => tracing::warn!(file = own, "the save is not written: {error}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_set_aside_keeps_its_folder_and_takes_its_number() {
        assert_eq!(aside_name("SAVES\\SCORES.SAV", 1), "SAVES\\bad_1_SCORES.SAV");
        assert_eq!(aside_name("SAVES\\SLOT5.SAV", 12), "SAVES\\bad_12_SLOT5.SAV");
        assert_eq!(aside_name("a\\b\\c.sav", 2), "a\\b\\bad_2_c.sav");
        assert_eq!(aside_name("usamap.txt", 3), "bad_3_usamap.txt");
    }
}
