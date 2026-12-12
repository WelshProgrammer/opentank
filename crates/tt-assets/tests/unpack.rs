//! Unpacks synthetic images built in code: a small cabinet inside a small ISO 9660 volume, laid
//! out as either pressing of the CD lays it out, with two audio tracks after it. None of it is
//! game data.

mod common;

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use common::assert_decodes_to;

use sha2::{Digest as _, Sha256};
use tt_assets::{
    Error, FRAME_PATH, KnownFile, NoProgress, Progress, Unpacked, is_mounted_cd, track_path, unpack,
    unpack_against, unpack_folder, unpack_folder_against,
};
use tt_disc::bmp::Bitmap;
use tt_disc::cabinet::Build;
use tt_disc::disc::{DATA_SECTOR_BYTES, RAW_SECTOR_BYTES};
use tt_disc::testutil::{
    CabinetComponent, CabinetFile, CabinetSpec, MdsEntry, cabinet_with_components, iso, mds, pattern,
    raw_mode1,
};
use tt_formats::hash::hex;
use tt_formats::testutil::TempDir;

const AUDIO_SECTORS: u32 = 4;
const PREGAP: u32 = 150;

fn tankdata() -> Vec<u8> {
    pattern(30_000)
}

fn audio(seed: usize) -> Vec<u8> {
    pattern(RAW_SECTOR_BYTES * AUDIO_SECTORS as usize + seed)[seed..].to_vec()
}

type Groups<'a> = [(&'a str, &'a [CabinetFile<'a>])];

