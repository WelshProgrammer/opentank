//! Reads the retail CD from a player's own image. The tests are ignored unless asked for, and
//! take the image from `OPENTANK_IMAGE`, the path of an `.mds` descriptor or a `.cue` sheet:
//!
//! ```sh
//! OPENTANK_IMAGE=/path/to/TANKTICS.mds cargo test -p tt-disc -- --ignored
//! ```
//!
//! The image may be of either pressing, the 1999 one or the 2000 one, and each test asserts
//! what is pinned for the pressing it is given. Only track numbers, names, sizes and hashes are
//! asserted; no game data lives here.

use std::fmt::Write as _;
use std::io::{Read, Seek, SeekFrom};

use sha2::{Digest, Sha256};
use tt_disc::cabinet::{self, Build, Cabinet, FileEntry};
use tt_disc::disc::{Disc, RAW_SECTOR_BYTES, TrackKind};
use tt_disc::installer::{self, DataTrack, GameCabinet, Source};
use tt_disc::testutil::real::{self, Pressing};
use tt_formats::Parse;

/// What the tests pin of one pressing of the retail CD.
struct Pins {
    /// The first sector and the length in sectors of each track, from track 1.
    tracks: [(u32, u32); 12],
    /// The length in bytes of the data track's 2,048-byte sectors.
    data_track_bytes: u64,
    data_track_sha256: &'static str,
    /// The length in bytes of the game's cabinet volume.
    cabinet_bytes: u64,
    build: Build,
    /// The game cabinet's file groups, in the order its header lists them, and how many files
    /// of each the cabinet stores.
    groups: &'static [(&'static str, usize)],
    /// The game cabinet's components: name, destination and the one file group each installs.
    components: &'static [(&'static str, &'static str, &'static str)],
    /// The files of [`KNOWN_FILES`] the game cabinet holds.
    known: &'static [&'static str],
}

const PRESSING_OF_2000: Pins = Pins {
    tracks: [
        (0, 45_480),
        (45_630, 6_973),
        (52_603, 5_085),
        (57_688, 4_654),
        (62_342, 5_899),
        (68_241, 4_639),
        (72_880, 26_153),
        (99_033, 26_717),
        (125_750, 26_102),
        (151_852, 26_705),
        (178_557, 20_383),
        (198_940, 7_556),
    ],
    data_track_bytes: 93_143_040,
    data_track_sha256: "f5d8ac06f37f2f648f8c2dda4cb80dedaeff8172763d434f5d8069b0974c6d07",
    cabinet_bytes: 71_841_924,
    build: Build::Checksummed,
    groups: &[
        ("Data movies", 7),
        ("Data root", 2),
        ("Data audio", 9),
        ("Uninstall", 4),
        ("Root files", 4),
        ("Uncompressed", 0),
    ],
    components: &[
        ("Program Files", "<TARGETDIR>", "Root files"),
        ("Data", "<TARGETDIR>\\data", "Data root"),
        ("Data\\movies", "<TARGETDIR>\\data\\movies", "Data movies"),
        ("Data\\audio", "<TARGETDIR>\\data\\audio", "Data audio"),
        ("Uninstall", "<TARGETDIR>\\Uninstall", "Uninstall"),
        ("Uncompressed", "<TARGETDIR>", "Uncompressed"),
    ],
    known: &[
        "hstable",
        "mss32.dll",
        "tank.ini",
        "tankdata.bin",
        "tanktics.exe",
        "usamap.txt",
    ],
};

const PRESSING_OF_1999: Pins = Pins {
    tracks: [
        (0, 127_478),
        (127_628, 6_827),
        (134_605, 4_951),
        (139_705, 4_586),
        (144_440, 5_749),
        (150_339, 4_501),
        (154_990, 26_066),
        (181_205, 26_612),
        (207_967, 26_021),
        (234_137, 26_659),
        (260_945, 20_232),
        (281_326, 7_557),
    ],
    data_track_bytes: 261_074_944,
    data_track_sha256: "6c1745fee4b96df2c9e55991fd99bb16956b51802dd67fcd07d326a67e1519ba",
    cabinet_bytes: 72_929_361,
    build: Build::Plain,
    groups: &[
        ("Program Executable Files", 21),
        ("InstallerEreg", 19),
        ("InstallerDLLs", 5),
    ],
    components: &[
        ("Program Files", "<TARGETDIR>", "Program Executable Files"),
        ("Uninstaller Files", "<TARGETDIR>\\Uninstall", "InstallerDLLs"),
        ("InstallerEreg", "<TARGETDIR>\\Ereg", "InstallerEreg"),
    ],
    known: &["mss32.dll", "tankdata.bin", "tanktics.exe", "usamap.txt"],
};

