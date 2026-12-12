use std::io::Cursor;

use insta::assert_snapshot;

use super::*;
use crate::testutil::{
    CABINET_DESCRIPTOR_AT, CabinetComponent, CabinetFile, CabinetSpec, cabinet_with_components, pattern,
};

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
    assert_eq!((saves[0].name(), saves[0].directory()), ("", "saves"));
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
    other.md5.as_mut().unwrap()[0] ^= 1;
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
    let mut other_build = header.clone();
    other_build[4..8].copy_from_slice(&[0, 5 * 16, 0, 1]);
    assert!(matches!(
        Cabinet::parse(&other_build),
        Err(Error::Build(16_797_696))
    ));
    for len in SIGNATURE.len()..header.len() {
        assert!(Cabinet::parse(&header[..len]).is_err(), "length {len}");
    }
    for at in CABINET_DESCRIPTOR_AT..header.len() {
        let mut damaged = header.clone();
        damaged[at] = 255;
        let _ = Cabinet::parse(&damaged);
    }
}

#[test]
fn group_lists_that_loop_are_errors() {
    let (mut header, _) = sample();
    let descriptor = CABINET_DESCRIPTOR_AT;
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
    let descriptor = CABINET_DESCRIPTOR_AT;
    let first = u32::from_le_bytes(
        header[descriptor + descriptor::COMPONENT_LIST_HEADS_AT..][..4]
            .try_into()
            .unwrap(),
    );
    let link = descriptor + usize::try_from(first).unwrap();
    header[link + 8..link + 12].copy_from_slice(&first.to_le_bytes());
    assert!(matches!(Cabinet::parse(&header), Err(Error::Components)));
}

const GAME_COMPONENTS: [CabinetComponent<'static>; 3] = [
    CabinetComponent {
        name: "Program",
        destination: "<TARGETDIR>",
        groups: &["Game"],
    },
    CabinetComponent {
        name: "Remover",
        destination: "<TARGETDIR>\\remove",
        groups: &["Remover"],
    },
    CabinetComponent {
        name: "Nothing",
        destination: "",
        groups: &[],
    },
];

/// A cabinet whose one game group spreads its files over folders, as the 1999 pressing's does,
/// with a placeholder for an empty folder: as one file, and as its header and its volume.
fn with_folders(build: Build) -> (Vec<u8>, (Vec<u8>, Vec<u8>)) {
    let big = pattern(30_000);
    let game = [
        CabinetFile::packed("game.exe", b"a program"),
        CabinetFile::packed("pack.bin", &big).in_directory("data"),
        CabinetFile::packed("intro.avi", b"a movie").in_directory("data\\movies"),
        CabinetFile::plain("win.wav", b"a jingle").in_directory("data\\audio"),
        CabinetFile::placeholder("saves"),
    ];
    let remover = [CabinetFile::packed("remove.exe", b"an uninstaller")];
    let spec = CabinetSpec {
        build,
        groups: &[("Game", &game), ("Remover", &remover)],
        components: &GAME_COMPONENTS,
    };
    (spec.one_file(), spec.two_files())
}

fn one_file(build: Build) -> Vec<u8> {
    with_folders(build).0
}

fn two_files(build: Build) -> (Vec<u8>, Vec<u8>) {
    with_folders(build).1
}

/// One line for each file, group and component of `cabinet`.
fn listing(cabinet: &Cabinet) -> String {
    use std::fmt::Write as _;

    let mut out = String::new();
    for file in cabinet.files() {
        let _ = writeln!(
            out,
            "file {:?} in {:?}: {} bytes, stored {}, checksum {}",
            file.name(),
            file.directory(),
            file.len(),
            file.is_stored(),
            file.md5().is_some()
        );
    }
    for group in cabinet.groups() {
        let _ = writeln!(out, "group {:?}: files {:?}", group.name(), group.files());
    }
    for component in cabinet.components() {
        let _ = writeln!(
            out,
            "component {:?} to {:?}: {:?}",
            component.name(),
            component.destination(),
            component.groups()
        );
    }
    out
}

fn contents(cabinet: &Cabinet, volume: &[u8]) -> Vec<Vec<u8>> {
    cabinet
        .files()
        .iter()
        .filter(|file| file.is_stored())
        .map(|file| extract(cabinet, volume, file).unwrap())
        .collect()
}

