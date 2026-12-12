//! The files the front end reads and writes in the game's folder.

/// The game's folder, which holds the save slots, the high scores and the key map.
/// A file is named as the original opens it, relative to the folder, with `\` between a
/// folder and what it holds: `SAVES\SAVE.000` to `SAVES\SAVE.009`, `data\hstable` and
/// `usamap.txt`. opentank's own files are the saves `SAVES\SLOT0.SAV` to `SAVES\SLOT9.SAV`
/// and the high scores `SAVES\SCORES.SAV`.
pub trait Storage: std::fmt::Debug {
    /// The bytes of the file `name`, or `None` when it cannot be read.
    fn read(&mut self, name: &str) -> Option<Vec<u8>>;

    /// Writes `bytes` as the whole of the file `name`. A file that cannot be written is
    /// left as it was.
    fn write(&mut self, name: &str, bytes: &[u8]);

    /// Whether the folder has a file `name`.
    fn holds(&mut self, name: &str) -> bool;

    /// Moves the file `name` to the name `to`. A file already at `to` is never replaced.
    /// `false` when the move cannot be made, which leaves `name` as it was.
    fn rename(&mut self, name: &str, to: &str) -> bool;
}
