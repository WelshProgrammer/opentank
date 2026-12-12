//! Synthetic raw sectors, descriptors, volumes and cabinets for tests. Everything here is made
//! up in code; none of it is game data. The one way in to the real disc is [`real`], which reads
//! the image a player names.

mod cabinet;
#[cfg(feature = "test-support")]
pub mod real;

use tt_formats::testutil::{le32, put};

use crate::disc::{DATA_SECTOR_BYTES, RAW_SECTOR_BYTES};

pub use cabinet::{
    CABINET_DESCRIPTOR_AT, CabinetComponent, CabinetFile, CabinetSpec, cabinet, cabinet_with_components,
};

/// `len` bytes that repeat with a period of 251, so no two sectors hold the same run.
#[must_use]
pub fn pattern(len: usize) -> Vec<u8> {
    (0..len).map(|i| (i * 7 % 251).to_le_bytes()[0]).collect()
}

/// Wraps each 2,048 bytes of `user` in a raw sector with the header of mode `mode`. The user
/// bytes go where that mode's Form 1 puts them, and the error correction is left zero.
///
/// # Panics
///
/// When `user` is not a whole number of sectors.
#[must_use]
pub fn raw_sectors(user: &[u8], mode: u8) -> Vec<u8> {
    assert_eq!(user.len() % DATA_SECTOR_BYTES, 0, "whole sectors only");
    let offset = if mode == 2 { 24 } else { 16 };
    let mut out = Vec::with_capacity(user.len() / DATA_SECTOR_BYTES * RAW_SECTOR_BYTES);
    for chunk in user.as_chunks::<DATA_SECTOR_BYTES>().0 {
        let start = out.len();
        out.push(0);
        out.extend([255; 10]);
        out.extend([0, 0, 2, 0, mode]);
        out.resize(start + offset, 0);
        out.extend_from_slice(chunk);
        out.resize(start + RAW_SECTOR_BYTES, 0);
    }
    out
}

/// [`raw_sectors`] with Mode 1 headers.
#[must_use]
pub fn raw_mode1(user: &[u8]) -> Vec<u8> {
    raw_sectors(user, 1)
}

/// One track of a synthetic MDS descriptor.
#[derive(Debug, Clone, Copy)]
pub struct MdsEntry {
    /// The track number.
    pub number: u8,
    /// Whether the track is audio.
    pub audio: bool,
    /// The disc address of its first sector.
    pub start_sector: u32,
    /// Where its first sector is in the MDF.
    pub start_offset: u64,
    /// Its length in sectors.
    pub sectors: u32,
}

/// An MDS descriptor of one session listing `entries` as 2,352-byte tracks, after three lead-in
/// blocks as a real descriptor has. Data tracks are marked with the mode byte for Mode 2.
///
/// # Panics
///
/// When there are more than 252 entries.
#[must_use]
pub fn mds(entries: &[MdsEntry]) -> Vec<u8> {
    const HEADER_BYTES: usize = 88;
    const SESSION_BYTES: usize = 24;
    const TRACK_BLOCK_BYTES: usize = 80;
    const LEAD_IN_POINTS: [u8; 3] = [160, 161, 162];
    const AUDIO_MODE: u8 = 169;
    const MODE2_MODE: u8 = 171;
    let blocks = LEAD_IN_POINTS.len() + entries.len();
    let blocks_at = HEADER_BYTES + SESSION_BYTES;
    let index_at = blocks_at + blocks * TRACK_BLOCK_BYTES;
    let mut out = vec![0; index_at + entries.len() * 8];
    out[..16].copy_from_slice(b"MEDIA DESCRIPTOR");
    out[16..18].copy_from_slice(&[1, 3]);
    put(&mut out, 80, &le32(HEADER_BYTES));
    out[HEADER_BYTES + 10] = u8::try_from(blocks).expect("few enough tracks");
    out[HEADER_BYTES + 11] = 3;
    put(&mut out, HEADER_BYTES + 20, &le32(blocks_at));
    for (block, point) in LEAD_IN_POINTS.into_iter().enumerate() {
        out[blocks_at + block * TRACK_BLOCK_BYTES + 4] = point;
    }
    for (i, entry) in entries.iter().enumerate() {
        let at = blocks_at + (LEAD_IN_POINTS.len() + i) * TRACK_BLOCK_BYTES;
        let index = index_at + i * 8;
        out[at] = if entry.audio { AUDIO_MODE } else { MODE2_MODE };
        out[at + 4] = entry.number;
        put(&mut out, at + 12, &le32(index));
        put(&mut out, at + 16, &2352_u16.to_le_bytes());
        put(&mut out, at + 36, &entry.start_sector.to_le_bytes());
        put(&mut out, at + 40, &entry.start_offset.to_le_bytes());
        put(&mut out, index + 4, &entry.sectors.to_le_bytes());
    }
    out
}

#[derive(Default)]
struct IsoDir {
    dirs: std::collections::BTreeMap<String, IsoDir>,
    files: std::collections::BTreeMap<String, Vec<u8>>,
}

/// Where each directory and file of a synthetic volume goes, worked out before any is written.
struct IsoPlan {
    /// Each directory's entries as (name, is a directory, index of the directory or file).
    dirs: Vec<Vec<(String, bool, usize)>>,
    files: Vec<Vec<u8>>,
}