#[test]
fn a_volume_that_carries_its_header_reads_as_a_header_file_does() {
    let volume = one_file(Build::Plain);
    let header = volume_header(&mut Cursor::new(&volume)).unwrap().unwrap();
    assert!(header.len() < volume.len());
    let cabinet = Cabinet::parse(&header).unwrap();
    assert_eq!(cabinet.build(), Build::Plain);
    assert_snapshot!(listing(&cabinet));
    assert_eq!(
        contents(&cabinet, &volume),
        [
            b"a program".to_vec(),
            pattern(30_000),
            b"a movie".to_vec(),
            b"a jingle".to_vec(),
            b"an uninstaller".to_vec()
        ]
    );
}

#[test]
fn either_build_reads_from_either_place() {
    for build in Build::ALL {
        let (header, volume) = two_files(build);
        assert!(matches!(volume_header(&mut Cursor::new(&volume)), Ok(None)));
        let apart = Cabinet::parse(&header).unwrap();
        let joined = one_file(build);
        let front = volume_header(&mut Cursor::new(&joined)).unwrap().unwrap();
        let together = Cabinet::parse(&front).unwrap();
        assert_eq!(apart.build(), build);
        assert_eq!(listing(&apart), listing(&together), "{build:?}");
        assert_eq!(
            contents(&apart, &volume),
            contents(&together, &joined),
            "{build:?}"
        );
        let checksummed = build == Build::Checksummed;
        assert!(
            apart
                .files()
                .iter()
                .all(|file| file.md5().is_some() == checksummed)
        );
    }
}

#[test]
fn a_volume_cut_short_inside_its_header_is_an_error() {
    let volume = one_file(Build::Plain);
    let header_bytes = volume_header(&mut Cursor::new(&volume)).unwrap().unwrap().len();
    for len in [Front::BYTES - 1, Front::BYTES, header_bytes - 1] {
        assert!(
            matches!(
                volume_header(&mut Cursor::new(&volume[..len])),
                Err(Error::Truncated(_))
            ),
            "length {len}"
        );
    }
    assert!(matches!(
        volume_header(&mut Cursor::new(b"MSCF plus")),
        Err(Error::Signature)
    ));
    let mut other_build = volume;
    other_build[4..8].copy_from_slice(&[0, 5 * 16, 0, 1]);
    assert!(matches!(
        volume_header(&mut Cursor::new(&other_build)),
        Err(Error::Build(_))
    ));
}

#[test]
fn a_file_with_no_checksum_is_checked_by_its_size() {
    let volume = one_file(Build::Plain);
    let header = volume_header(&mut Cursor::new(&volume)).unwrap().unwrap();
    let cabinet = Cabinet::parse(&header).unwrap();
    let file = &cabinet.files()[1];
    assert_eq!(file.md5(), None);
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
    let data_at = usize::try_from(file.data_offset).unwrap();
    assert!(matches!(
        extract(&cabinet, &volume[..data_at + 100], file),
        Err(Error::Damaged { .. })
    ));
}

#[test]
fn an_entry_in_a_folder_the_header_lacks_is_an_error() {
    const DIRECTORY_INDEX_AT: usize = 4;
    let word = |bytes: &[u8], at: usize| {
        usize::try_from(u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap())).unwrap()
    };
    for build in Build::ALL {
        let (header, _) = two_files(build);
        let descriptor = CABINET_DESCRIPTOR_AT;
        let table = descriptor + word(&header, descriptor + descriptor::FILE_TABLE_OFFSET_AT);
        let directories = word(&header, descriptor + descriptor::DIRECTORY_COUNT_AT);
        let files = word(&header, descriptor + descriptor::FILE_COUNT_AT);
        let entry = |index: usize| table + word(&header, table + (directories + index) * 4);

        for index in 0..files {
            let mut stray = header.clone();
            stray[entry(index) + DIRECTORY_INDEX_AT] = 99;
            assert!(
                matches!(Cabinet::parse(&stray), Err(Error::Files)),
                "{build:?}, entry {index}"
            );
        }
    }
}
