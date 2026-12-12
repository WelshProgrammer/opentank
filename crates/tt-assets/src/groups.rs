//! The file groups of the game's cabinet and what the unpack takes from each.
//!
//! The 2000 pressing's game cabinet splits the game over four file groups, one for each folder
//! it installs to. The 1999 pressing's keeps the game in one group whose files name their own
//! folders.

/// A file group of the game's cabinet on either pressing of the retail CD.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum InstallGroup {
    /// `Root files` of the 2000 pressing: the game's programs and the data files that sit
    /// beside them.
    RootFiles,
    /// `Data root` of the 2000 pressing: the files of the `data` folder.
    DataRoot,
    /// `Data movies` of the 2000 pressing: the videos.
    DataMovies,
    /// `Data audio` of the 2000 pressing: the jingles kept as files.
    DataAudio,
    /// `Uninstall` of the 2000 pressing: the uninstaller.
    Uninstall,
    /// `Uncompressed` of the 2000 pressing: the manual, which is on the disc outside the
    /// cabinet.
    Uncompressed,
    /// `Program Executable Files` of the 1999 pressing: the game's programs, its readme and
    /// every data file but `tank.ini` and `hstable`, each in the folder its entry names.
    ProgramExecutableFiles,
    /// `InstallerDLLs` of the 1999 pressing: the uninstaller.
    InstallerDlls,
    /// `InstallerEreg` of the 1999 pressing: the publisher's registration program.
    InstallerEreg,
}

/// How much of a file group the unpack writes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Take {
    /// Every file but the two of [`InstallGroup::LEFT_TO_ENGINE`].
    Everything,
    /// As [`Take::Everything`], without the Windows programs, which the engine replaces, and
    /// the installer's readme.
    DataFiles,
}

/// A name that is none of the cabinet's file groups.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{0:?} is not a file group of the Tanktics installer")]
pub struct UnknownGroup(pub String);

impl InstallGroup {
    /// Every file group: the 2000 pressing's in the order its cabinet lists them, then the
    /// 1999 pressing's.
    pub const ALL: [Self; 9] = [
        Self::DataMovies,
        Self::DataRoot,
        Self::DataAudio,
        Self::Uninstall,
        Self::RootFiles,
        Self::Uncompressed,
        Self::ProgramExecutableFiles,
        Self::InstallerDlls,
        Self::InstallerEreg,
    ];

    /// The groups the engine plays from, with how much of each the unpack writes. A group left
    /// out of this list is not unpacked.
    pub const UNPACKED: [(Self, Take); 5] = [
        (Self::RootFiles, Take::DataFiles),
        (Self::DataRoot, Take::Everything),
        (Self::DataMovies, Take::Everything),
        (Self::DataAudio, Take::Everything),
        (Self::ProgramExecutableFiles, Take::DataFiles),
    ];

    /// The groups that hold the game's program, one for each pressing.
    pub const WITH_PROGRAM: [Self; 2] = [Self::RootFiles, Self::ProgramExecutableFiles];

    /// Extensions of the Windows programs [`Take::DataFiles`] leaves out.
    const PROGRAM_EXTENSIONS: [&'static str; 2] = ["exe", "dll"];

    /// The installer's readme, which [`Take::DataFiles`] leaves out.
    const README: &'static str = "readme.txt";

    /// The original's settings file and its high score table, which the unpack takes from no
    /// group. The engine keeps settings of its own and makes a table of its own when a game
    /// starts without one.
    pub const LEFT_TO_ENGINE: [&'static str; 2] = ["tank.ini", "hstable"];

    /// The group's name in the cabinet.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::RootFiles => "Root files",
            Self::DataRoot => "Data root",
            Self::DataMovies => "Data movies",
            Self::DataAudio => "Data audio",
            Self::Uninstall => "Uninstall",
            Self::Uncompressed => "Uncompressed",
            Self::ProgramExecutableFiles => "Program Executable Files",
            Self::InstallerDlls => "InstallerDLLs",
            Self::InstallerEreg => "InstallerEreg",
        }
    }

