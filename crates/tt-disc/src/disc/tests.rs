use std::io::Read;

use super::*;
use tt_formats::testutil::TempDir;

use crate::testutil::{MdsEntry, mds, pattern, raw_mode1, raw_sectors};

const DATA_SECTORS: u32 = 20;
const AUDIO_SECTORS: u32 = 3;
const PREGAP: u32 = 150;

fn user_data() -> Vec<u8> {
    pattern(DATA_SECTOR_BYTES * DATA_SECTORS as usize)
}

fn audio(seed: usize) -> Vec<u8> {
    pattern(RAW_SECTOR_BYTES * AUDIO_SECTORS as usize + seed)[seed..].to_vec()
}

fn read_all(mut reader: impl Read) -> Vec<u8> {
    let mut out = Vec::new();
    reader.read_to_end(&mut out).unwrap();
    out
}

fn table(disc: &Disc) -> Vec<(u8, TrackKind, u32, u32)> {
    disc.tracks()
        .iter()
        .map(|t| (t.number(), t.kind(), t.start_lba(), t.sectors()))
        .collect()
}

fn expected_table() -> Vec<(u8, TrackKind, u32, u32)> {
    vec![
        (1, TrackKind::Data, 0, DATA_SECTORS),
        (2, TrackKind::Audio, DATA_SECTORS + PREGAP, AUDIO_SECTORS),
        (
            3,
            TrackKind::Audio,
            DATA_SECTORS + PREGAP + AUDIO_SECTORS,
            AUDIO_SECTORS,
        ),
    ]
}

fn assert_contents(disc: &Disc) {
    assert_eq!(table(disc), expected_table());
    let data = disc.data_track().unwrap();
    assert_eq!(read_all(data.open_data().unwrap()), user_data());
    let tracks: Vec<&Track> = disc.audio_tracks().collect();
    assert_eq!(read_all(tracks[0].open_audio().unwrap()), audio(1));
    assert_eq!(read_all(tracks[1].open_audio().unwrap()), audio(2));
    assert!(matches!(data.open_audio(), Err(Error::NotAudio(1))));
    assert!(matches!(tracks[0].open_data(), Err(Error::NotData(2))));
}

/// The sectors of the three tracks back to back, as an MDF or a single BIN stores them.
fn whole_image() -> Vec<u8> {
    [raw_mode1(&user_data()), audio(1), audio(2)].concat()
}

fn mds_entries() -> [MdsEntry; 3] {
    let raw = RAW_SECTOR_BYTES as u64;
    [
        MdsEntry {
            number: 1,
            audio: false,
            start_sector: 0,
            start_offset: 0,
            sectors: DATA_SECTORS,
        },
        MdsEntry {
            number: 2,
            audio: true,
            start_sector: DATA_SECTORS + PREGAP,
            start_offset: u64::from(DATA_SECTORS) * raw,
            sectors: AUDIO_SECTORS,
        },
        MdsEntry {
            number: 3,
            audio: true,
            start_sector: DATA_SECTORS + PREGAP + AUDIO_SECTORS,
            start_offset: u64::from(DATA_SECTORS + AUDIO_SECTORS) * raw,
            sectors: AUDIO_SECTORS,
        },
    ]
}

#[test]
fn an_mds_image_gives_its_tracks() {
    let dir = TempDir::new();
    let sheet = dir.write("disc.mds", &mds(&mds_entries()));
    let _ = dir.write("DISC.MDF", &whole_image());
    let disc = Disc::open(&sheet).unwrap();
    assert_contents(&disc);
    assert_eq!(disc.tracks()[1].duration(), Duration::from_millis(40));
}

#[test]
fn a_single_file_cue_gives_the_same_tracks() {
    let dir = TempDir::new();
    let _ = dir.write("disc.bin", &whole_image());
    let sheet = dir.write(
        "disc.cue",
        b"FILE \"DISC.BIN\" BINARY\n TRACK 01 MODE2/2352\n  INDEX 01 00:00:00\n TRACK 02 AUDIO\n  \
          PREGAP 00:02:00\n  INDEX 01 00:00:20\n TRACK 03 AUDIO\n  INDEX 01 00:00:23\n",
    );
    assert_contents(&Disc::open(&sheet).unwrap());
}

#[test]
fn a_cue_with_a_file_per_track_gives_the_same_tracks() {
    let dir = TempDir::new();
    let _ = dir.write("track 1.bin", &user_data());
    let silence = vec![0; RAW_SECTOR_BYTES * PREGAP as usize];
    let _ = dir.write("track 2.bin", &[silence, audio(1)].concat());
    let _ = dir.write("track 3.bin", &audio(2));
    let sheet = dir.write(
        "disc.cue",
        b"FILE \"track 1.bin\" BINARY\n TRACK 01 MODE1/2048\n  INDEX 01 00:00:00\n\
          FILE \"track 2.bin\" BINARY\n TRACK 02 AUDIO\n  INDEX 00 00:00:00\n  INDEX 01 00:02:00\n\
          FILE \"track 3.bin\" BINARY\n TRACK 03 AUDIO\n  INDEX 01 00:00:00\n",
    );
    assert_contents(&Disc::open(&sheet).unwrap());
}

