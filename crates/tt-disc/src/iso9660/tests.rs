use std::io::Cursor;

use super::*;
use crate::testutil::{iso, pattern};

fn files() -> Vec<(&'static str, Vec<u8>)> {
    vec![
        ("readme.txt", b"hello".to_vec()),
        ("Install/data one.bin", pattern(5000)),
        ("Install/Deep/Empty.dat", Vec::new()),
    ]
}

fn image(joliet: bool) -> Vec<u8> {
    let files = files();
    let borrowed: Vec<(&str, &[u8])> = files
        .iter()
        .map(|(path, bytes)| (*path, bytes.as_slice()))
        .collect();
    iso("TESTDISC", &borrowed, joliet)
}

#[test]
fn joliet_names_keep_their_case_and_spaces() {
    let image = image(true);
    let mut reader = Cursor::new(&image);
    let volume = Volume::read(&mut reader).unwrap();
    assert_eq!(volume.id(), "TESTDISC");
    assert!(volume.has_joliet_names());
    let names: Vec<&str> = volume.root().entries().map(|entry| entry.name()).collect();
    assert_eq!(names, ["Install", "readme.txt"]);
    let install = volume.find("install").unwrap();
    assert!(install.is_directory());
    let names: Vec<&str> = install.entries().map(|entry| entry.name()).collect();
    assert_eq!(names, ["data one.bin", "Deep"]);
    let file = volume.find("INSTALL\\DATA ONE.BIN").unwrap();
    assert_eq!(file.len(), 5000);
    assert_eq!(volume.read_file(&mut reader, file).unwrap(), pattern(5000));
    let empty = volume.find("/Install/Deep/empty.dat").unwrap();
    assert!(empty.is_empty());
    assert_eq!(volume.read_file(&mut reader, empty).unwrap(), b"");
    assert!(volume.find("Install/missing").is_none());
    assert!(volume.find("readme.txt/inside").is_none());
    assert!(matches!(
        volume.open(&mut reader, install),
        Err(Error::NotAFile(_))
    ));
}

#[test]
fn primary_names_are_used_when_there_is_no_joliet_tree() {
    let image = image(false);
    let mut reader = Cursor::new(&image);
    let volume = Volume::read(&mut reader).unwrap();
    assert!(!volume.has_joliet_names());
    let names: Vec<&str> = volume.root().entries().map(|entry| entry.name()).collect();
    assert_eq!(names, ["INSTALL", "README.TXT"]);
    let file = volume.find("readme.txt").unwrap();
    assert_eq!(volume.read_file(&mut reader, file).unwrap(), b"hello");
}

#[test]
fn an_extent_seeks_within_its_file() {
    let image = image(true);
    let mut reader = Cursor::new(&image);
    let volume = Volume::read(&mut reader).unwrap();
    let mut extent = volume
        .open(&mut reader, volume.find("Install/data one.bin").unwrap())
        .unwrap();
    assert_eq!(extent.len(), 5000);
    let mut buf = [0; 8];
    extent.seek(SeekFrom::End(-8)).unwrap();
    extent.read_exact(&mut buf).unwrap();
    assert_eq!(buf, pattern(5000)[4992..]);
    assert_eq!(extent.read(&mut buf).unwrap(), 0);
    extent.seek(SeekFrom::Start(100)).unwrap();
    extent.read_exact(&mut buf).unwrap();
    assert_eq!(buf, pattern(5000)[100..108]);
}

#[test]
fn damaged_volumes_are_errors() {
    assert!(matches!(
        Volume::read(&mut Cursor::new(vec![0; 40_000])),
        Err(Error::NoVolume)
    ));
    assert!(matches!(
        Volume::read(&mut Cursor::new(Vec::new())),
        Err(Error::NoVolume)
    ));
    let whole = image(true);
    let mut odd_blocks = whole.clone();
    odd_blocks[16 * BLOCK_BYTES + descriptor::BLOCK_SIZE_AT.start + 1] = 2;
    assert!(matches!(
        Volume::read(&mut Cursor::new(odd_blocks)),
        Err(Error::BlockSize(_))
    ));
    let mut cut = whole.clone();
    cut.truncate(whole.len() - BLOCK_BYTES * 3);
    assert!(matches!(
        Volume::read(&mut Cursor::new(cut)),
        Err(Error::PastEnd(_))
    ));
    for len in (0..whole.len()).step_by(BLOCK_BYTES / 2) {
        let _ = Volume::read(&mut Cursor::new(&whole[..len]));
    }
}

#[test]
fn a_directory_that_holds_itself_is_an_error() {
    let mut image = image(false);
    let root_lba = u32::from_le_bytes(
        image[16 * BLOCK_BYTES + descriptor::ROOT_RECORD_AT.start + 2..][..4]
            .try_into()
            .unwrap(),
    ) as usize;
    let root = root_lba * BLOCK_BYTES;
    let mut at = root;
    while image[at + record_layout::NAME_LENGTH_AT] == 1
        || !RecordFlags::from_bits_retain(image[at + record_layout::FLAGS_AT])
            .contains(RecordFlags::DIRECTORY)
    {
        at += usize::from(image[at]);
    }
    let root_extent: [u8; 4] = image[root + record_layout::EXTENT_AT..][..4].try_into().unwrap();
    image[at + record_layout::EXTENT_AT..][..4].copy_from_slice(&root_extent);
    assert!(matches!(Volume::read(&mut Cursor::new(image)), Err(Error::Tree)));
}
