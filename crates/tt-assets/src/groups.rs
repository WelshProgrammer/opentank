//! The file groups of the installer's cabinet and what the unpack takes from each.

/// A file group of the cabinet on the retail CD.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum InstallGroup {
    /// `Root files`: the game's programs and the data files that sit beside them.
    RootFiles,
    /// `Data root`: the files of the `data` folder.
    DataRoot,
    /// `Data movies`: the videos.
    DataMovies,
    /// `Data audio`: the jingles kept as files.
    DataAudio,
    /// `Uninstall`: the uninstaller.
    Uninstall,
    /// `Uncompressed`: the manual, which is on the disc outside the cabinet.
    Uncompressed,
}

/// How much of a file group the unpack writes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Take {
    /// Every file.
    Everything,
    /// Every file but the Windows programs, which the engine replaces.
    DataFiles,
}

/// A name that is none of the cabinet's file groups.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{0:?} is not a file group of the Tanktics installer")]
pub struct UnknownGroup(pub String);

impl InstallGroup {
    /// Every file group, in the order the cabinet lists them.
    pub const ALL: [Self; 6] = [
        Self::DataMovies,
        Self::DataRoot,
        Self::DataAudio,
        Self::Uninstall,
        Self::RootFiles,
        Self::Uncompressed,
    ];

    /// The groups the engine plays from, with how much of each the unpack writes. A group left
    /// out of this list is not unpacked.
    pub const UNPACKED: [(Self, Take); 4] = [
        (Self::RootFiles, Take::DataFiles),
        (Self::DataRoot, Take::Everything),
        (Self::DataMovies, Take::Everything),
        (Self::DataAudio, Take::Everything),
    ];

    /// Extensions of the Windows programs [`Take::DataFiles`] leaves out.
    const PROGRAM_EXTENSIONS: [&'static str; 2] = ["exe", "dll"];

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
        }
    }

    /// How much of the group the unpack writes, or `None` for a group it leaves out.
    #[must_use]
    pub fn take(self) -> Option<Take> {
        Self::UNPACKED
            .into_iter()
            .find_map(|(group, take)| (group == self).then_some(take))
    }

    /// Whether the unpack writes the file called `file_name` of this group.
    #[must_use]
    pub fn unpacks(self, file_name: &str) -> bool {
        match self.take() {
            None => false,
            Some(Take::Everything) => true,
            Some(Take::DataFiles) => {
                let extension = file_name.rsplit_once('.').map_or("", |(_, extension)| extension);
                !Self::PROGRAM_EXTENSIONS
                    .iter()
                    .any(|program| extension.eq_ignore_ascii_case(program))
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
        assert!(unpacked(InstallGroup::RootFiles, "tank.ini"));
        assert!(!unpacked(InstallGroup::RootFiles, "game.exe"));
        assert!(!unpacked(InstallGroup::RootFiles, "sound.DLL"));
        assert!(unpacked(InstallGroup::RootFiles, "exe"));
        assert!(unpacked(InstallGroup::DataRoot, "hstable"));
        assert!(unpacked(InstallGroup::DataRoot, "odd.exe"));
        assert!(unpacked(InstallGroup::DataMovies, "intro.avi"));
        assert!(unpacked(InstallGroup::DataAudio, "win.wav"));
        assert!(!unpacked(InstallGroup::Uninstall, "notes.txt"));
        assert!(!unpacked(InstallGroup::Uncompressed, "manual.pdf"));
    }
}
