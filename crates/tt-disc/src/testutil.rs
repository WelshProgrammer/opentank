//! Synthetic raw sectors, descriptors, volumes and cabinets for tests. Everything here is made
//! up in code; none of it is game data. The one way in to the real disc is [`real`], which reads
//! the image a player names.

#[cfg(feature = "test-support")]
pub mod real;

use tt_formats::testutil::{le32, put};

use crate::cabinet::FileFlags;
use crate::disc::{DATA_SECTOR_BYTES, RAW_SECTOR_BYTES};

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

/// One file of a synthetic cabinet.
#[derive(Debug, Clone, Copy)]
pub struct CabinetFile<'a> {
    name: &'a str,
    contents: &'a [u8],
    size: usize,
    flags: FileFlags,
    stored: bool,
    directory: usize,
}

impl<'a> CabinetFile<'a> {
    /// A file stored as deflate chunks.
    #[must_use]
    pub fn packed(name: &'a str, contents: &'a [u8]) -> Self {
        Self {
            name,
            contents,
            size: contents.len(),
            flags: FileFlags::COMPRESSED,
            stored: true,
            directory: 0,
        }
    }

    /// A file stored as it is.
    #[must_use]
    pub fn plain(name: &'a str, contents: &'a [u8]) -> Self {
        Self {
            flags: FileFlags::empty(),
            ..Self::packed(name, contents)
        }
    }

    /// A file of `size` bytes that the header lists and the cabinet does not hold.
    #[must_use]
    pub fn outside(name: &'a str, size: usize) -> Self {
        Self {
            size,
            flags: FileFlags::empty(),
            stored: false,
            ..Self::packed(name, b"")
        }
    }

    /// An entry marked invalid that stands for the empty folder `folder`.
    #[must_use]
    pub fn placeholder(folder: &'a str) -> Self {
        Self {
            name: folder,
            flags: FileFlags::COMPRESSED.union(FileFlags::INVALID),
            stored: false,
            directory: 1,
            ..Self::packed("", b"")
        }
    }
}

/// The version field of a version 5 cabinet, low byte first: the major version in the high half
/// of the second byte and the mark 1 in the top byte.
const CABINET_VERSION: [u8; 4] = [0, 5 * 16, 0, 1];

/// A cabinet volume holding `files`, and where each file's data starts in it and how long that
/// data is.
fn cabinet_volume(files: &[&CabinetFile<'_>]) -> (Vec<u8>, Vec<(usize, usize)>) {
    use std::io::Write as _;

    const DATA_AT: usize = 512;
    const CHUNK_BYTES: usize = 10_240;
    let mut volume = vec![0; DATA_AT];
    put(&mut volume, 0, b"ISc(");
    put(&mut volume, 4, &CABINET_VERSION);
    let mut placed = Vec::with_capacity(files.len());
    for file in files {
        let at = volume.len();
        if !file.stored {
            placed.push((0, file.size));
        } else if !file.flags.contains(FileFlags::COMPRESSED) {
            volume.extend_from_slice(file.contents);
            placed.push((at, file.contents.len()));
        } else {
            for chunk in file.contents.chunks(CHUNK_BYTES) {
                let mut encoder =
                    flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::default());
                encoder.write_all(chunk).expect("writing to memory");
                let packed = encoder.finish().expect("writing to memory");
                volume.extend(u16::try_from(packed.len()).expect("a short chunk").to_le_bytes());
                volume.extend(packed);
            }
            placed.push((at, volume.len() - at));
        }
    }
    (volume, placed)
}

/// A cabinet header's file table: the offsets of the directory names and file entries, then the
/// names and entries themselves.
fn cabinet_file_table(
    directories: &[&str],
    files: &[&CabinetFile<'_>],
    placed: &[(usize, usize)],
) -> Vec<u8> {
    use md5::{Digest as _, Md5};

    const FILE_BYTES: usize = 58;
    let mut table = vec![0; (directories.len() + files.len()) * 4];
    for (index, directory) in directories.iter().enumerate() {
        let at = table.len();
        put(&mut table, index * 4, &le32(at));
        table.extend(directory.as_bytes());
        table.push(0);
    }
    for (index, (file, (data_at, packed_size))) in files.iter().zip(placed).enumerate() {
        let at = table.len();
        put(&mut table, (directories.len() + index) * 4, &le32(at));
        table.extend(le32(at + FILE_BYTES));
        table.extend(le32(file.directory));
        table.extend(file.flags.bits().to_le_bytes());
        table.extend(le32(file.size));
        table.extend(le32(*packed_size));
        table.extend([0; 20]);
        table.extend(le32(*data_at));
        table.extend(Md5::digest(file.contents));
        table.extend(if file.directory == 1 {
            &[3, 8][..]
        } else {
            file.name.as_bytes()
        });
        table.push(0);
    }
    table
}

/// One component of a synthetic cabinet.
#[derive(Debug, Clone, Copy)]
pub struct CabinetComponent<'a> {
    /// The component's name.
    pub name: &'a str,
    /// Where the component installs, such as `<TARGETDIR>\data`.
    pub destination: &'a str,
    /// The names of the component's file groups.
    pub groups: &'a [&'a str],
}

