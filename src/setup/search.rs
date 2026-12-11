//! Where the first run looks for the game: images in the working folder and beside the
//! program, and mounted CDs. Nothing else is searched.

use std::path::{Path, PathBuf};

use tt_disc::disc::{Cue, ImageFormat, Mds};

use crate::data::lookup::System;

/// A place the game can be set up from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Source {
    /// An image of the CD, by its `.mds` descriptor or its `.cue` sheet.
    Image(PathBuf),
    /// The root folder of a mounted Tanktics CD.
    Disc(PathBuf),
}

impl Source {
    /// The path the source was found at.
    pub fn path(&self) -> &Path {
        match self {
            Self::Image(path) | Self::Disc(path) => path,
        }
    }
}

/// A folder whose subfolders `depth` levels down are where CDs are mounted. At depth 0 the
/// folder itself is one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mounts {
    /// The folder.
    pub root: PathBuf,
    /// How many levels down the mounted CDs are.
    pub depth: u8,
}

impl Mounts {
    fn new(root: impl Into<PathBuf>, depth: u8) -> Self {
        Self {
            root: root.into(),
            depth,
        }
    }
}

/// The first drive letter searched on Windows. A and B are floppy drives, and asking for
/// one with no disk in it can stop on a system dialog.
const FIRST_DRIVE: u8 = b'C';

/// The last drive letter.
const LAST_DRIVE: u8 = b'Z';

/// Where `system` mounts CDs: the entries of `/media/*/*`, `/run/media/*/*` and `/mnt/*` on
/// Linux, of `/Volumes/*` on macOS, and the drive letters from C to Z on Windows.
pub fn mounts(system: System) -> Vec<Mounts> {
    match system {
        System::Linux => vec![
            Mounts::new("/media", 2),
            Mounts::new("/run/media", 2),
            Mounts::new("/mnt", 1),
        ],
        System::MacOs => vec![Mounts::new("/Volumes", 1)],
        System::Windows => (FIRST_DRIVE..=LAST_DRIVE)
            .map(|letter| Mounts::new(format!("{}:\\", char::from(letter)), 0))
            .collect(),
    }
}

/// The folders searched for images: the working folder and the program's, once each.
pub fn image_folders(working: Option<&Path>, executable: Option<&Path>) -> Vec<PathBuf> {
    let mut folders: Vec<PathBuf> = Vec::new();
    for folder in [working, executable.and_then(Path::parent)].into_iter().flatten() {
        let same = |other: &PathBuf| other == folder || same_file(other, folder);
        if !folders.iter().any(same) {
            folders.push(folder.to_path_buf());
        }
    }
    folders
}

/// Whether two paths name the same folder once links are followed.
fn same_file(one: &Path, other: &Path) -> bool {
    match (one.canonicalize(), other.canonicalize()) {
        (Ok(one), Ok(other)) => one == other,
        _ => false,
    }
}

/// Whether `path` names an image by its extension, in any case.
pub fn is_image(path: &Path) -> bool {
    path.extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| {
            [Mds::EXTENSION, Cue::EXTENSION]
                .iter()
                .any(|known| extension.eq_ignore_ascii_case(known))
        })
}

/// Every image in `image_folders`, then every mounted CD under `mounts`, each group in
/// order of path. A folder that cannot be read is passed over.
pub fn search(image_folders: &[PathBuf], mounts: &[Mounts]) -> Vec<Source> {
    let mut images: Vec<PathBuf> = image_folders
        .iter()
        .flat_map(|folder| entries(folder))
        .filter(|path| path.is_file() && is_image(path))
        .collect();
    images.sort();
    let mut discs: Vec<PathBuf> = mounts
        .iter()
        .flat_map(|mounts| folders_down(&mounts.root, mounts.depth))
        .filter(|folder| tt_assets::is_mounted_cd(folder))
        .collect();
    discs.sort();
    images
        .into_iter()
        .map(Source::Image)
        .chain(discs.into_iter().map(Source::Disc))
        .collect()
}

/// The paths of the entries of `folder`, or none when it cannot be read.
fn entries(folder: &Path) -> Vec<PathBuf> {
    std::fs::read_dir(folder).map_or_else(
        |_| Vec::new(),
        |read| {
            read.filter_map(|entry| entry.ok().map(|entry| entry.path()))
                .collect()
        },
    )
}

/// The folders `depth` levels below `root`, or `root` itself at depth 0 when it is one.
fn folders_down(root: &Path, depth: u8) -> Vec<PathBuf> {
    match depth.checked_sub(1) {
        None => {
            if root.is_dir() {
                vec![root.to_path_buf()]
            } else {
                Vec::new()
            }
        }
        Some(below) => entries(root)
            .into_iter()
            .filter(|path| path.is_dir())
            .flat_map(|folder| folders_down(&folder, below))
            .collect(),
    }
}
