//! A read-only ISO 9660 volume: its directory tree and the bytes of its files.
//!
//! The tree is read once from a stream of 2,048-byte sectors. When the volume carries a Joliet
//! directory tree, names come from it, so they keep their case and length. Lookups ignore ASCII
//! case either way.

use std::collections::HashSet;
use std::io::{self, Read, Seek, SeekFrom};

use tt_formats::bytes::Reader;
use tt_formats::raw::raw_enum;

/// The size of a logical block and of a sector's user data.
const BLOCK_BYTES: usize = 2048;
const BLOCK: u64 = BLOCK_BYTES as u64;

/// The layout of a volume descriptor.
mod descriptor {
    use std::ops::Range;

    /// The sector the volume descriptors start at.
    pub const FIRST_SECTOR: u64 = 16;

    /// The most descriptors looked at before the set is taken to have no terminator.
    pub const MAX_COUNT: u64 = 32;

    /// What bytes 1 to 5 of every descriptor hold.
    pub const STANDARD_ID: &[u8; 5] = b"CD001";

    pub const TYPE_AT: usize = 0;
    pub const STANDARD_ID_AT: Range<usize> = 1..6;
    pub const VOLUME_ID_AT: Range<usize> = 40..72;
    pub const ESCAPE_SEQUENCES_AT: Range<usize> = 88..91;
    pub const BLOCK_SIZE_AT: Range<usize> = 128..130;
    pub const ROOT_RECORD_AT: Range<usize> = 156..190;

    /// The three escape sequences that mark a supplementary descriptor as Joliet: `%/@`, `%/C`
    /// and `%/E`, for UCS-2 levels 1 to 3.
    pub const JOLIET_ESCAPES: [&[u8; 3]; 3] = [b"%/@", b"%/C", b"%/E"];
}

raw_enum! {
    /// The type of a volume descriptor.
    enum DescriptorType(u8) as "volume descriptor type" {
        /// A boot record.
        Boot = 0,
        /// The primary volume descriptor.
        Primary = 1,
        /// A supplementary volume descriptor, which a Joliet tree hangs from.
        Supplementary = 2,
        /// A volume partition descriptor.
        Partition = 3,
        /// The end of the set of descriptors.
        Terminator = 255,
    }
}

/// The layout of a directory record.
mod record_layout {
    /// The bytes of a record before its name.
    pub const FIXED_BYTES: usize = 33;

    pub const EXTENT_AT: usize = 2;
    pub const LENGTH_AT: usize = 10;
    pub const FLAGS_AT: usize = 25;
    pub const UNIT_SIZE_AT: usize = 26;
    pub const NAME_LENGTH_AT: usize = 32;

    /// The name of the entry for a directory itself.
    pub const SELF_NAME: u8 = 0;

    /// The name of the entry for a directory's parent.
    pub const PARENT_NAME: u8 = 1;
}

bitflags::bitflags! {
    /// The flags of a directory record.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    struct RecordFlags: u8 {
        /// The record is a directory.
        const DIRECTORY = 1 << 1;
        /// The file continues in another record.
        const MORE_EXTENTS = 1 << 7;
        const _ = !0;
    }
}

/// Limits past which a directory tree is taken to be damaged.
mod limits {
    pub const DEPTH: usize = 32;
    pub const ENTRIES: usize = 262_144;
    pub const DIRECTORY_BYTES: u32 = 16 * 1024 * 1024;
}

/// Why a volume could not be read.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum Error {
    /// The stream under the volume failed.
    #[error(transparent)]
    Io(#[from] io::Error),
    /// Sector 16 does not start a set of ISO 9660 volume descriptors with a primary one.
    #[error("no ISO 9660 volume descriptor found")]
    NoVolume,
    /// The volume's logical blocks are another size than its sectors.
    #[error("the volume uses {0}-byte blocks; only 2048-byte blocks are read")]
    BlockSize(u16),
    /// A directory's records do not fit its extent.
    #[error("directory /{0} is malformed")]
    Directory(String),
    /// A file or directory's extent runs past the last sector.
    #[error("/{0} lies past the end of the volume, so the image is probably cut short")]
    PastEnd(String),
    /// A file is split across extents or interleaved.
    #[error("/{0} is split into several extents or interleaved, which is not read")]
    Fragmented(String),
    /// The tree loops back on itself, is nested beyond 32 levels or has too many entries to be
    /// real.
    #[error("the directory tree loops or is implausibly large")]
    Tree,
    /// A directory was opened as a file.
    #[error("/{0} is a directory")]
    NotAFile(String),
}