/// The 1999 pressing's cabinet of the installer's own support files, which the engine does not
/// read: its path, its length in bytes, how many entries its file table has, how many
/// components it lists, and the file group that holds the two files of [`KNOWN_FILES`] the game
/// cabinet lacks, with the names it gives its files. Some of its components have no file
/// group, which no component of a game cabinet does.
const SUPPORT_CABINET: &str = "Install/_user1.cab";
const SUPPORT_CABINET_BYTES: u64 = 190_543;
const SUPPORT_CABINET_ENTRIES: usize = 10;
const SUPPORT_CABINET_COMPONENTS: usize = 199;
const SUPPORT_GROUP: (&str, [&str; 3]) = ("USERSETUP_0009OSIND", ["HSTABLE", "readme.txt", "Tank.ini"]);

/// Files both pressings install, by name without regard to case, whose size and SHA-256
/// identify the retail release.
const KNOWN_FILES: [(&str, u64, &str); 6] = [
    (
        "tanktics.exe",
        1_265_152,
        "91420e7722daebd0adeb8d70aead274be577efc666f5c9a6d364848745679f87",
    ),
    (
        "tankdata.bin",
        26_587_019,
        "65e90b5f90706821a297b86010d70d7eabf01b66109f24f3026b83b275ca9f6f",
    ),
    (
        "hstable",
        360_001,
        "f087ffb29050ff1a8af73339b78b6f0f1556775dea9942c5593c2a3e7783334d",
    ),
    (
        "mss32.dll",
        328_704,
        "669f8d1335035ce039aa747b71aed0009344142a6110b5b0d06c7115db3ab604",
    ),
    (
        "tank.ini",
        103,
        "016313823a18ac2c0dffe44f1e2d5c402c575bc361aaee307f6c43359d104282",
    ),
    (
        "usamap.txt",
        2_004,
        "cad1eec4ae5937eba8ebc9cf6c8d30a72cfbb0bb584d97a3f2553ebc8a4b90f2",
    ),
];

/// How far before its end a track's last sector starts.
const LAST_SECTOR: i64 = 2352;

/// The pins of the pressing the image is of.
fn pins() -> &'static Pins {
    match real::pressing() {
        Pressing::Of1999 => &PRESSING_OF_1999,
        Pressing::Of2000 => &PRESSING_OF_2000,
    }
}

fn disc() -> Disc {
    Disc::open(real::image()).expect("the image opens")
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().fold(String::new(), |mut hex, byte| {
        let _ = write!(hex, "{byte:02x}");
        hex
    })
}

fn sha256(mut reader: impl Read) -> (String, u64) {
    let mut hash = Sha256::new();
    let mut buffer = vec![0; 65_536];
    let mut total = 0;
    loop {
        let read = reader.read(&mut buffer).expect("the image reads");
        if read == 0 {
            return (hex(&hash.finalize()), total);
        }
        hash.update(&buffer[..read]);
        total += read as u64;
    }
}

#[test]
#[ignore = "needs OPENTANK_IMAGE"]
fn the_track_table_is_the_retail_discs() {
    let disc = disc();
    let table: Vec<(u32, u32)> = disc
        .tracks()
        .iter()
        .map(|t| (t.start_lba(), t.sectors()))
        .collect();
    assert_eq!(table, pins().tracks);
    for (index, track) in disc.tracks().iter().enumerate() {
        assert_eq!(usize::from(track.number()), index + 1);
        let kind = if index == 0 {
            TrackKind::Data
        } else {
            TrackKind::Audio
        };
        assert_eq!(track.kind(), kind);
    }
}

#[test]
#[ignore = "needs OPENTANK_IMAGE"]
fn the_data_track_hashes_to_the_retail_iso() {
    let disc = disc();
    let reader = disc
        .data_track()
        .expect("a data track")
        .open_data()
        .expect("the track opens");
    let (hash, bytes) = sha256(reader);
    assert_eq!(bytes, pins().data_track_bytes);
    assert_eq!(hash, pins().data_track_sha256);
}

#[test]
#[ignore = "needs OPENTANK_IMAGE"]
fn every_audio_track_reads_to_its_last_sector() {
    for track in disc().audio_tracks() {
        let mut reader = track.open_audio().expect("the track opens");
        assert_eq!(reader.len(), u64::from(track.sectors()) * RAW_SECTOR_BYTES as u64);
        reader.seek(SeekFrom::End(-LAST_SECTOR)).expect("the seek works");
        let mut sector = Vec::new();
        reader.read_to_end(&mut sector).expect("the last sector reads");
        assert_eq!(sector.len(), RAW_SECTOR_BYTES, "track {}", track.number());
    }
}

/// The length in bytes of the file at `path` of `source`.
fn file_bytes(source: &DataTrack<'_>, path: &str) -> u64 {
    source
        .volume()
        .find(path)
        .unwrap_or_else(|| panic!("{path} is on the disc"))
        .len()
}