/// Appends `components` to a cabinet descriptor as one list hanging off the first of the 71
/// component list heads.
fn cabinet_components(descriptor: &mut Vec<u8>, components: &[CabinetComponent<'_>]) {
    const COMPONENT_OFFSETS_AT: usize = 346;
    const LINK_BYTES: usize = 12;
    const COMPONENT_BYTES: usize = 118;

    let string = |descriptor: &mut Vec<u8>, text: &str| {
        let at = descriptor.len();
        descriptor.extend(text.as_bytes());
        descriptor.push(0);
        at
    };
    let mut previous_link = None;
    for component in components {
        let name_at = string(descriptor, component.name);
        let destination_at = string(descriptor, component.destination);
        let group_names: Vec<usize> = component
            .groups
            .iter()
            .map(|group| string(descriptor, group))
            .collect();
        let group_table_at = descriptor.len();
        descriptor.extend(group_names.into_iter().flat_map(le32));
        let link = descriptor.len();
        match previous_link {
            None => put(descriptor, COMPONENT_OFFSETS_AT, &le32(link)),
            Some(previous) => put(descriptor, previous + 8, &le32(link)),
        }
        previous_link = Some(link);
        descriptor.extend(le32(name_at));
        descriptor.extend(le32(link + LINK_BYTES));
        descriptor.extend(le32(0));
        let mut record = vec![0; COMPONENT_BYTES];
        put(&mut record, 0, &le32(name_at));
        put(&mut record, 28, &le32(destination_at));
        let group_count = u16::try_from(component.groups.len()).expect("a short list of groups");
        put(&mut record, 112, &group_count.to_le_bytes());
        put(&mut record, 114, &le32(group_table_at));
        descriptor.extend(record);
    }
}

/// An `InstallShield` 5 cabinet as its header and its volume, holding `groups` of files and no
/// components. See [`cabinet_with_components`].
///
/// # Panics
///
/// When a size does not fit the format's fields.
#[must_use]
pub fn cabinet(groups: &[(&str, &[CabinetFile<'_>])]) -> (Vec<u8>, Vec<u8>) {
    cabinet_with_components(groups, &[])
}

/// An `InstallShield` 5 cabinet as its header and its volume, holding `groups` of files and the
/// `components` that say where they install. Packed files are cut into chunks of 10,240 bytes
/// before deflating. A placeholder's folder becomes the second entry of the directory table.
///
/// # Panics
///
/// When a size does not fit the format's fields.
#[must_use]
pub fn cabinet_with_components(
    groups: &[(&str, &[CabinetFile<'_>])],
    components: &[CabinetComponent<'_>],
) -> (Vec<u8>, Vec<u8>) {
    const DESCRIPTOR_AT: usize = 20;
    const DESCRIPTOR_BYTES: usize = 630;
    const GROUP_OFFSETS_AT: usize = 62;
    const LINK_BYTES: usize = 12;
    const GROUP_BYTES: usize = 84;

    let files: Vec<&CabinetFile<'_>> = groups.iter().flat_map(|(_, files)| files.iter()).collect();
    let folder = files
        .iter()
        .find(|file| file.directory == 1)
        .map_or("", |file| file.name);
    let directories = ["", folder];
    let (volume, placed) = cabinet_volume(&files);

    let mut descriptor = vec![0; DESCRIPTOR_BYTES];
    let mut first_file = 0;
    let mut previous_link = None;
    for (name, members) in groups {
        let link = descriptor.len();
        let group = link + LINK_BYTES;
        let name_at = group + GROUP_BYTES;
        match previous_link {
            None => put(&mut descriptor, GROUP_OFFSETS_AT, &le32(link)),
            Some(previous) => put(&mut descriptor, previous + 8, &le32(link)),
        }
        previous_link = Some(link);
        descriptor.extend(le32(name_at));
        descriptor.extend(le32(group));
        descriptor.extend(le32(0));
        let mut record = vec![0; GROUP_BYTES];
        put(&mut record, 0, &le32(name_at));
        put(&mut record, 76, &le32(first_file));
        put(&mut record, 80, &le32(first_file + members.len() - 1));
        descriptor.extend(record);
        descriptor.extend(name.as_bytes());
        descriptor.push(0);
        first_file += members.len();
    }

    cabinet_components(&mut descriptor, components);

    let table = cabinet_file_table(&directories, &files, &placed);
    let table_at = descriptor.len();
    put(&mut descriptor, 12, &le32(table_at));
    put(&mut descriptor, 20, &le32(table.len()));
    put(&mut descriptor, 28, &le32(directories.len()));
    put(&mut descriptor, 40, &le32(files.len()));
    descriptor.extend(table);

    let mut header = vec![0; DESCRIPTOR_AT];
    put(&mut header, 0, b"ISc(");
    put(&mut header, 4, &CABINET_VERSION);
    put(&mut header, 12, &le32(DESCRIPTOR_AT));
    put(&mut header, 16, &le32(descriptor.len()));
    header.extend(descriptor);
    (header, volume)
}
