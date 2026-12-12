//! The game's folder as the front end reads and writes it.

use std::fs;
use std::path::PathBuf;

use tt_front::Storage;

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

    fn holds(&mut self, name: &str) -> bool {
        self.path(name).exists()
    }

    fn rename(&mut self, name: &str, to: &str) -> bool {
        let (from, to) = (self.path(name), self.path(to));
        if to.exists() {
            return false;
        }
        match fs::rename(&from, &to) {
            Ok(()) => true,
            Err(error) => {
                tracing::warn!("{} is not moved to {}: {error}", from.display(), to.display());
                false
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use tt_formats::testutil::TempDir;

    use super::*;

    #[test]
    fn a_name_is_read_and_written_in_lower_case_under_the_folder_and_its_folders_are_made() {
        let dir = TempDir::new();
        let mut files = Files::of(&Data::at(dir.path()));
        assert_eq!(files.read("SAVES\\SCORES.SAV"), None);
        files.write("SAVES\\SCORES.SAV", b"scores");
        assert_eq!(fs::read(dir.path().join("saves/scores.sav")).unwrap(), b"scores");
        assert_eq!(files.read("SAVES\\SCORES.SAV"), Some(b"scores".to_vec()));
        assert_eq!(files.read("saves\\scores.sav"), Some(b"scores".to_vec()));
    }

    #[test]
    fn a_file_moves_to_a_free_name_and_never_over_another() {
        let dir = TempDir::new();
        let mut files = Files::of(&Data::at(dir.path()));
        files.write("SAVES\\SCORES.SAV", b"scores");
        assert!(files.holds("SAVES\\SCORES.SAV"));
        assert!(!files.holds("SAVES\\bad_1_SCORES.SAV"));
        assert!(files.rename("SAVES\\SCORES.SAV", "SAVES\\bad_1_SCORES.SAV"));
        assert!(!files.holds("SAVES\\SCORES.SAV"));
        assert_eq!(
            fs::read(dir.path().join("saves/bad_1_scores.sav")).unwrap(),
            b"scores"
        );
        files.write("SAVES\\SCORES.SAV", b"newer");
        assert!(!files.rename("SAVES\\SCORES.SAV", "SAVES\\bad_1_SCORES.SAV"));
        assert_eq!(files.read("SAVES\\SCORES.SAV"), Some(b"newer".to_vec()));
        assert_eq!(files.read("SAVES\\bad_1_SCORES.SAV"), Some(b"scores".to_vec()));
        assert!(!files.rename("SAVES\\NONE.SAV", "SAVES\\bad_1_NONE.SAV"));
    }

    #[test]
    fn a_file_that_cannot_be_written_is_left_out() {
        let dir = TempDir::new();
        fs::write(dir.path().join("saves"), b"a file where the folder goes").unwrap();
        let mut files = Files::of(&Data::at(dir.path()));
        files.write("SAVES\\SCORES.SAV", b"scores");
        assert_eq!(files.read("SAVES\\SCORES.SAV"), None);
    }
}
