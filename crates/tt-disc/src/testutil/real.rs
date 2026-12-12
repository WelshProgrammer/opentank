//! The player's own image of the retail CD, for the tests that read it. Each test that calls
//! these is `#[ignore]`d, since only a machine with a copy of the disc sets `OPENTANK_IMAGE`.

use std::path::PathBuf;
use std::sync::OnceLock;

use crate::disc::Disc;
use crate::installer::{DataTrack, GameCabinet};
use tt_formats::Parse;
use tt_formats::kali::Pack;
use tt_formats::level::Level;
use tt_formats::raw::raw_enum;

raw_enum! {
    /// A pressing of the retail CD, named by the length of its data track in sectors.
    pub enum Pressing(u32) as "data track length" {
        /// Interplay's pressing of November 2000.
        Of2000 = 45_480,
        /// The first release, of August 1999.
        Of1999 = 127_478,
    }
}

/// The variable that names the image: the path of an `.mds` descriptor or a `.cue` sheet.
pub const IMAGE_VARIABLE: &str = "OPENTANK_IMAGE";

/// The path of the image that [`IMAGE_VARIABLE`] names.
///
/// # Panics
///
/// When the variable is not set.
#[must_use]
pub fn image() -> PathBuf {
    std::env::var_os(IMAGE_VARIABLE)
        .unwrap_or_else(|| panic!("{IMAGE_VARIABLE} names the CD image"))
        .into()
}

/// The pressing the image is of.
///
/// # Panics
///
/// When the image is missing or is neither pressing.
#[must_use]
pub fn pressing() -> Pressing {
    let disc = Disc::open(image()).expect("the image opens");
    let sectors = disc.data_track().expect("a data track").sectors();
    Pressing::try_from(sectors).expect("the image is one of the two pressings")
}

/// `tankdata.bin`, extracted from the cabinet on the image the first time a test of the
/// binary asks for it.
///
/// # Panics
///
/// When the image is missing or does not hold the file.
#[must_use]
pub fn tankdata() -> &'static [u8] {
    static BYTES: OnceLock<Vec<u8>> = OnceLock::new();
    BYTES.get_or_init(|| {
        let disc = Disc::open(image()).expect("the image opens");
        let source = DataTrack::read(disc.data_track().expect("a data track")).expect("the volume reads");
        let game = GameCabinet::open(&source).expect("the cabinet is on the disc");
        let file = game
            .cabinet()
            .files()
            .iter()
            .find(|file| file.name() == "tankdata.bin")
            .expect("the cabinet holds tankdata.bin");
        let mut bytes = Vec::new();
        game.extract(file, &mut bytes).expect("tankdata.bin extracts");
        bytes
    })
}

/// The pack `tankdata.bin` of the image.
///
/// # Panics
///
/// As [`tankdata`] does, and when the pack does not parse.
#[must_use]
pub fn pack() -> Pack<'static> {
    Pack::parse(tankdata()).expect("the pack parses")
}

/// The 40 levels of the image, in pack order.
///
/// # Panics
///
/// As [`pack`] does, and when a level does not parse.
#[must_use]
pub fn levels() -> Vec<Level<'static>> {
    pack().parse_levels().expect("the levels parse")
}