    /// How much of the group the unpack writes, or `None` for a group it leaves out.
    #[must_use]
    pub fn take(self) -> Option<Take> {
        Self::UNPACKED
            .into_iter()
            .find_map(|(group, take)| (group == self).then_some(take))
    }

    /// Whether the unpack writes the file called `file_name` of this group. Names are matched
    /// without regard to ASCII case.
    #[must_use]
    pub fn unpacks(self, file_name: &str) -> bool {
        let is_any = |names: &[&str]| names.iter().any(|name| file_name.eq_ignore_ascii_case(name));
        let Some(take) = self.take() else {
            return false;
        };
        if is_any(&Self::LEFT_TO_ENGINE) {
            return false;
        }
        match take {
            Take::Everything => true,
            Take::DataFiles => {
                let extension = file_name.rsplit_once('.').map_or("", |(_, extension)| extension);
                let program = Self::PROGRAM_EXTENSIONS
                    .iter()
                    .any(|program| extension.eq_ignore_ascii_case(program));
                !program && !is_any(&[Self::README])
            }
        }
    }
}

impl TryFrom<&str> for InstallGroup {
    type Error = UnknownGroup;

    fn try_from(name: &str) -> Result<Self, UnknownGroup> {
        Self::ALL
            .into_iter()
            .find(|group| group.name() == name)
            .ok_or_else(|| UnknownGroup(name.to_owned()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn groups_go_by_their_cabinet_names() {
        for group in InstallGroup::ALL {
            assert_eq!(InstallGroup::try_from(group.name()), Ok(group));
        }
        assert_eq!(
            InstallGroup::try_from("Drivers"),
            Err(UnknownGroup("Drivers".into()))
        );
        assert!(InstallGroup::try_from("data root").is_err());
    }

    #[test]
    fn only_game_data_is_unpacked() {
        let unpacked = |group: InstallGroup, name| group.unpacks(name);
        assert!(unpacked(InstallGroup::RootFiles, "usamap.txt"));
        assert!(!unpacked(InstallGroup::RootFiles, "game.exe"));
        assert!(!unpacked(InstallGroup::RootFiles, "sound.DLL"));
        assert!(unpacked(InstallGroup::RootFiles, "exe"));
        assert!(unpacked(InstallGroup::DataRoot, "tankdata.bin"));
        assert!(unpacked(InstallGroup::DataRoot, "odd.exe"));
        assert!(unpacked(InstallGroup::DataMovies, "intro.avi"));
        assert!(unpacked(InstallGroup::DataAudio, "win.wav"));
        assert!(!unpacked(InstallGroup::Uninstall, "notes.txt"));
        assert!(!unpacked(InstallGroup::Uncompressed, "manual.pdf"));
        assert!(unpacked(InstallGroup::ProgramExecutableFiles, "usamap.txt"));
        assert!(unpacked(InstallGroup::ProgramExecutableFiles, "intro.avi"));
        assert!(!unpacked(InstallGroup::ProgramExecutableFiles, "game.exe"));
        assert!(!unpacked(InstallGroup::ProgramExecutableFiles, "ReadMe.txt"));
        assert!(!unpacked(InstallGroup::RootFiles, "readme.txt"));
        assert!(!unpacked(InstallGroup::InstallerDlls, "remove.dat"));
        assert!(!unpacked(InstallGroup::InstallerEreg, "register.dat"));
    }

    #[test]
    fn the_settings_and_the_high_score_table_come_from_no_group() {
        for group in InstallGroup::ALL {
            for name in ["tank.ini", "Tank.ini", "hstable", "HSTABLE"] {
                assert!(!group.unpacks(name), "{name} of {group:?}");
            }
        }
        assert!(InstallGroup::DataRoot.unpacks("hstable.bak"));
    }
}
