use std::path::Path;

use tt_formats::testutil::TempDir;

use super::*;
use crate::cabinet::Build;
use crate::disc::Disc;
use crate::testutil::{CabinetFile, CabinetSpec, iso};

const FILES: [CabinetFile<'static>; 2] = [
    CabinetFile::packed("pack.bin", b"a pack").in_directory("data"),
    CabinetFile::plain("notes.txt", b"plain text"),
];

const fn spec(build: Build) -> CabinetSpec<'static> {
    CabinetSpec {
        build,
        groups: &[("Game", &FILES)],
        components: &[],
    }
}

fn write(path: &Path, bytes: &[u8]) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, bytes).unwrap();
}

fn contents<S: Source>(game: &GameCabinet<'_, S>) -> Vec<Vec<u8>> {
    game.cabinet()
        .files()
        .iter()
        .map(|file| {
            let mut out = Vec::new();
            game.extract(file, &mut out).unwrap();
            out
        })
        .collect()
}

const CONTENTS: [&[u8]; 2] = [b"a pack", b"plain text"];

#[test]
fn a_mounted_cd_gives_the_cabinet_in_either_layout() {
    let dir = TempDir::new();
    let (header, volume) = spec(Build::Checksummed).two_files();
    let later = dir.path().join("later");
    write(&later.join("INSTALL/DATA1.HDR"), &header);
    write(&later.join("INSTALL/Data1.Cab"), &volume);
    let first = dir.path().join("first");
    write(&first.join("install/DATA1.CAB"), &spec(Build::Plain).one_file());
    for (folder, build) in [(&later, Build::Checksummed), (&first, Build::Plain)] {
        let cd = Mounted::new(folder);
        assert!(GameCabinet::is_on(&cd), "{build:?}");
        let game = GameCabinet::open(&cd).unwrap();
        assert_eq!(game.cabinet().build(), build);
        assert_eq!(game.cabinet().files()[0].directory(), "data");
        assert_eq!(contents(&game), CONTENTS);
    }
}

#[test]
fn a_missing_volume_and_a_missing_header_are_told_apart() {
    let dir = TempDir::new();
    let cd = Mounted::new(dir.path());
    assert!(!GameCabinet::is_on(&cd));
    assert!(matches!(
        GameCabinet::open(&cd),
        Err(Error::Missing("Install/data1.cab"))
    ));

    write(&dir.path().join("Install/data1.hdr"), b"a header");
    std::fs::create_dir_all(dir.path().join("Install/data1.cab")).unwrap();
    assert!(matches!(GameCabinet::open(&cd), Err(Error::Missing(_))));
    std::fs::remove_dir(dir.path().join("Install/data1.cab")).unwrap();
    std::fs::remove_file(dir.path().join("Install/data1.hdr")).unwrap();

    let (header, volume) = spec(Build::Checksummed).two_files();
    write(&dir.path().join("Install/data1.cab"), &volume);
    assert!(!GameCabinet::is_on(&cd));
    let error = GameCabinet::open(&cd).unwrap_err();
    assert!(matches!(error, Error::NoHeader("Install/data1.cab")));
    assert_eq!(
        error.to_string(),
        "Install/data1.cab carries no header and has no .hdr file beside it"
    );

    write(&dir.path().join("Install/data1.hdr"), b"not a header");
    assert!(GameCabinet::is_on(&cd));
    assert!(matches!(GameCabinet::open(&cd), Err(Error::Cabinet(_))));
    write(&dir.path().join("Install/data1.hdr"), &header);
    assert_eq!(contents(&GameCabinet::open(&cd).unwrap()), CONTENTS);
}

#[test]
fn the_data_track_of_an_image_gives_the_cabinet() {
    let dir = TempDir::new();
    let joined = spec(Build::Plain).one_file();
    let user = iso("SYNTHETIC", &[("Install/data1.cab", &joined)], true);
    let _ = dir.write("t1.bin", &user);
    let sheet = dir.write(
        "game.cue",
        b"FILE t1.bin BINARY\n TRACK 01 MODE1/2048\n  INDEX 01 00:00:00\n",
    );
    let disc = Disc::open(sheet).unwrap();
    let source = DataTrack::read(disc.data_track().unwrap()).unwrap();
    assert_eq!(source.volume().id(), "SYNTHETIC");
    let game = GameCabinet::open(&source).unwrap();
    assert_eq!(game.cabinet().build(), Build::Plain);
    assert_eq!(contents(&game), CONTENTS);
    assert!(matches!(source.open("Install"), Ok(None)));
    assert!(matches!(source.open("Install/data1.hdr"), Ok(None)));
}