#[test]
fn a_stored_pregap_is_left_out_of_the_track_before_it() {
    let dir = TempDir::new();
    let _ = dir.write(
        "disc.bin",
        &[audio(1), vec![0; RAW_SECTOR_BYTES], audio(2)].concat(),
    );
    let sheet = dir.write(
        "disc.cue",
        b"FILE disc.bin BINARY\n TRACK 01 AUDIO\n  INDEX 01 00:00:00\n TRACK 02 AUDIO\n  \
          INDEX 00 00:00:03\n  INDEX 01 00:00:04\n",
    );
    let disc = Disc::open(&sheet).unwrap();
    assert_eq!(
        table(&disc),
        vec![(1, TrackKind::Audio, 0, 3), (2, TrackKind::Audio, 4, 3)]
    );
    assert!(disc.data_track().is_none());
    assert_eq!(read_all(disc.tracks()[0].open_audio().unwrap()), audio(1));
    assert_eq!(read_all(disc.tracks()[1].open_audio().unwrap()), audio(2));
}

#[test]
fn the_sector_header_overrules_the_mode_the_image_names() {
    let dir = TempDir::new();
    let user = user_data();
    let _ = dir.write("one.bin", &raw_mode1(&user));
    let _ = dir.write("two.bin", &raw_sectors(&user, 2));
    for (sheet, bin, named) in [
        ("a.cue", "one.bin", "MODE2/2352"),
        ("b.cue", "two.bin", "MODE1/2352"),
    ] {
        let text = format!("FILE {bin} BINARY\nTRACK 01 {named}\nINDEX 01 00:00:00\n");
        let disc = Disc::open(dir.write(sheet, text.as_bytes())).unwrap();
        assert_eq!(read_all(disc.tracks()[0].open_data().unwrap()), user, "{bin}");
    }
    let _ = dir.write("bare.bin", &vec![0; RAW_SECTOR_BYTES * 2]);
    let text = b"FILE bare.bin BINARY\nTRACK 01 MODE1/2352\nINDEX 01 00:00:00\n";
    let disc = Disc::open(dir.write("c.cue", text)).unwrap();
    assert!(matches!(disc.tracks()[0].open_data(), Err(Error::Image { .. })));
}

#[test]
fn images_that_cannot_be_read_are_errors() {
    let dir = TempDir::new();
    assert!(matches!(
        Disc::open(dir.path().join("disc.iso")),
        Err(Error::UnknownImage(_))
    ));
    assert!(matches!(
        Disc::open(dir.path().join("none.mds")),
        Err(Error::Io { .. })
    ));
    assert!(matches!(
        Disc::open(dir.write("junk.mds", b"junk")),
        Err(Error::Mds { .. })
    ));
    assert!(matches!(
        Disc::open(dir.write("junk.cue", b"TRACK 01 AUDIO")),
        Err(Error::Cue { .. })
    ));

    let alone = dir.write("alone.mds", &mds(&mds_entries()));
    assert!(matches!(Disc::open(&alone), Err(Error::Image { .. })));
    let mut short = whole_image();
    short.truncate(short.len() - 1);
    let _ = dir.write("alone.mdf", &short);
    let error = Disc::open(&alone).unwrap_err();
    assert!(error.to_string().contains("ends before track 3"), "{error}");

    let _ = dir.write("short.bin", &audio(1));
    for (name, text) in [
        (
            "missing.cue",
            "FILE gone.bin BINARY\nTRACK 01 AUDIO\nINDEX 01 00:00:00\n",
        ),
        (
            "wave.cue",
            "FILE short.bin WAVE\nTRACK 01 AUDIO\nINDEX 01 00:00:00\n",
        ),
        (
            "late.cue",
            "FILE short.bin BINARY\nTRACK 01 AUDIO\nINDEX 01 00:00:03\n",
        ),
        (
            "mixed.cue",
            "FILE short.bin BINARY\nTRACK 01 MODE1/2048\nINDEX 01 00:00:00\nTRACK 02 AUDIO\nINDEX 01 00:00:01\n",
        ),
    ] {
        let result = Disc::open(dir.write(name, text.as_bytes()));
        assert!(matches!(result, Err(Error::Image { .. })), "{name}: {result:?}");
    }
    let mode = "FILE short.bin BINARY\nTRACK 01 MODE2/2336\nINDEX 01 00:00:00\n";
    let result = Disc::open(dir.write("mode.cue", mode.as_bytes()));
    assert!(matches!(result, Err(Error::Cue { .. })), "{result:?}");
}
