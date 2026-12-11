//! Where an unpacked game is looked for when no folder is named.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use super::{DEFAULT_DATA, PACK};

/// The name of the player's own folder for the game, under the system's folder for
/// programs' data.
const APP_FOLDER: &str = "opentank";

/// The systems whose folders for programs' data differ.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum System {
    /// Linux and the other Unix-like systems that follow the XDG base directories.
    Linux,
    /// Windows.
    Windows,
    /// macOS.
    MacOs,
}

impl System {
    /// The system this program was built for.
    pub const THIS: Self = if cfg!(windows) {
        Self::Windows
    } else if cfg!(target_os = "macos") {
        Self::MacOs
    } else {
        Self::Linux
    };

    /// The player's own folder for the game, from the environment variables `var` gives:
    /// `$XDG_DATA_HOME/opentank` or `~/.local/share/opentank` on Linux,
    /// `%APPDATA%\opentank` on Windows and `~/Library/Application Support/opentank` on
    /// macOS. `None` when the variables it needs are unset or empty. A relative
    /// `XDG_DATA_HOME` is ignored, as the XDG base directories say.
    pub fn user_folder(self, var: impl Fn(&str) -> Option<OsString>) -> Option<PathBuf> {
        let folder = |name: &str| var(name).filter(|value| !value.is_empty()).map(PathBuf::from);
        let base = match self {
            // On a Windows host `is_absolute` also wants a drive letter and refuses `/xdg`.
            Self::Linux => folder("XDG_DATA_HOME")
                .filter(|folder| folder.has_root())
                .or_else(|| folder("HOME").map(|home| home.join(".local").join("share"))),
            Self::Windows => folder("APPDATA"),
            Self::MacOs => folder("HOME").map(|home| home.join("Library").join("Application Support")),
        };
        base.map(|base| base.join(APP_FOLDER))
    }
}

/// The folders an unpacked game is looked for in, in order: `data` in the working folder,
/// `data` beside `executable`, and `user`, the player's own folder.
pub fn places(executable: Option<&Path>, user: Option<&Path>) -> Vec<PathBuf> {
    let mut places = vec![PathBuf::from(DEFAULT_DATA)];
    places.extend(
        executable
            .and_then(Path::parent)
            .map(|folder| folder.join(DEFAULT_DATA)),
    );
    places.extend(user.map(Path::to_path_buf));
    places
}

/// The folders this run of the program looks in, as [`places`] gives them.
pub fn places_here() -> Vec<PathBuf> {
    let executable = std::env::current_exe().ok();
    places(executable.as_deref(), user_folder_here().as_deref())
}

/// The player's own folder on this system, as [`System::user_folder`] gives it.
pub fn user_folder_here() -> Option<PathBuf> {
    System::THIS.user_folder(|name| std::env::var_os(name))
}

/// Whether `folder` holds an unpacked game: its pack is there.
pub fn holds_game(folder: &Path) -> bool {
    folder.join(PACK).is_file()
}

/// The first of `places` that holds an unpacked game.
pub fn first_game(places: &[PathBuf]) -> Option<&Path> {
    places
        .iter()
        .map(PathBuf::as_path)
        .find(|folder| holds_game(folder))
}
