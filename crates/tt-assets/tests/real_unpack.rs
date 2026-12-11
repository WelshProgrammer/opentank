//! Unpacks the retail CD from a player's own image. The test is ignored unless asked for, and
//! takes the image from `OPENTANK_IMAGE`, the path of an `.mds` descriptor or a `.cue` sheet:
//!
//! ```sh
//! OPENTANK_IMAGE=/path/to/TANKTICS.mds cargo test -p tt-assets -- --ignored
//! ```
//!
//! Only names, sizes and hashes are asserted; no game data lives here.

mod common;

use std::io::Read;

use common::assert_decodes_to;
use tt_assets::{FRAME_PATH, NoProgress, Release, track_path, unpack};
use tt_disc::bmp::Bitmap;
use tt_disc::disc::{Disc, Track};
use tt_disc::testutil::real;
use tt_formats::hash::hex;
use tt_formats::parallel;
use tt_formats::testutil::TempDir;

/// The files the unpack writes from the retail disc, in cabinet order, with their sizes.
const FILES: [(&str, u64); 20] = [
    ("usamap.txt", 2_004),
    ("tank.ini", 103),
    ("data/tankdata.bin", 26_587_019),
    ("data/hstable", 360_001),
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

/// The disc's audio tracks: 2 to 12.
const AUDIO_TRACKS: usize = 11;

const TANKDATA_SHA256: &str = "65e90b5f90706821a297b86010d70d7eabf01b66109f24f3026b83b275ca9f6f";
const HSTABLE_SHA256: &str = "f087ffb29050ff1a8af73339b78b6f0f1556775dea9942c5593c2a3e7783334d";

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
    assert_eq!(files, FILES);
    for file in &unpacked.files {
        let on_disk = std::fs::metadata(dir.path().join(&file.path)).expect("the file was written");
        assert_eq!(on_disk.len(), file.bytes, "{}", file.path);
    }
    assert_eq!(hex(&unpacked.files[2].sha256), TANKDATA_SHA256);
    assert_eq!(hex(&unpacked.files[3].sha256), HSTABLE_SHA256);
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