#[derive(Debug, Clone)]
struct Node {
    name: String,
    lba: u32,
    len: u32,
    /// Indices of a directory's entries, sorted by name without regard to ASCII case.
    children: Option<Vec<usize>>,
}

/// The directory tree of a volume.
#[derive(Debug, Clone)]
pub struct Volume {
    id: String,
    joliet: bool,
    nodes: Vec<Node>,
}

/// A file or directory of a [`Volume`].
#[derive(Debug, Clone, Copy)]
pub struct Entry<'a> {
    volume: &'a Volume,
    index: usize,
}

struct Record {
    name: String,
    lba: u32,
    len: u32,
    flags: RecordFlags,
    interleaved: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Names {
    Primary,
    Joliet,
}

impl Volume {
    /// Reads the volume descriptors and the whole directory tree from `reader`, a stream of the
    /// data track's 2,048-byte sectors.
    ///
    /// # Errors
    ///
    /// Any [`Error`] except [`Error::NotAFile`].
    pub fn read<R: Read + Seek>(reader: &mut R) -> Result<Self, Error> {
        let size = reader.seek(SeekFrom::End(0))?;
        let (id, names, root) = read_descriptors(reader)?;
        let mut volume = Self {
            id,
            joliet: names == Names::Joliet,
            nodes: vec![Node {
                name: String::new(),
                lba: root.lba,
                len: root.len,
                children: Some(Vec::new()),
            }],
        };
        let mut visited = HashSet::new();
        let mut pending = vec![(0_usize, String::new(), 0_usize)];
        while let Some((index, path, depth)) = pending.pop() {
            let (lba, len) = (volume.nodes[index].lba, volume.nodes[index].len);
            if depth > limits::DEPTH || !visited.insert(lba) {
                return Err(Error::Tree);
            }
            let extent = read_directory(reader, size, lba, len).map_err(|error| match error {
                DirectoryError::Io(error) => Error::Io(error),
                DirectoryError::PastEnd => Error::PastEnd(path.clone()),
            })?;
            let mut children = Vec::new();
            for record in records(&extent, names) {
                let record = record.ok_or_else(|| Error::Directory(path.clone()))?;
                let child_path = if path.is_empty() {
                    record.name.clone()
                } else {
                    format!("{path}/{}", record.name)
                };
                if record.flags.contains(RecordFlags::MORE_EXTENTS) || record.interleaved {
                    return Err(Error::Fragmented(child_path));
                }
                if u64::from(record.lba) * BLOCK + u64::from(record.len) > size {
                    return Err(Error::PastEnd(child_path));
                }
                if volume.nodes.len() >= limits::ENTRIES {
                    return Err(Error::Tree);
                }
                let child = volume.nodes.len();
                let is_directory = record.flags.contains(RecordFlags::DIRECTORY);
                if is_directory {
                    pending.push((child, child_path, depth + 1));
                }
                volume.nodes.push(Node {
                    name: record.name,
                    lba: record.lba,
                    len: record.len,
                    children: is_directory.then(Vec::new),
                });
                children.push(child);
            }
            children.sort_by_cached_key(|&child| volume.nodes[child].name.to_ascii_lowercase());
            children.dedup_by(|a, b| volume.nodes[*a].name.eq_ignore_ascii_case(&volume.nodes[*b].name));
            volume.nodes[index].children = Some(children);
        }
        Ok(volume)
    }

    /// The volume identifier, without its padding.
    #[must_use]
    pub fn id(&self) -> &str {
        &self.id
    }

    /// Whether names come from a Joliet tree. Otherwise they are the primary tree's, upper case
    /// and at most 8.3 on most discs.
    #[must_use]
    pub fn has_joliet_names(&self) -> bool {
        self.joliet
    }

    /// The root directory.
    #[must_use]
    pub fn root(&self) -> Entry<'_> {
        Entry {
            volume: self,
            index: 0,
        }
    }