fn plan_iso(dir: &IsoDir, plan: &mut IsoPlan) -> usize {
    let index = plan.dirs.len();
    plan.dirs.push(Vec::new());
    let mut entries = Vec::new();
    for (name, bytes) in &dir.files {
        entries.push((name.clone(), false, plan.files.len()));
        plan.files.push(bytes.clone());
    }
    for (name, child) in &dir.dirs {
        let child = plan_iso(child, plan);
        entries.push((name.clone(), true, child));
    }
    plan.dirs[index] = entries;
    index
}

fn both_endian_32(value: usize) -> [u8; 8] {
    let value = u32::try_from(value).expect("the value fits 32 bits");
    let mut out = [0; 8];
    out[..4].copy_from_slice(&value.to_le_bytes());
    out[4..].copy_from_slice(&value.to_be_bytes());
    out
}

fn iso_record(name: &[u8], lba: usize, len: usize, directory: bool) -> Vec<u8> {
    let mut out = vec![0; 33];
    put(&mut out, 2, &both_endian_32(lba));
    put(&mut out, 10, &both_endian_32(len));
    out[25] = if directory { 2 } else { 0 };
    out[28] = 1;
    out[31] = 1;
    out[32] = u8::try_from(name.len()).expect("a short name");
    out.extend_from_slice(name);
    if out.len() % 2 == 1 {
        out.push(0);
    }
    out[0] = u8::try_from(out.len()).expect("a short record");
    out
}

fn iso_name(name: &str, directory: bool, joliet: bool) -> Vec<u8> {
    let versioned = if directory {
        name.to_owned()
    } else {
        format!("{name};1")
    };
    if joliet {
        versioned.encode_utf16().flat_map(u16::to_be_bytes).collect()
    } else {
        versioned.to_ascii_uppercase().into_bytes()
    }
}

/// An ISO 9660 volume of 2,048-byte sectors holding `files`, whose paths use `/` and imply their
/// folders. With `joliet` the volume also has a Joliet tree with the names as given; the primary
/// tree always has them in upper case. Every directory must fit one sector.
///
/// # Panics
///
/// When a directory outgrows its sector or a name is too long for a record.
#[must_use]
pub fn iso(volume_id: &str, files: &[(&str, &[u8])], joliet: bool) -> Vec<u8> {
    const SECTOR: usize = DATA_SECTOR_BYTES;
    const FIRST_DESCRIPTOR: usize = 16;
    let mut root = IsoDir::default();
    for (path, bytes) in files {
        let mut parts: Vec<&str> = path.split('/').collect();
        let name = parts.pop().expect("a path has a name");
        let dir = parts.into_iter().fold(&mut root, |dir, part| {
            dir.dirs.entry(part.to_owned()).or_default()
        });
        dir.files.insert(name.to_owned(), bytes.to_vec());
    }
    let mut plan = IsoPlan {
        dirs: Vec::new(),
        files: Vec::new(),
    };
    plan_iso(&root, &mut plan);

    let trees = if joliet { 2 } else { 1 };
    let first_dir = FIRST_DESCRIPTOR + trees + 1;
    let first_file = first_dir + plan.dirs.len() * trees;
    let mut file_lbas = Vec::with_capacity(plan.files.len());
    let mut next = first_file;
    for bytes in &plan.files {
        file_lbas.push(next);
        next += bytes.len().div_ceil(SECTOR);
    }
    let mut out = vec![0; next * SECTOR];

    for tree in 0..trees {
        let dir_lba = |index: usize| first_dir + tree * plan.dirs.len() + index;
        let descriptor = (FIRST_DESCRIPTOR + tree) * SECTOR;
        out[descriptor] = if tree == 0 { 1 } else { 2 };
        put(&mut out, descriptor + 1, b"CD001\x01");
        let mut id = [b' '; 32];
        id[..volume_id.len()].copy_from_slice(volume_id.as_bytes());
        put(&mut out, descriptor + 40, &id);
        put(&mut out, descriptor + 80, &both_endian_32(next));
        if tree == 1 {
            put(&mut out, descriptor + 88, b"%/E");
        }
        put(&mut out, descriptor + 128, &[0, 8, 8, 0]);
        put(
            &mut out,
            descriptor + 156,
            &iso_record(&[0], dir_lba(0), SECTOR, true),
        );
        for (index, entries) in plan.dirs.iter().enumerate() {
            let mut extent = iso_record(&[0], dir_lba(index), SECTOR, true);
            extent.extend(iso_record(&[1], dir_lba(0), SECTOR, true));
            for (name, directory, target) in entries {
                let name = iso_name(name, *directory, tree == 1);
                extent.extend(if *directory {
                    iso_record(&name, dir_lba(*target), SECTOR, true)
                } else {
                    iso_record(&name, file_lbas[*target], plan.files[*target].len(), false)
                });
            }
            assert!(extent.len() <= SECTOR, "the directory fits one sector");
            put(&mut out, dir_lba(index) * SECTOR, &extent);
        }
    }
    let terminator = (FIRST_DESCRIPTOR + trees) * SECTOR;
    out[terminator] = 255;
    put(&mut out, terminator + 1, b"CD001\x01");
    for (bytes, lba) in plan.files.iter().zip(file_lbas) {
        put(&mut out, lba * SECTOR, bytes);
    }
    out
}
