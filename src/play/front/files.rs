//! The game's folder as the front end reads and writes it, and the high score table the engine
//! makes there.

use std::fs::{self, File};
use std::io::{self, Write};
use std::path::PathBuf;

use tt_front::{Storage, scores};

use crate::data::Data;

/// The game's folder, as the front end reads and writes it. A name's folders are split at
/// `\` and the whole name taken in lower case, as the unpack writes the files; a folder
/// missing for a write is made.
#[derive(Debug)]
pub(super) struct Files(PathBuf);

impl Files {
    /// The folder of `data`.
    pub(super) fn of(data: &Data) -> Self {
        Self(data.folder())
    }

    fn path(&self, name: &str) -> PathBuf {
        self.0.join(name.to_lowercase().replace('\\', "/"))
    }

    /// Makes the high score table when the folder has none, full of the engine's own rows
    /// ([`scores::fresh_file`]). The unpack writes no table, so this is what a new game folder
    /// gets. A table already there is left as it is, whatever it holds. When the table cannot
    /// be made a warning is logged, and the game goes on as the original does with the file
    /// missing: no result is kept.
    pub(super) fn make_missing_scores(&self) {
        let path = self.path(scores::FILE);
        let made = path.parent().map_or(Ok(()), fs::create_dir_all).and_then(|()| {
            match File::options().write(true).create_new(true).open(&path) {
                Ok(mut file) => file
                    .write_all(&scores::fresh_file())
                    .inspect_err(|_| {
                        let _ = fs::remove_file(&path);
                    })
                    .map(|()| true),
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => Ok(false),
                Err(error) => Err(error),
            }
        });
        match made {
            Ok(true) => tracing::info!("{} is made with the engine's own rows", path.display()),
            Ok(false) => {}
            Err(error) => tracing::warn!("{} is not made: {error}", path.display()),
        }
    }
}

impl Storage for Files {
    fn read(&mut self, name: &str) -> Option<Vec<u8>> {
        fs::read(self.path(name)).ok()
    }

    fn write(&mut self, name: &str, bytes: &[u8]) {
        let path = self.path(name);
        let written = path
            .parent()
            .map_or(Ok(()), fs::create_dir_all)
            .and_then(|()| fs::write(&path, bytes));
        if let Err(error) = written {
            tracing::warn!("{} is not written: {error}", path.display());
        }
    }
}

#[cfg(test)]
mod tests {
    use tracing::Level;
    use tt_formats::testutil::{TempDir, logged};

    use super::*;

    /// The length of the table's file and the byte it ends with.
    const TABLE_BYTES: usize = 360_001;
    const LAST_BYTE: u8 = 26;

    #[test]
    fn a_folder_with_no_table_gets_the_engine_s_own() {
        let dir = TempDir::new();
        let mut files = Files::of(&Data::at(dir.path()));
        assert_eq!(files.read(scores::FILE), None);
        let ((), logs) = logged(|| files.make_missing_scores());
        let table = fs::read(dir.path().join("data/hstable")).unwrap();
        assert_eq!(table.len(), TABLE_BYTES);
        assert_eq!(table.last(), Some(&LAST_BYTE));
        assert_eq!(files.read(scores::FILE), Some(scores::fresh_file()));
        let levels: Vec<Level> = logs.iter().map(|event| event.level).collect();
        assert_eq!(levels, [Level::INFO]);
    }

    #[test]
    fn a_table_already_there_is_left_as_it_is() {
        let dir = TempDir::new();
        let mut files = Files::of(&Data::at(dir.path()));
        for kept in [&b"not a whole table"[..], b""] {
            files.write(scores::FILE, kept);
            let ((), logs) = logged(|| files.make_missing_scores());
            assert_eq!(fs::read(dir.path().join("data/hstable")).unwrap(), kept);
            assert_eq!(logs, []);
        }
    }

    #[test]
    fn a_folder_that_cannot_be_written_gets_a_warning_and_no_table() {
        let dir = TempDir::new();
        fs::write(dir.path().join("data"), b"a file where the folder goes").unwrap();
        let mut files = Files::of(&Data::at(dir.path()));
        let ((), logs) = logged(|| files.make_missing_scores());
        let levels: Vec<Level> = logs.iter().map(|event| event.level).collect();
        assert_eq!(levels, [Level::WARN]);
        assert_eq!(files.read(scores::FILE), None);
    }
}
