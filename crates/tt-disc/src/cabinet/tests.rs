use std::io::Cursor;

use super::*;
use crate::testutil::{CabinetComponent, CabinetFile, cabinet_with_components, pattern};

const COMMON_HEADER_BYTES: usize = 20;

const COMPONENTS: [CabinetComponent<'static>; 2] = [
    CabinetComponent {
        name: "Program",
        destination: "<TARGETDIR>",
        groups: &["Program files", "Saves"],
    },
    CabinetComponent {
        name: "Extras\\notes",
        destination: "<TARGETDIR>\\extras",
        groups: &["Loose"],
    },
];

fn sample() -> (Vec<u8>, Vec<u8>) {
    let big = pattern(70_000);
    let groups: [(&str, &[CabinetFile<'_>]); 3] = [
        (
            "Program files",
            &[
                CabinetFile::packed("game.bin", &big),
                CabinetFile::packed("empty", b""),
            ],
        ),
        (
            "Loose",
            &[
                CabinetFile::plain("notes.txt", b"plain text"),
                CabinetFile::outside("manual.pdf", 1234),
            ],
        ),
        ("Saves", &[CabinetFile::placeholder("saves")]),
    ];
    cabinet_with_components(&groups, &COMPONENTS)
}

fn extract(cabinet: &Cabinet, volume: &[u8], file: &FileEntry) -> Result<Vec<u8>, Error> {
    let mut out = Vec::new();
    cabinet.extract(&mut Cursor::new(volume), file, &mut out)?;
    Ok(out)
}

#[test]
fn lists_groups_and_files() {
    let (header, _) = sample();
    let cabinet = Cabinet::parse(&header).unwrap();
    let names: Vec<&str> = cabinet.groups().iter().map(FileGroup::name).collect();
    assert_eq!(names, ["Program files", "Loose", "Saves"]);
    assert_eq!(cabinet.files().len(), 5);
    let program = cabinet.group_files(cabinet.group("Program files").unwrap());
    assert_eq!(program.len(), 2);
    assert_eq!(
        (program[0].name(), program[0].len(), program[0].directory()),
        ("game.bin", 70_000, "")
    );
    assert!(program[1].is_empty() && program[1].is_stored());
    let loose = cabinet.group_files(cabinet.group("Loose").unwrap());
    assert!(loose[0].is_stored());
    assert!(!loose[1].is_stored());
    let saves = cabinet.group_files(cabinet.group("Saves").unwrap());
    assert_eq!(saves[0].directory(), "saves");
    assert!(!saves[0].is_stored());
    assert!(cabinet.group("program files").is_none());
    let ranges: Vec<Range<usize>> = cabinet.groups().iter().map(FileGroup::files).collect();
    assert_eq!(ranges, [0..2, 2..4, 4..5]);
}

#[test]
fn lists_components_with_their_destinations_and_groups() {
    let (header, _) = sample();
    let cabinet = Cabinet::parse(&header).unwrap();
    let components: Vec<(&str, &str, &[String])> = cabinet
        .components()
        .iter()
        .map(|component| (component.name(), component.destination(), component.groups()))
        .collect();
    assert_eq!(components.len(), 2);
    assert_eq!(components[0].0, "Program");
    assert_eq!(components[0].1, "<TARGETDIR>");
    assert_eq!(components[0].2, ["Program files", "Saves"]);
    assert_eq!(components[1].0, "Extras\\notes");
    assert_eq!(components[1].1, "<TARGETDIR>\\extras");
    assert_eq!(components[1].2, ["Loose"]);

    let (bare, _) = crate::testutil::cabinet(&[("Only", &[CabinetFile::plain("a", b"a")])]);
    assert_eq!(Cabinet::parse(&bare).unwrap().components().len(), 0);
}

#[test]
fn extracts_packed_and_plain_files() {
    let (header, volume) = sample();
    let cabinet = Cabinet::parse(&header).unwrap();
    let files = cabinet.files();
    assert_eq!(extract(&cabinet, &volume, &files[0]).unwrap(), pattern(70_000));
    assert_eq!(extract(&cabinet, &volume, &files[1]).unwrap(), b"");
    assert_eq!(extract(&cabinet, &volume, &files[2]).unwrap(), b"plain text");
    assert!(matches!(
        extract(&cabinet, &volume, &files[3]),
        Err(Error::NotStored(_))
    ));
    assert!(matches!(
        extract(&cabinet, &volume, &files[4]),
        Err(Error::NotStored(_))
    ));
}

#[test]
fn damaged_data_is_an_error() {
    let (header, volume) = sample();
    let cabinet = Cabinet::parse(&header).unwrap();
    let file = &cabinet.files()[0];
    let data_at = usize::try_from(file.data_offset).unwrap();

    let mut flipped = volume.clone();
    flipped[data_at + 40] ^= 255;
    assert!(matches!(
        extract(&cabinet, &flipped, file),
        Err(Error::Damaged { .. } | Error::Checksum(_))
    ));
    assert!(matches!(
        extract(&cabinet, &volume[..data_at + 100], file),
        Err(Error::Damaged { .. })
    ));
    assert!(matches!(
        extract(&cabinet, b"MSCF plus", file),
        Err(Error::Signature)
    ));

    let mut longer = file.clone();
    longer.expanded_size += 1;
    assert!(matches!(
        extract(&cabinet, &volume, &longer),
        Err(Error::Damaged { .. })
    ));
    let mut shorter = file.clone();
    shorter.expanded_size -= 1;
    assert!(matches!(
        extract(&cabinet, &volume, &shorter),
        Err(Error::Damaged { .. })
    ));
    let mut other = file.clone();
    other.md5[0] ^= 1;
    assert!(matches!(
        extract(&cabinet, &volume, &other),
        Err(Error::Checksum(_))
    ));
    let mut split = file.clone();
    split.flags |= FileFlags::SPLIT;
    assert!(matches!(
        extract(&cabinet, &volume, &split),
        Err(Error::Unsupported(_))
    ));
}

#[test]
fn malformed_headers_are_errors() {
    let (header, _) = sample();
    assert!(matches!(Cabinet::parse(b"ISc"), Err(Error::Signature)));
    assert!(matches!(Cabinet::parse(b"MSCF\0\0\0\0"), Err(Error::Signature)));
    let mut newer = header.clone();
    newer[4..8].copy_from_slice(&[0, 6 * 16, 0, 1]);
    assert!(matches!(Cabinet::parse(&newer), Err(Error::Version(6))));
    for len in SIGNATURE.len()..header.len() {
        assert!(Cabinet::parse(&header[..len]).is_err(), "length {len}");
    }
    for at in COMMON_HEADER_BYTES..header.len() {
        let mut damaged = header.clone();
        damaged[at] = 255;
        let _ = Cabinet::parse(&damaged);
    }
}

#[test]
fn group_lists_that_loop_are_errors() {
    let (mut header, _) = sample();
    let descriptor = COMMON_HEADER_BYTES;
    let first = u32::from_le_bytes(
        header[descriptor + descriptor::GROUP_LIST_HEADS_AT..][..4]
            .try_into()
            .unwrap(),
    );
    let link = descriptor + usize::try_from(first).unwrap();
    header[link + 8..link + 12].copy_from_slice(&first.to_le_bytes());
    assert!(matches!(Cabinet::parse(&header), Err(Error::Groups)));
}

#[test]
fn component_lists_that_loop_are_errors() {
    let (mut header, _) = sample();
    let descriptor = COMMON_HEADER_BYTES;
    let first = u32::from_le_bytes(
        header[descriptor + descriptor::COMPONENT_LIST_HEADS_AT..][..4]
            .try_into()
            .unwrap(),
    );
    let link = descriptor + usize::try_from(first).unwrap();
    header[link + 8..link + 12].copy_from_slice(&first.to_le_bytes());
    assert!(matches!(Cabinet::parse(&header), Err(Error::Components)));
}
