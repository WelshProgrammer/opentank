//! Reads the retail CD from a player's own image. The tests are ignored unless asked for, and
//! take the image from `OPENTANK_IMAGE`, the path of an `.mds` descriptor or a `.cue` sheet:
//!
//! ```sh
//! OPENTANK_IMAGE=/path/to/TANKTICS.mds cargo test -p tt-disc -- --ignored
//! ```
//!
//! Only track numbers, sizes and hashes are asserted; no game data lives here.

use std::fmt::Write as _;
use std::io::{Read, Seek, SeekFrom};

use sha2::{Digest, Sha256};
use tt_disc::cabinet::Cabinet;
use tt_disc::disc::{Disc, RAW_SECTOR_BYTES, TrackKind};
use tt_disc::iso9660::Volume;
use tt_disc::testutil::real;
use tt_formats::Parse;

/// The retail disc's tracks: the first sector and the length in sectors of each, from track 1.
const TRACKS: [(u32, u32); 12] = [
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
];

const DATA_TRACK_SHA256: &str = "f5d8ac06f37f2f648f8c2dda4cb80dedaeff8172763d434f5d8069b0974c6d07";
/// The cabinet's components: name, destination and the one file group each installs.
const COMPONENTS: [(&str, &str, &str); 6] = [
    ("Program Files", "<TARGETDIR>", "Root files"),
    ("Data", "<TARGETDIR>\\data", "Data root"),
    ("Data\\movies", "<TARGETDIR>\\data\\movies", "Data movies"),
    ("Data\\audio", "<TARGETDIR>\\data\\audio", "Data audio"),
    ("Uninstall", "<TARGETDIR>\\Uninstall", "Uninstall"),
    ("Uncompressed", "<TARGETDIR>", "Uncompressed"),
];

/// Files of the cabinet whose size and SHA-256 identify the retail release.
const KNOWN_FILES: [(&str, u64, &str); 4] = [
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
];
const CABINET_BYTES: u64 = 71_841_924;

/// How far before its end a track's last sector starts.
const LAST_SECTOR: i64 = 2352;

/// The cabinet's file groups and how many files of each the cabinet stores.
const GROUPS: [(&str, usize); 6] = [
    ("Data movies", 7),
    ("Data root", 2),
    ("Data audio", 9),
    ("Uninstall", 4),
    ("Root files", 4),
    ("Uncompressed", 0),
];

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
    assert_eq!(table, TRACKS);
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
    assert_eq!(bytes, 93_143_040);
    assert_eq!(hash, DATA_TRACK_SHA256);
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

#[test]
#[ignore = "needs OPENTANK_IMAGE"]
fn the_cabinet_on_the_disc_extracts() {
    let disc = disc();
    let mut data = disc
        .data_track()
        .expect("a data track")
        .open_data()
        .expect("the track opens");
    let volume = Volume::read(&mut data).expect("the volume reads");
    assert_eq!(volume.id(), "TANKTICS");
    assert!(volume.has_joliet_names());

    let header = volume
        .find("Install/data1.hdr")
        .expect("the cabinet header is on the disc");
    let header = volume.read_file(&mut data, header).expect("the header reads");
    let cabinet = Cabinet::parse(&header).expect("the header parses");
    let groups: Vec<(&str, usize)> = cabinet
        .groups()
        .iter()
        .map(|group| {
            let stored = cabinet.group_files(group).iter().filter(|file| file.is_stored());
            (group.name(), stored.count())
        })
        .collect();
    assert_eq!(groups, GROUPS);

    let mut components: Vec<(&str, &str, &[String])> = cabinet
        .components()
        .iter()
        .map(|component| (component.name(), component.destination(), component.groups()))
        .collect();
    components.sort_unstable();
    let mut expected =
        COMPONENTS.map(|(name, destination, group)| (name, destination, vec![group.to_owned()]));
    expected.sort_unstable();
    let expected: Vec<(&str, &str, &[String])> = expected
        .iter()
        .map(|(name, destination, groups)| (*name, *destination, groups.as_slice()))
        .collect();
    assert_eq!(components, expected);

    let entry = volume
        .find("Install/data1.cab")
        .expect("the cabinet is on the disc");
    assert_eq!(entry.len(), CABINET_BYTES);
    let mut cab = volume.open(&mut data, entry).expect("the cabinet opens");
    let mut known = 0;
    for file in cabinet.files().iter().filter(|file| file.is_stored()) {
        let mut contents = Vec::new();
        cabinet
            .extract(&mut cab, file, &mut contents)
            .unwrap_or_else(|error| panic!("{}: {error}", file.name()));
        assert_eq!(contents.len() as u64, file.len(), "{}", file.name());
        if let Some((name, bytes, sha256)) = KNOWN_FILES.iter().find(|(name, ..)| *name == file.name()) {
            assert_eq!(file.len(), *bytes, "{name}");
            assert_eq!(hex(&Sha256::digest(&contents)), *sha256, "{name}");
            known += 1;
        }
    }
    assert_eq!(known, KNOWN_FILES.len());
}