/// Extracts every file `cabinet` stores from `volume`, checks each against its size and against
/// [`KNOWN_FILES`], and gives the names of the known files met, in order of name.
fn extract_all(cabinet: &Cabinet, mut extract: impl FnMut(&FileEntry, &mut Vec<u8>)) -> Vec<&'static str> {
    let mut known = Vec::new();
    for file in cabinet.files().iter().filter(|file| file.is_stored()) {
        assert_eq!(
            file.md5().is_some(),
            cabinet.build() == Build::Checksummed,
            "{}",
            file.name()
        );
        let mut contents = Vec::new();
        extract(file, &mut contents);
        assert_eq!(contents.len() as u64, file.len(), "{}", file.name());
        let pinned = KNOWN_FILES
            .iter()
            .find(|(name, ..)| name.eq_ignore_ascii_case(file.name()));
        if let Some((name, bytes, sha256)) = pinned {
            assert_eq!(file.len(), *bytes, "{name}");
            assert_eq!(hex(&Sha256::digest(&contents)), *sha256, "{name}");
            known.push(*name);
        }
    }
    known.sort_unstable();
    known
}

#[test]
#[ignore = "needs OPENTANK_IMAGE"]
fn the_game_cabinet_lists_the_pressings_groups_and_components() {
    let pins = pins();
    let disc = disc();
    let source = DataTrack::read(disc.data_track().expect("a data track")).expect("the volume reads");
    assert_eq!(source.volume().id(), "TANKTICS");
    assert!(source.volume().has_joliet_names());

    let has_header_file = source
        .open(installer::HEADER_PATH)
        .expect("the volume reads")
        .is_some();
    assert_eq!(has_header_file, pins.build == Build::Checksummed);
    assert_eq!(file_bytes(&source, installer::VOLUME_PATH), pins.cabinet_bytes);

    let game = GameCabinet::open(&source).expect("the cabinet's header parses");
    let cabinet = game.cabinet();
    assert_eq!(cabinet.build(), pins.build);
    let groups: Vec<(&str, usize)> = cabinet
        .groups()
        .iter()
        .map(|group| {
            let stored = cabinet.group_files(group).iter().filter(|file| file.is_stored());
            (group.name(), stored.count())
        })
        .collect();
    assert_eq!(groups, pins.groups);

    let mut components: Vec<(&str, &str, &[String])> = cabinet
        .components()
        .iter()
        .map(|component| (component.name(), component.destination(), component.groups()))
        .collect();
    components.sort_unstable();
    let mut expected: Vec<(&str, &str, Vec<String>)> = pins
        .components
        .iter()
        .map(|(name, destination, group)| (*name, *destination, vec![(*group).to_owned()]))
        .collect();
    expected.sort_unstable();
    let expected: Vec<(&str, &str, &[String])> = expected
        .iter()
        .map(|(name, destination, groups)| (*name, *destination, groups.as_slice()))
        .collect();
    assert_eq!(components, expected);
}

#[test]
#[ignore = "needs OPENTANK_IMAGE"]
fn every_file_of_the_game_cabinet_extracts() {
    let disc = disc();
    let source = DataTrack::read(disc.data_track().expect("a data track")).expect("the volume reads");
    let game = GameCabinet::open(&source).expect("the cabinet's header parses");
    let known = extract_all(game.cabinet(), |file, contents| {
        game.extract(file, contents)
            .unwrap_or_else(|error| panic!("{}: {error}", file.name()));
    });
    assert_eq!(known, pins().known);
}

#[test]
#[ignore = "needs OPENTANK_IMAGE"]
fn the_support_cabinet_of_the_1999_pressing_reads_with_the_cabinet_reader() {
    if real::pressing() != Pressing::Of1999 {
        return;
    }
    let disc = disc();
    let source = DataTrack::read(disc.data_track().expect("a data track")).expect("the volume reads");
    assert_eq!(file_bytes(&source, SUPPORT_CABINET), SUPPORT_CABINET_BYTES);
    let mut volume = source
        .open(SUPPORT_CABINET)
        .expect("the volume reads")
        .expect("the cabinet is on the disc");
    let header = cabinet::volume_header(&mut volume)
        .expect("the cabinet reads")
        .expect("the cabinet carries its header");
    let cabinet = Cabinet::parse(&header).expect("the header parses");
    assert_eq!(cabinet.build(), Build::Plain);
    assert_eq!(cabinet.files().len(), SUPPORT_CABINET_ENTRIES);
    assert_eq!(cabinet.components().len(), SUPPORT_CABINET_COMPONENTS);
    let (name, files) = SUPPORT_GROUP;
    let group = cabinet.group(name).expect("the group is in the cabinet");
    let names: Vec<&str> = cabinet.group_files(group).iter().map(FileEntry::name).collect();
    assert_eq!(names, files);

    let known = extract_all(&cabinet, |file, contents| {
        cabinet
            .extract(&mut volume, file, contents)
            .unwrap_or_else(|error| panic!("{}: {error}", file.name()));
    });
    assert_eq!(known, ["hstable", "tank.ini"]);
}
