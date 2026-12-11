//! The folder a set-up writes to before the game moves into its own. The lookup takes any
//! folder holding the pack for a game, so a set-up that stops part way must leave none
//! where the game is looked for.

use std::ffi::OsString;
use std::io;
use std::path::{Path, PathBuf};

/// What the staging folder's name adds to the game folder's.
const STAGING_SUFFIX: &str = ".setup";

/// The staging folder for a set-up into `target`: beside it, so the game moves in by
/// renaming, with a name the lookup never tries.
pub fn staging(target: &Path) -> PathBuf {
    let mut name = target
        .file_name()
        .map_or_else(|| OsString::from("opentank"), OsString::from);
    name.push(STAGING_SUFFIX);
    target.with_file_name(name)
}

/// Makes `folder` empty, removing what an earlier set-up left in it.
///
/// # Errors
///
/// When it cannot be removed or made.
pub fn empty(folder: &Path) -> io::Result<()> {
    match std::fs::remove_dir_all(folder) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
        _ => {}
    }
    std::fs::create_dir_all(folder)
}

/// Moves everything in `from` into `to`, made if need be, and removes `from`. A folder
/// already in `to` gets the entries of its namesake, and a file already there is replaced,
/// so the player's settings and saves stay unless the set-up wrote one of the same name.
///
/// # Errors
///
/// When an entry cannot be moved, which may leave part of `from` moved.
pub fn merge(from: &Path, to: &Path) -> io::Result<()> {
    if !to.exists() {
        if let Some(parent) = to.parent().filter(|parent| !parent.as_os_str().is_empty()) {
            std::fs::create_dir_all(parent)?;
        }
        return std::fs::rename(from, to);
    }
    for entry in std::fs::read_dir(from)? {
        let entry = entry?;
        let there = to.join(entry.file_name());
        if entry.file_type()?.is_dir() && there.is_dir() {
            merge(&entry.path(), &there)?;
        } else {
            if there.is_dir() {
                std::fs::remove_dir_all(&there)?;
            } else if there.exists() {
                std::fs::remove_file(&there)?;
            }
            std::fs::rename(entry.path(), &there)?;
        }
    }
    std::fs::remove_dir(from)
}