    /// The entry at `path`, whose parts are separated by `/` or `\` and matched without regard to
    /// ASCII case. An empty path is the root.
    #[must_use]
    pub fn find(&self, path: &str) -> Option<Entry<'_>> {
        path.split(['/', '\\'])
            .filter(|part| !part.is_empty())
            .try_fold(self.root(), |directory, part| directory.child(part))
    }

    /// Opens a file as a stream of its bytes, read through `reader`, which must be a stream over
    /// the same sectors the volume was read from.
    ///
    /// # Errors
    ///
    /// [`Error::NotAFile`] when `entry` is a directory.
    pub fn open<R: Read + Seek>(&self, reader: R, entry: Entry<'_>) -> Result<Extent<R>, Error> {
        if entry.is_directory() {
            return Err(Error::NotAFile(entry.name().to_owned()));
        }
        let node = entry.node();
        Ok(Extent {
            inner: reader,
            start: u64::from(node.lba) * BLOCK,
            len: u64::from(node.len),
            pos: 0,
        })
    }

    /// Reads a whole file into memory through `reader`.
    ///
    /// # Errors
    ///
    /// [`Error::NotAFile`] when `entry` is a directory and [`Error::Io`] when the read fails.
    pub fn read_file<R: Read + Seek>(&self, reader: R, entry: Entry<'_>) -> Result<Vec<u8>, Error> {
        let mut extent = self.open(reader, entry)?;
        let mut out = Vec::new();
        extent.read_to_end(&mut out)?;
        Ok(out)
    }
}

impl<'a> Entry<'a> {
    fn node(&self) -> &'a Node {
        &self.volume.nodes[self.index]
    }

    /// The entry's name, without the `;1` version suffix. The root's name is empty.
    #[must_use]
    pub fn name(&self) -> &'a str {
        &self.node().name
    }

    /// Whether the entry is a directory.
    #[must_use]
    pub fn is_directory(&self) -> bool {
        self.node().children.is_some()
    }

    /// A file's length in bytes.
    #[must_use]
    pub fn len(&self) -> u64 {
        u64::from(self.node().len)
    }

    /// Whether a file holds no bytes.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.node().len == 0
    }

    /// A directory's entries in name order; nothing for a file.
    pub fn entries(&self) -> impl Iterator<Item = Entry<'a>> + use<'a> {
        let volume = self.volume;
        self.children().iter().map(move |&index| Entry { volume, index })
    }

    /// The entry called `name` in this directory, matched without regard to ASCII case.
    #[must_use]
    pub fn child(&self, name: &str) -> Option<Entry<'a>> {
        let wanted = name.to_ascii_lowercase();
        let children = self.children();
        children
            .binary_search_by(|&child| {
                self.volume.nodes[child]
                    .name
                    .to_ascii_lowercase()
                    .as_str()
                    .cmp(wanted.as_str())
            })
            .ok()
            .map(|at| Entry {
                volume: self.volume,
                index: children[at],
            })
    }

    fn children(&self) -> &'a [usize] {
        self.node().children.as_deref().unwrap_or_default()
    }
}

/// The bytes of one file of a volume, as a stream.
#[derive(Debug)]
pub struct Extent<R> {
    inner: R,
    start: u64,
    len: u64,
    pos: u64,
}

impl<R> Extent<R> {
    /// The file's length in bytes.
    #[must_use]
    pub fn len(&self) -> u64 {
        self.len
    }

    /// Whether the file holds no bytes.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }
}

impl<R: Read + Seek> Read for Extent<R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let left = self.len.saturating_sub(self.pos);
        let want = buf.len().min(usize::try_from(left).unwrap_or(usize::MAX));
        if want == 0 {
            return Ok(0);
        }
        self.inner.seek(SeekFrom::Start(self.start + self.pos))?;
        let read = self.inner.read(&mut buf[..want])?;
        self.pos += read as u64;
        Ok(read)
    }
}

impl<R: Read + Seek> Seek for Extent<R> {
    fn seek(&mut self, to: SeekFrom) -> io::Result<u64> {
        let target = match to {
            SeekFrom::Start(n) => Some(n),
            SeekFrom::End(delta) => self.len.checked_add_signed(delta),
            SeekFrom::Current(delta) => self.pos.checked_add_signed(delta),
        };
        self.pos = target.ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "seek out of range"))?;
        Ok(self.pos)
    }
}