const fn component<'a>(name: &'a str, destination: &'a str, groups: &'a [&'a str]) -> CabinetComponent<'a> {
    CabinetComponent {
        name,
        destination,
        groups,
    }
}

/// Components that install the groups of [`game_groups`] the way the game's installer does, one
/// that installs outside the game's folder and one whose group the game's installer does not
/// have.
const COMPONENTS: [CabinetComponent<'static>; 8] = [
    component("Program Files", "<TARGETDIR>", &["Root files"]),
    component("Data", "<TARGETDIR>\\data", &["Data root"]),
    component("Data\\movies", "<TARGETDIR>\\data\\movies", &["Data movies"]),
    component(
        "Data\\audio",
        "<TARGETDIR>\\data\\audio",
        &["Data audio", "Data root"],
    ),
    component("Uninstall", "<TARGETDIR>\\Uninstall", &["Uninstall"]),
    component("Uncompressed", "<TARGETDIR>", &["Uncompressed"]),
    component("System", "<WINSYSDIR>", &["Drivers"]),
    component("Extras", "<TARGETDIR>\\extras", &["Extras"]),
];

fn game_groups(tankdata: &[u8]) -> Vec<(&str, Vec<CabinetFile<'_>>)> {
    vec![
        ("Data movies", vec![CabinetFile::packed("intro.avi", b"a movie")]),
        (
            "Data root",
            vec![
                CabinetFile::packed("tankdata.bin", tankdata),
                CabinetFile::packed("hstable", b"scores"),
            ],
        ),
        ("Data audio", vec![CabinetFile::packed("win.wav", b"a jingle")]),
        (
            "Uninstall",
            vec![
                CabinetFile::packed("remove.exe", b"an uninstaller"),
                CabinetFile::packed("remove.dat", b"its list"),
            ],
        ),
        (
            "Root files",
            vec![
                CabinetFile::packed("tank.ini", b"[WORLD]"),
                CabinetFile::packed("game.exe", b"a program"),
                CabinetFile::packed("sound.DLL", b"a library"),
                CabinetFile::packed("keys.txt", b"a key map"),
                CabinetFile::placeholder("saves"),
            ],
        ),
        ("Uncompressed", vec![CabinetFile::outside("manual.pdf", 99)]),
        ("Drivers", vec![CabinetFile::packed("driver.sys", b"a driver")]),
        ("Extras", vec![CabinetFile::packed("extra.txt", b"an extra")]),
    ]
}

/// The components of [`first_pressing_groups`], as the 1999 pressing's game cabinet has them.
const FIRST_PRESSING_COMPONENTS: [CabinetComponent<'static>; 3] = [
    component("Program Files", "<TARGETDIR>", &["Program Executable Files"]),
    component("Uninstaller Files", "<TARGETDIR>\\Uninstall", &["InstallerDLLs"]),
    component("InstallerEreg", "<TARGETDIR>\\Ereg", &["InstallerEreg"]),
];

/// The files of [`game_groups`] as the 1999 pressing's game cabinet groups them: one group for
/// the game, its files in their own folders, with a readme and without `tank.ini` and
/// `hstable`, which that pressing keeps in another cabinet.
fn first_pressing_groups(tankdata: &[u8]) -> Vec<(&str, Vec<CabinetFile<'_>>)> {
    vec![
        (
            "Program Executable Files",
            vec![
                CabinetFile::packed("sound.DLL", b"a library"),
                CabinetFile::packed("readme.txt", b"read me"),
                CabinetFile::packed("game.exe", b"a program"),
                CabinetFile::packed("keys.txt", b"a key map"),
                CabinetFile::packed("tankdata.bin", tankdata).in_directory("data"),
                CabinetFile::packed("intro.avi", b"a movie").in_directory("data\\movies"),
                CabinetFile::packed("win.wav", b"a jingle").in_directory("data\\audio"),
                CabinetFile::placeholder("saves"),
            ],
        ),
        (
            "InstallerEreg",
            vec![CabinetFile::packed("register.dat", b"a form")],
        ),
        (
            "InstallerDLLs",
            vec![
                CabinetFile::packed("remove.exe", b"an uninstaller"),
                CabinetFile::packed("remove.dat", b"its list"),
            ],
        ),
    ]
}

/// The files an image of the 1999 layout is checked against: each installed path with the
/// length and the SHA-256 of its contents.
struct Known(Vec<(&'static str, u64, String)>);

impl Known {
    fn of(files: &[(&'static str, &[u8])]) -> Self {
        Self(
            files
                .iter()
                .map(|(path, contents)| (*path, contents.len() as u64, hex(&Sha256::digest(contents))))
                .collect(),
        )
    }

    fn files(&self) -> Vec<KnownFile<'_>> {
        self.0
            .iter()
            .map(|(path, bytes, sha256)| KnownFile {
                path,
                bytes: *bytes,
                sha256,
            })
            .collect()
    }
}

/// The files the unpack writes from [`first_pressing_groups`], and `program` as the game's
/// program.
fn first_pressing_known(tankdata: &[u8], program: &[u8]) -> Known {
    Known::of(&[
        ("tanktics.exe", program),
        ("keys.txt", b"a key map"),
        ("data/tankdata.bin", tankdata),
        ("data/movies/intro.avi", b"a movie"),
        ("data/audio/win.wav", b"a jingle"),
    ])
}

/// The cabinet of `groups` as the 1999 pressing has it: one file with its header at the front
/// and no checksums.
fn one_file(groups: &Groups<'_>) -> Vec<u8> {
    CabinetSpec {
        build: Build::Plain,
        groups,
        components: &FIRST_PRESSING_COMPONENTS,
    }
    .one_file()
}

/// The user data of a data track laid out as the 1999 pressing's: the cabinet of `groups` in
/// one file.
fn first_pressing_track(groups: &Groups<'_>) -> Vec<u8> {
    let game = one_file(groups);
    let mut image = iso(
        "SYNTHETIC",
        &[("Install/data1.cab", &game), ("autorun.inf", b"[autorun]")],
        true,
    );
    image.resize(image.len().next_multiple_of(DATA_SECTOR_BYTES), 0);
    image
}

/// The user data of a data track holding `groups` as the installer's cabinet.
fn data_track(groups: &Groups<'_>) -> Vec<u8> {
    data_track_with(groups, &COMPONENTS)
}

fn data_track_with(groups: &Groups<'_>, components: &[CabinetComponent<'_>]) -> Vec<u8> {
    let (header, volume) = cabinet_with_components(groups, components);
    let mut image = iso(
        "SYNTHETIC",
        &[
            ("Install/data1.hdr", &header),
            ("Install/data1.cab", &volume),
            ("autorun.inf", b"[autorun]"),
        ],
        true,
    );
    image.resize(image.len().next_multiple_of(DATA_SECTOR_BYTES), 0);
    image
}

/// Writes an MDS image of `user` and two audio tracks into `dir` and returns the descriptor.
fn write_mds(dir: &TempDir, user: &[u8]) -> PathBuf {
    let data_sectors = u32::try_from(user.len() / DATA_SECTOR_BYTES).unwrap();
    let raw = RAW_SECTOR_BYTES as u64;
    let track = |number: u8, before: u32| MdsEntry {
        number,
        audio: true,
        start_sector: data_sectors + PREGAP + before,
        start_offset: u64::from(data_sectors + before) * raw,
        sectors: AUDIO_SECTORS,
    };
    let entries = [
        MdsEntry {
            number: 1,
            audio: false,
            start_sector: 0,
            start_offset: 0,
            sectors: data_sectors,
        },
        track(2, 0),
        track(3, AUDIO_SECTORS),
    ];
    let _ = dir.write("game.mdf", &[raw_mode1(user), audio(1), audio(2)].concat());
    dir.write("game.mds", &mds(&entries))
}

/// Writes a cue sheet with one file per track for the same disc into `dir`.
fn write_cue(dir: &TempDir, user: &[u8]) -> PathBuf {
    let _ = dir.write("t1.bin", user);
    let _ = dir.write("t2.bin", &audio(1));
    let _ = dir.write("t3.bin", &audio(2));
    dir.write(
        "game.cue",
        b"FILE t1.bin BINARY\n TRACK 01 MODE1/2048\n  INDEX 01 00:00:00\n\
          FILE t2.bin BINARY\n TRACK 02 AUDIO\n  PREGAP 00:02:00\n  INDEX 01 00:00:00\n\
          FILE t3.bin BINARY\n TRACK 03 AUDIO\n  INDEX 01 00:00:00\n",
    )
}

fn borrowed<'a>(groups: &'a [(&'a str, Vec<CabinetFile<'a>>)]) -> Vec<(&'a str, &'a [CabinetFile<'a>])> {
    groups
        .iter()
        .map(|(name, files)| (*name, files.as_slice()))
        .collect()
}

fn read(output: &Path, path: &str) -> Vec<u8> {
    std::fs::read(output.join(path)).unwrap_or_else(|error| panic!("{path}: {error}"))
}

/// Whether a file still being written was left in `output` or its `data` folder.
fn has_partial_files(output: &Path) -> bool {
    [output.to_owned(), output.join("data")]
        .iter()
        .flat_map(std::fs::read_dir)
        .flatten()
        .filter_map(Result::ok)
        .any(|entry| {
            entry
                .path()
                .extension()
                .is_some_and(|extension| extension == "part")
        })
}

fn assert_unpacked(output: &Path, unpacked: &Unpacked) {
    let paths: Vec<&str> = unpacked.files.iter().map(|file| file.path.as_str()).collect();
    assert_eq!(
        paths,
        [
            "data/movies/intro.avi",
            "data/tankdata.bin",
            "data/audio/win.wav",
            "keys.txt"
        ]
    );
    assert_eq!(read(output, "keys.txt"), b"a key map");
    assert_eq!(read(output, "data/tankdata.bin"), tankdata());
    assert_eq!(read(output, "data/movies/intro.avi"), b"a movie");
    assert_eq!(read(output, "data/audio/win.wav"), b"a jingle");
    assert_eq!(unpacked.files[1].bytes, 30_000);
    for left_out in [
        "game.exe",
        "sound.DLL",
        "remove.exe",
        "remove.dat",
        "Uninstall",
        "extras",
        "manual.pdf",
        "saves",
        "driver.sys",
        "tank.ini",
        "data/hstable",
        "data/audio/hstable",
    ] {
        assert!(!output.join(left_out).exists(), "{left_out}");
    }
    assert_eq!(unpacked.release, None);

    let tracks: Vec<&str> = unpacked.tracks.iter().map(|file| file.path.as_str()).collect();
    assert_eq!(tracks, [track_path(2), track_path(3)]);
    for (number, seed) in [(2, 1), (3, 2)] {
        assert_decodes_to(&output.join(track_path(number)), &audio(seed));
    }
    assert!(!has_partial_files(output));
}

#[test]
fn an_mds_image_and_a_cue_image_unpack_to_the_same_files() {
    let dir = TempDir::new();
    let tankdata = tankdata();
    let groups = game_groups(&tankdata);
    let user = data_track(&borrowed(&groups));

    let from_mds = dir.path().join("from mds");
    let unpacked = unpack(&write_mds(&dir, &user), &from_mds, &NoProgress).unwrap();
    assert_unpacked(&from_mds, &unpacked);

    let from_cue = dir.path().join("from cue");
    let again = unpack(&write_cue(&dir, &user), &from_cue, &NoProgress).unwrap();
    assert_unpacked(&from_cue, &again);
    assert_eq!(unpacked, again);
}

#[derive(Default)]
struct Counted {
    total: AtomicU64,
    written: AtomicU64,
    ended: AtomicBool,
}

impl Progress for Counted {
    fn begin(&self, bytes: u64) {
        self.total.store(bytes, Ordering::Relaxed);
    }

    fn wrote(&self, _path: &str, bytes: u64) {
        self.written.fetch_add(bytes, Ordering::Relaxed);
    }

    fn end(&self) {
        self.ended.store(true, Ordering::Relaxed);
    }
}

#[test]
fn progress_adds_up_to_the_total_announced() {
    let dir = TempDir::new();
    let tankdata = tankdata();
    let groups = game_groups(&tankdata);
    let image = write_mds(&dir, &data_track(&borrowed(&groups)));
    let progress = Counted::default();
    unpack(&image, &dir.path().join("out"), &progress).unwrap();
    let total = progress.total.into_inner();
    assert!(total > 30_000);
    assert_eq!(progress.written.into_inner(), total);
    assert!(progress.ended.into_inner());
}

/// Writes the cabinet of `groups` into `cd` as a mounted CD shows it, with the folder and
/// file names in the case each part of `names` gives.
fn write_mounted(cd: &Path, groups: &Groups<'_>, names: [&str; 3]) {
    let (header, volume) = cabinet_with_components(groups, &COMPONENTS);
    let [folder, header_name, volume_name] = names;
    std::fs::create_dir_all(cd.join(folder)).unwrap();
    std::fs::write(cd.join(folder).join(header_name), header).unwrap();
    std::fs::write(cd.join(folder).join(volume_name), volume).unwrap();
    std::fs::write(cd.join("autorun.inf"), b"[autorun]").unwrap();
}

#[test]
fn a_mounted_cd_unpacks_to_the_image_files_without_the_music() {
    let dir = TempDir::new();
    let tankdata = tankdata();
    let groups = game_groups(&tankdata);
    let from_image = unpack(
        &write_mds(&dir, &data_track(&borrowed(&groups))),
        &dir.path().join("from image"),
        &NoProgress,
    )
    .unwrap();

    for names in [
        ["Install", "data1.hdr", "data1.cab"],
        ["INSTALL", "DATA1.HDR", "DATA1.CAB"],
        ["install", "Data1.Hdr", "data1.CAB"],
    ] {
        let cd = dir.path().join(format!("cd {}", names.concat()));
        write_mounted(&cd, &borrowed(&groups), names);
        assert!(is_mounted_cd(&cd), "{names:?}");
        let output = dir.path().join(format!("from {}", names.concat()));
        let progress = Counted::default();
        let unpacked = unpack_folder(&cd, &output, &progress).unwrap();
        assert_eq!(unpacked.files, from_image.files, "{names:?}");
        assert_eq!(unpacked.frame, from_image.frame, "{names:?}");
        assert_eq!(unpacked.release, from_image.release, "{names:?}");
        assert!(unpacked.tracks.is_empty(), "{names:?}");
        assert!(!output.join("cd").exists(), "{names:?}");
        assert_eq!(read(&output, "data/tankdata.bin"), tankdata);
        assert_eq!(progress.written.into_inner(), progress.total.into_inner());
        assert!(!has_partial_files(&output));
    }
}

#[test]
fn a_folder_without_the_cabinet_is_no_mounted_cd() {
    let dir = TempDir::new();
    assert!(!is_mounted_cd(dir.path()));
    let result = unpack_folder(dir.path(), &dir.path().join("out"), &NoProgress);
    assert!(matches!(result, Err(Error::NotTanktics(_))), "{result:?}");

    std::fs::create_dir_all(dir.path().join("Install/data1.cab")).unwrap();
    std::fs::write(dir.path().join("Install/data1.hdr"), b"a header").unwrap();
    assert!(!is_mounted_cd(dir.path()));
    assert!(!is_mounted_cd(&dir.path().join("missing")));
}

#[test]
fn a_disc_without_the_game_is_refused() {
    let dir = TempDir::new();
    let mut other = iso("OTHER", &[("readme.txt", b"hello")], true);
    other.resize(other.len().next_multiple_of(DATA_SECTOR_BYTES), 0);
    let result = unpack(&write_mds(&dir, &other), &dir.path().join("out"), &NoProgress);
    assert!(matches!(result, Err(Error::NotTanktics(_))), "{result:?}");

    let dir = TempDir::new();
    let groups: Vec<(&str, Vec<CabinetFile<'_>>)> =
        vec![("Root files", vec![CabinetFile::packed("a.txt", b"a")])];
    let image = write_mds(&dir, &data_track(&borrowed(&groups)));
    let result = unpack(&image, &dir.path().join("out"), &NoProgress);
    assert!(matches!(result, Err(Error::NotTanktics(_))), "{result:?}");
}

#[test]
fn a_cabinet_file_that_would_leave_the_output_folder_is_refused() {
    let dir = TempDir::new();
    let tankdata = tankdata();
    let mut groups = game_groups(&tankdata);
    groups[1].1.push(CabinetFile::packed("..\\escaped.bin", b"out"));
    let image = write_mds(&dir, &data_track(&borrowed(&groups)));
    let output = dir.path().join("out");
    let result = unpack(&image, &output, &NoProgress);
    assert!(matches!(result, Err(Error::UnsafeName(_))), "{result:?}");
    assert!(!output.exists());
    assert!(!dir.path().join("escaped.bin").exists());
}

#[test]
fn a_component_that_would_leave_the_output_folder_is_refused() {
    let dir = TempDir::new();
    let tankdata = tankdata();
    let groups = game_groups(&tankdata);
    let components = [component("Data", "<TARGETDIR>\\..\\elsewhere", &["Data root"])];
    let image = write_mds(&dir, &data_track_with(&borrowed(&groups), &components));
    let output = dir.path().join("out");
    let result = unpack(&image, &output, &NoProgress);
    assert!(matches!(result, Err(Error::UnsafeName(_))), "{result:?}");
    assert!(!output.exists());
    assert!(!dir.path().join("elsewhere").exists());
}

#[test]
fn a_component_naming_a_missing_file_group_is_refused() {
    let dir = TempDir::new();
    let tankdata = tankdata();
    let groups = game_groups(&tankdata);
    let components = [component("Data", "<TARGETDIR>", &["No such group"])];
    let image = write_mds(&dir, &data_track_with(&borrowed(&groups), &components));
    let result = unpack(&image, &dir.path().join("out"), &NoProgress);
    assert!(matches!(result, Err(Error::NotTanktics(_))), "{result:?}");
}

#[test]
fn a_damaged_cabinet_leaves_no_half_written_file() {
    let dir = TempDir::new();
    let tankdata = tankdata();
    let groups = game_groups(&tankdata);
    let mut user = data_track(&borrowed(&groups));
    let needle = &cabinet_with_components(&borrowed(&groups), &COMPONENTS).1[600..640];
    let at = user
        .windows(needle.len())
        .position(|window| window == needle)
        .unwrap();
    user[at + 10] ^= 255;
    let output = dir.path().join("out");
    let result = unpack(&write_mds(&dir, &user), &output, &NoProgress);
    assert!(matches!(result, Err(Error::Cabinet(_))), "{result:?}");
    assert!(!has_partial_files(&output));
}

#[test]
fn the_frame_round_the_movies_comes_from_bitmap_122_of_the_program() {
    let mut dib = Vec::new();
    for value in [40_u32, 2, 1] {
        dib.extend(value.to_le_bytes());
    }
    dib.extend([1, 0, 8, 0]);
    for value in [0_u32, 0, 0, 0, 2, 0] {
        dib.extend(value.to_le_bytes());
    }
    dib.extend([10, 20, 30, 0, 40, 50, 60, 0, 1, 0, 0, 0]);
    let program = tt_disc::pe::build::image(false, &[(121, b"other"), (122, &dib)]);
    let tankdata = tankdata();
    for (name, contents) in [
        ("TANKTICS.EXE", program.as_slice()),
        ("tanktics.exe", b"not a program"),
    ] {
        let dir = TempDir::new();
        let mut groups = game_groups(&tankdata);
        let root = groups
            .iter_mut()
            .find(|(group, _)| *group == "Root files")
            .unwrap();
        root.1.push(CabinetFile::packed(name, contents));
        let image = write_mds(&dir, &data_track(&borrowed(&groups)));
        let output = dir.path().join("out");
        let unpacked = unpack(&image, &output, &NoProgress).unwrap();
        assert!(!output.join(name).exists());
        if contents == program {
            let frame = unpacked.frame.unwrap();
            assert_eq!(frame.path, FRAME_PATH);
            let bitmap = Bitmap::parse(&read(&output, FRAME_PATH)).unwrap();
            assert_eq!((bitmap.width, bitmap.height, bitmap.pixels), (2, 1, vec![1, 0]));
            assert_eq!(bitmap.colours, [[30, 20, 10], [60, 50, 40]]);
        } else {
            let reason = unpacked.frame.unwrap_err();
            assert!(reason.contains("not a Portable Executable"), "{reason}");
            assert!(!output.join(FRAME_PATH).exists());
        }
    }
    let dir = TempDir::new();
    let groups = game_groups(&tankdata);
    let unpacked = unpack(
        &write_mds(&dir, &data_track(&borrowed(&groups))),
        &dir.path().join("out"),
        &NoProgress,
    );
    assert!(unpacked.unwrap().frame.is_err());
}

/// The path, length and hash of each file, in order of path.
fn by_path(unpacked: &Unpacked) -> Vec<&tt_assets::UnpackedFile> {
    let mut files: Vec<_> = unpacked.files.iter().collect();
    files.sort_unstable_by(|a, b| a.path.cmp(&b.path));
    files
}

/// The names in `folder` as the file system has them.
fn names_in(folder: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(folder)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort_unstable();
    names
}

#[test]
fn the_1999_layout_unpacks_to_the_files_of_the_2000_layout() {
    let dir = TempDir::new();
    let tankdata = tankdata();
    let later = game_groups(&tankdata);
    let from_later = unpack(
        &write_mds(&dir, &data_track(&borrowed(&later))),
        &dir.path().join("later"),
        &NoProgress,
    )
    .unwrap();

    let first = first_pressing_groups(&tankdata);
    let known = first_pressing_known(&tankdata, b"");
    let user = first_pressing_track(&borrowed(&first));
    let output = dir.path().join("first");
    let progress = Counted::default();
    let unpacked = unpack_against(&write_cue(&dir, &user), &output, &known.files(), &progress).unwrap();

    let paths: Vec<&str> = unpacked.files.iter().map(|file| file.path.as_str()).collect();
    insta::assert_snapshot!(paths.join("\n"), @"
    keys.txt
    data/tankdata.bin
    data/movies/intro.avi
    data/audio/win.wav
    ");
    assert_eq!(by_path(&unpacked), by_path(&from_later));
    assert_eq!(unpacked.tracks, from_later.tracks);
    assert_eq!(names_in(&output), ["cd", "data", "keys.txt"]);
    assert_eq!(
        names_in(&output.join("data")),
        ["audio", "movies", "tankdata.bin"]
    );
    assert_eq!(progress.written.into_inner(), progress.total.into_inner());
    assert!(!has_partial_files(&output));
}

#[test]
fn the_settings_and_the_high_score_table_are_left_out_of_either_layout() {
    let dir = TempDir::new();
    let tankdata = tankdata();
    let mut first = first_pressing_groups(&tankdata);
    first[0].1.extend([
        CabinetFile::packed("Tank.ini", b"[WORLD]"),
        CabinetFile::packed("HSTABLE", b"scores").in_directory("data"),
    ]);
    let later = game_groups(&tankdata);
    let known = first_pressing_known(&tankdata, b"");
    let images = [
        write_cue(&dir, &first_pressing_track(&borrowed(&first))),
        write_mds(&dir, &data_track(&borrowed(&later))),
    ];
    for image in images {
        let output = dir.path().join("out");
        let unpacked = unpack_against(&image, &output, &known.files(), &NoProgress).unwrap();
        assert_eq!(unpacked.files.len(), 4, "{}", image.display());
        assert_eq!(names_in(&output), ["cd", "data", "keys.txt"]);
        assert_eq!(
            names_in(&output.join("data")),
            ["audio", "movies", "tankdata.bin"]
        );
        std::fs::remove_dir_all(&output).unwrap();
    }
}

#[test]
fn a_mounted_cd_of_the_1999_layout_unpacks_without_a_header_file() {
    let dir = TempDir::new();
    let tankdata = tankdata();
    let first = first_pressing_groups(&tankdata);
    let cd = dir.path().join("cd");
    std::fs::create_dir_all(cd.join("INSTALL")).unwrap();
    std::fs::write(cd.join("INSTALL/DATA1.CAB"), one_file(&borrowed(&first))).unwrap();
    assert!(is_mounted_cd(&cd));
    let known = first_pressing_known(&tankdata, b"");
    let output = dir.path().join("out");
    let unpacked = unpack_folder_against(&cd, &output, &known.files(), &NoProgress).unwrap();
    assert_eq!(unpacked.files.len(), 4);
    assert_eq!(unpacked.tracks.len(), 0);
    assert_eq!(read(&output, "data/tankdata.bin"), tankdata);
    assert_eq!(read(&output, "keys.txt"), b"a key map");
}

#[test]
fn a_cabinet_with_no_header_anywhere_is_refused() {
    let dir = TempDir::new();
    let tankdata = tankdata();
    let groups = game_groups(&tankdata);
    let (_, volume) = cabinet_with_components(&borrowed(&groups), &COMPONENTS);
    let cd = dir.path().join("cd");
    std::fs::create_dir_all(cd.join("Install")).unwrap();
    std::fs::write(cd.join("Install/data1.cab"), volume).unwrap();
    assert!(!is_mounted_cd(&cd));
    let error = unpack_folder(&cd, &dir.path().join("out"), &NoProgress).unwrap_err();
    assert_eq!(
        error.to_string(),
        "the image is not the Tanktics CD: Install/data1.cab carries no header and has no .hdr file beside it"
    );
}

#[test]
fn a_cabinet_folder_that_would_leave_the_output_folder_is_refused() {
    let dir = TempDir::new();
    let tankdata = tankdata();
    let mut first = first_pressing_groups(&tankdata);
    first[0]
        .1
        .push(CabinetFile::packed("escaped.bin", b"out").in_directory("data\\..\\.."));
    let known = first_pressing_known(&tankdata, b"");
    let user = first_pressing_track(&borrowed(&first));
    let output = dir.path().join("out");
    let result = unpack_against(&write_mds(&dir, &user), &output, &known.files(), &NoProgress);
    assert!(matches!(result, Err(Error::UnsafeName(_))), "{result:?}");
    assert!(!output.exists());
    assert!(!dir.path().join("escaped.bin").exists());
}

#[test]
fn the_frame_comes_from_the_program_of_the_1999_layout() {
    let mut dib = Vec::new();
    for value in [40_u32, 1, 1] {
        dib.extend(value.to_le_bytes());
    }
    dib.extend([1, 0, 8, 0]);
    for value in [0_u32, 0, 0, 0, 1, 0] {
        dib.extend(value.to_le_bytes());
    }
    dib.extend([10, 20, 30, 0, 0, 0, 0, 0]);
    let program = tt_disc::pe::build::image(false, &[(122, &dib)]);
    let dir = TempDir::new();
    let tankdata = tankdata();
    let mut first = first_pressing_groups(&tankdata);
    first[0].1.push(CabinetFile::packed("tanktics.exe", &program));
    let known = first_pressing_known(&tankdata, &program);
    let image = write_mds(&dir, &first_pressing_track(&borrowed(&first)));
    let output = dir.path().join("out");
    let unpacked = unpack_against(&image, &output, &known.files(), &NoProgress).unwrap();
    assert_eq!(unpacked.frame.unwrap().path, FRAME_PATH);
    let bitmap = Bitmap::parse(&read(&output, FRAME_PATH)).unwrap();
    assert_eq!((bitmap.width, bitmap.height), (1, 1));
    assert!(!output.join("tanktics.exe").exists());

    let other = first_pressing_known(&tankdata, b"some other program");
    let output = dir.path().join("other program");
    let result = unpack_against(&image, &output, &other.files(), &NoProgress);
    assert!(
        matches!(&result, Err(Error::Mismatch { path, .. }) if path == "tanktics.exe"),
        "{result:?}"
    );
    assert!(!output.join(FRAME_PATH).exists());

    let unlisted = Known(known.0.iter().skip(1).cloned().collect());
    let result = unpack_against(
        &image,
        &dir.path().join("unlisted program"),
        &unlisted.files(),
        &NoProgress,
    );
    assert!(
        matches!(&result, Err(Error::Unchecked(path)) if path == "tanktics.exe"),
        "{result:?}"
    );
}

#[test]
fn a_file_with_no_checksum_that_differs_from_the_known_one_is_refused_and_not_left_behind() {
    let tankdata = tankdata();
    let first = first_pressing_groups(&tankdata);
    let mut one_byte_off = tankdata.clone();
    one_byte_off[20_000] ^= 1;
    for other in [&one_byte_off[..], &tankdata[..29_999]] {
        let dir = TempDir::new();
        let known = first_pressing_known(other, b"");
        let image = write_mds(&dir, &first_pressing_track(&borrowed(&first)));
        let output = dir.path().join("out");
        let error = unpack_against(&image, &output, &known.files(), &NoProgress).unwrap_err();
        assert!(
            matches!(&error, Error::Mismatch { path, .. } if path == "data/tankdata.bin"),
            "{error:?}"
        );
        assert_eq!(
            error.to_string(),
            format!(
                "data/tankdata.bin (30000 bytes, SHA-256 {}) matches neither a checksum, since the \
                 cabinet records none, nor the known release: the image is damaged or holds a release \
                 that is not supported",
                hex(&Sha256::digest(&tankdata))
            )
        );
        assert!(!output.join("data/tankdata.bin").exists());
        assert!(!has_partial_files(&output));
    }
}

#[test]
fn a_file_with_no_checksum_that_the_known_files_lack_is_refused_before_anything_is_written() {
    let dir = TempDir::new();
    let tankdata = tankdata();
    let first = first_pressing_groups(&tankdata);
    let image = write_mds(&dir, &first_pressing_track(&borrowed(&first)));
    let known = first_pressing_known(&tankdata, b"");
    let without_movie = Known(
        known
            .0
            .iter()
            .filter(|(path, ..)| *path != "data/movies/intro.avi")
            .cloned()
            .collect(),
    );
    let output = dir.path().join("out");
    let error = unpack_against(&image, &output, &without_movie.files(), &NoProgress).unwrap_err();
    assert!(
        matches!(&error, Error::Unchecked(path) if path == "data/movies/intro.avi"),
        "{error:?}"
    );
    assert_eq!(
        error.to_string(),
        "data/movies/intro.avi has no checksum in the cabinet and is not a file of the known release, \
         so its contents cannot be checked"
    );
    assert!(!output.exists());

    let result = unpack(&image, &output, &NoProgress);
    assert!(
        matches!(&result, Err(Error::Unchecked(path)) if path == "keys.txt"),
        "the retail release has no such file: {result:?}"
    );
    assert!(!output.exists());
}

#[test]
fn a_cabinet_that_records_checksums_is_not_held_to_the_known_files() {
    let dir = TempDir::new();
    let tankdata = tankdata();
    let later = game_groups(&tankdata);
    let image = write_mds(&dir, &data_track(&borrowed(&later)));
    let unpacked = unpack_against(&image, &dir.path().join("out"), &[], &NoProgress).unwrap();
    assert_unpacked(&dir.path().join("out"), &unpacked);
}
