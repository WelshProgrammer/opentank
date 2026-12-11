//! The player's own image of the retail CD, for the tests that read it. Each test that calls
//! these is `#[ignore]`d, since only a machine with a copy of the disc sets `OPENTANK_IMAGE`.

use std::path::PathBuf;
use std::sync::OnceLock;

use crate::cabinet::Cabinet;
use crate::disc::Disc;
use crate::iso9660::Volume;
use tt_formats::Parse;
use tt_formats::kali::Pack;
use tt_formats::level::Level;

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
        let mut data = disc
            .data_track()
            .expect("a data track")
            .open_data()
            .expect("the track opens");
        let volume = Volume::read(&mut data).expect("the volume reads");
        let header = volume
            .find("Install/data1.hdr")
            .expect("the cabinet header is on the disc");
        let cabinet = Cabinet::parse(&volume.read_file(&mut data, header).expect("the header reads"))
            .expect("the header parses");
        let file = cabinet
            .files()
            .iter()
            .find(|file| file.name() == "tankdata.bin")
            .expect("the cabinet holds tankdata.bin");
        let entry = volume
            .find("Install/data1.cab")
            .expect("the cabinet is on the disc");
        let mut cab = volume.open(&mut data, entry).expect("the cabinet opens");
        let mut bytes = Vec::new();
        cabinet
            .extract(&mut cab, file, &mut bytes)
            .expect("tankdata.bin extracts");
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