/// Finds the volume id, which tree to take names from, and that tree's root record.
fn read_descriptors<R: Read + Seek>(reader: &mut R) -> Result<(String, Names, Record), Error> {
    let mut primary = None;
    let mut joliet = None;
    let mut block = [0; BLOCK_BYTES];
    for sector in descriptor::FIRST_SECTOR..descriptor::FIRST_SECTOR + descriptor::MAX_COUNT {
        reader.seek(SeekFrom::Start(sector * BLOCK))?;
        if reader.read_exact(&mut block).is_err()
            || block[descriptor::STANDARD_ID_AT] != *descriptor::STANDARD_ID
        {
            break;
        }
        let root = |names| record(&block[descriptor::ROOT_RECORD_AT], names);
        match DescriptorType::try_from(block[descriptor::TYPE_AT]) {
            Ok(DescriptorType::Primary) if primary.is_none() => {
                let [low, high] = block[descriptor::BLOCK_SIZE_AT] else {
                    return Err(Error::NoVolume);
                };
                let block_size = u16::from_le_bytes([low, high]);
                if usize::from(block_size) != BLOCK_BYTES {
                    return Err(Error::BlockSize(block_size));
                }
                let id = String::from_utf8_lossy(&block[descriptor::VOLUME_ID_AT])
                    .trim_end()
                    .to_owned();
                primary = root(Names::Primary).map(|root| (id, root));
            }
            Ok(DescriptorType::Supplementary) if joliet.is_none() => {
                let escapes = &block[descriptor::ESCAPE_SEQUENCES_AT];
                if descriptor::JOLIET_ESCAPES.iter().any(|known| escapes == *known) {
                    joliet = root(Names::Joliet);
                }
            }
            Ok(DescriptorType::Terminator) => break,
            _ => {}
        }
    }
    let (id, primary_root) = primary.ok_or(Error::NoVolume)?;
    Ok(match joliet {
        Some(root) => (id, Names::Joliet, root),
        None => (id, Names::Primary, primary_root),
    })
}

enum DirectoryError {
    Io(io::Error),
    PastEnd,
}

fn read_directory<R: Read + Seek>(
    reader: &mut R,
    size: u64,
    lba: u32,
    len: u32,
) -> Result<Vec<u8>, DirectoryError> {
    let start = u64::from(lba) * BLOCK;
    if len > limits::DIRECTORY_BYTES || start + u64::from(len) > size {
        return Err(DirectoryError::PastEnd);
    }
    let mut extent = vec![0; tt_formats::bytes::to_usize(len)];
    reader
        .seek(SeekFrom::Start(start))
        .and_then(|_| reader.read_exact(&mut extent))
        .map_err(DirectoryError::Io)?;
    Ok(extent)
}

/// The records of a directory extent, without the entries for the directory itself and its
/// parent. `None` marks a record that does not fit its sector.
fn records(extent: &[u8], names: Names) -> impl Iterator<Item = Option<Record>> + '_ {
    let mut at = 0;
    let mut failed = false;
    std::iter::from_fn(move || {
        while !failed && at < extent.len() {
            let length = usize::from(extent[at]);
            if length == 0 {
                at = (at / BLOCK_BYTES + 1) * BLOCK_BYTES;
                continue;
            }
            let sector_end = (at / BLOCK_BYTES + 1) * BLOCK_BYTES;
            let Some(bytes) = extent.get(at..at + length).filter(|_| at + length <= sector_end) else {
                failed = true;
                return Some(None);
            };
            at += length;
            match record(bytes, names) {
                Some(found) if found.name.is_empty() => {}
                Some(found) => return Some(Some(found)),
                None => {
                    failed = true;
                    return Some(None);
                }
            }
        }
        None
    })
}

/// Decodes one directory record. The entries for a directory itself and its parent, whose names
/// are the single bytes 0 and 1, come back with an empty name.
fn record(bytes: &[u8], names: Names) -> Option<Record> {
    use record_layout::{EXTENT_AT, FIXED_BYTES, FLAGS_AT, LENGTH_AT, NAME_LENGTH_AT, UNIT_SIZE_AT};
    let le32 = |at: usize| Reader::at(bytes, at).and_then(|mut field| field.u32()).ok();
    let name_length = usize::from(*bytes.get(NAME_LENGTH_AT)?);
    let raw = bytes.get(FIXED_BYTES..FIXED_BYTES + name_length)?;
    let name = if matches!(raw, [record_layout::SELF_NAME | record_layout::PARENT_NAME]) {
        String::new()
    } else {
        let decoded = match names {
            Names::Primary => String::from_utf8_lossy(raw).into_owned(),
            Names::Joliet => {
                let units: Vec<u16> = raw
                    .as_chunks()
                    .0
                    .iter()
                    .copied()
                    .map(u16::from_be_bytes)
                    .collect();
                String::from_utf16_lossy(&units)
            }
        };
        let name = decoded.split_once(';').map_or(decoded.as_str(), |(name, _)| name);
        let name = name.strip_suffix('.').unwrap_or(name);
        if name.is_empty() {
            return None;
        }
        name.to_owned()
    };
    Some(Record {
        name,
        lba: le32(EXTENT_AT)?,
        len: le32(LENGTH_AT)?,
        flags: RecordFlags::from_bits_retain(*bytes.get(FLAGS_AT)?),
        interleaved: *bytes.get(UNIT_SIZE_AT)? != 0,
    })
}

#[cfg(test)]
mod tests;
