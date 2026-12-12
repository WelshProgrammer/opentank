//! Unpacks the retail CD from a player's own image. The test is ignored unless asked for, and
//! takes the image from `OPENTANK_IMAGE`, the path of an `.mds` descriptor or a `.cue` sheet:
//!
//! ```sh
//! OPENTANK_IMAGE=/path/to/TANKTICS.mds cargo test -p tt-assets -- --ignored
//! ```
//!
//! The image may be of either pressing, the 1999 one or the 2000 one: both unpack to the same
//! files, in an order of their own. The 2000 pressing's files are checked by the MD5s its
//! cabinet records and then compared here with the retail release's known files; the 1999
//! pressing's are held to those known files by the unpack itself. Only names, sizes and hashes
//! are asserted; no game data lives here.

mod common;

use std::io::Read;

use common::assert_decodes_to;
use tt_assets::{FRAME_PATH, NoProgress, Release, known_file, track_path, unpack};
use tt_disc::bmp::Bitmap;
use tt_disc::disc::{Disc, Track};
use tt_disc::testutil::real::{self, Pressing};
use tt_formats::parallel;
use tt_formats::testutil::TempDir;

/// The files the unpack writes from either pressing, with their sizes, in the order the 2000
/// pressing's cabinet gives them.
const FILES: [(&str, u64); 18] = [
    ("usamap.txt", 2_004),
    ("data/tankdata.bin", 26_587_019),
    ("data/movies/exit.avi", 3_822_514),
    ("data/movies/dragon.avi", 11_449_262),
    ("data/movies/dmaman.avi", 4_040_878),
    ("data/movies/heli.avi", 5_883_630),
    ("data/movies/inter.avi", 3_829_902),
    ("data/movies/intro.avi", 21_824_110),
    ("data/movies/saucer.avi", 10_516_626),
    ("data/audio/modlose.wav", 493_048),
    ("data/audio/futwin.wav", 1_178_504),
    ("data/audio/medlose.wav", 346_936),
    ("data/audio/medwin.wav", 781_668),
    ("data/audio/futlose.wav", 471_180),
    ("data/audio/modwin.wav", 744_876),
    ("data/audio/prtheal.wav", 140_908),
    ("data/audio/stnlose.wav", 445_784),
    ("data/audio/stnwin.wav", 1_198_816),
];

/// The order the 1999 pressing's cabinet gives the same files.
const ORDER_OF_1999: [&str; 18] = [
    "usamap.txt",
    "data/tankdata.bin",
    "data/movies/intro.avi",
    "data/movies/dragon.avi",
    "data/movies/heli.avi",
    "data/movies/saucer.avi",
    "data/movies/exit.avi",
    "data/movies/dmaman.avi",
    "data/movies/inter.avi",
    "data/audio/stnlose.wav",
    "data/audio/stnwin.wav",
    "data/audio/medlose.wav",
    "data/audio/medwin.wav",
    "data/audio/modlose.wav",
    "data/audio/modwin.wav",
    "data/audio/futlose.wav",
    "data/audio/futwin.wav",
    "data/audio/prtheal.wav",
];

/// The original's settings file and its high score table, which the unpack leaves out.
const LEFT_OUT: [&str; 2] = ["tank.ini", "data/hstable"];

/// The disc's audio tracks: 2 to 12.
const AUDIO_TRACKS: usize = 11;

/// [`FILES`] in the order the unpack gives them for `pressing`.
fn files_of(pressing: Pressing) -> Vec<(&'static str, u64)> {
    match pressing {
        Pressing::Of2000 => FILES.to_vec(),
        Pressing::Of1999 => ORDER_OF_1999
            .iter()
            .map(|path| {
                *FILES
                    .iter()
                    .find(|(file, _)| file == path)
                    .expect("both pressings hold the same files")
            })
            .collect(),
    }
}

#[test]
#[ignore = "needs OPENTANK_IMAGE"]
fn the_retail_disc_unpacks_to_the_installed_game() {
    let dir = TempDir::new();
    let image = real::image();
    let unpacked = unpack(&image, dir.path(), &NoProgress).expect("the image unpacks");
    assert_eq!(unpacked.release, Some(Release::Retail));

    let files: Vec<(&str, u64)> = unpacked
        .files
        .iter()
        .map(|file| (file.path.as_str(), file.bytes))
        .collect();
    assert_eq!(files, files_of(real::pressing()));
    for file in &unpacked.files {
        let on_disk = std::fs::metadata(dir.path().join(&file.path)).expect("the file was written");
        assert_eq!(on_disk.len(), file.bytes, "{}", file.path);
    }
    for path in LEFT_OUT {
        assert!(!dir.path().join(path).exists(), "{path}");
    }
    let known = Release::Retail.files();
    for file in &unpacked.files {
        let listed = known_file(known, &file.path).unwrap_or_else(|| panic!("{} is a known file", file.path));
        assert!(listed.matches(file.bytes, &file.sha256), "{}", file.path);
    }
    assert_eq!(
        known.len(),
        unpacked.files.len() + 1,
        "the known files are the ones unpacked and the program"
    );
    let frame = unpacked.frame.as_ref().expect("the frame is written");
    assert_eq!(frame.path, FRAME_PATH);
    let bytes = std::fs::read(dir.path().join(FRAME_PATH)).expect("the frame was written");
    let bitmap = Bitmap::parse(&bytes).expect("the frame is an 8-bit bitmap");
    assert_eq!((bitmap.width, bitmap.height), (640, 480));
    let colour = |x: usize, y: usize| bitmap.colours[usize::from(bitmap.pixels[y * 640 + x])];
    assert_eq!(colour(320, 240), [0; 3], "the opening round the video is black");
    assert_ne!(colour(5, 240), [0; 3], "the panels down the sides are not");

    let disc = Disc::open(&image).expect("the image opens");
    let tracks: Vec<&Track> = disc.audio_tracks().collect();
    assert_eq!(tracks.len(), AUDIO_TRACKS);
    let paths: Vec<&str> = unpacked.tracks.iter().map(|file| file.path.as_str()).collect();
    let expected: Vec<String> = tracks.iter().map(|track| track_path(track.number())).collect();
    assert_eq!(paths, expected);
    let decoded = parallel::try_map(&tracks, |index, track| {
        let mut samples = Vec::new();
        let mut reader = track.open_audio().map_err(|error| error.to_string())?;
        reader
            .read_to_end(&mut samples)
            .map_err(|error| error.to_string())?;
        let file = &unpacked.tracks[index];
        assert!(file.bytes < samples.len() as u64, "{}", file.path);
        assert_decodes_to(&dir.path().join(&file.path), &samples);
        Ok::<_, String>(())
    });
    assert_eq!(decoded.map(|tracks| tracks.len()), Ok(AUDIO_TRACKS));
}
