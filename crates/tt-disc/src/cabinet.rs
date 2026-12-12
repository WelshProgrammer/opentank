//! InstallShield 5 cabinets: the file table of a header and the file data of its `.cab` volume.
//!
//! The header lists every file with its sizes and where its data starts in the volume, and
//! gathers the files into named file groups. Its components say where on the target machine
//! each file group installs. A compressed file's data is a run of chunks, each a 16-bit length
//! followed by that many bytes of raw deflate.
//!
//! The two pressings of the CD carry cabinets of two builds of InstallShield 5 ([`Build`]). The
//! 2000 pressing's keeps its header in a `.hdr` file beside the volume and records the MD5 of
//! every file. The 1999 pressing's keeps its header at the front of the volume
//! ([`volume_header`]) and records no checksum.
//!
//! Only single-volume cabinets of those two builds are read.

use std::io::{self, Read, Seek, SeekFrom, Write};
use std::ops::Range;

use flate2::{Decompress, FlushDecompress, Status};
use md5::{Digest, Md5};

use tt_formats::Parse;
use tt_formats::bytes::{Reader, Truncated};
use tt_formats::raw::raw_enum;

/// What a header and a cabinet volume both start with.
const SIGNATURE: &[u8; 4] = b"ISc(";

/// The one major version of InstallShield whose cabinets are read.
const SUPPORTED_VERSION: u32 = 5;

raw_enum! {
    /// The builds of InstallShield 5 whose cabinets are read, each named by the version field
    /// its headers and volumes carry.
    pub enum Build(u32) as "cabinet version field" {
        /// The build of the 1999 pressing's installer. Its headers record no checksum, so
        /// [`Cabinet::extract`] checks a file by its extracted size alone, and the unpack
        /// holds what comes out to the SHA-256 the retail release's file is known to have.
        Plain = 16_797_952,
        /// The build of the 2000 pressing's installer. Its headers record the MD5 of every
        /// file's contents.
        Checksummed = 16_798_209,
    }
}

/// Offsets into the cabinet descriptor.
mod descriptor {
    pub const FILE_TABLE_OFFSET_AT: usize = 12;
    pub const DIRECTORY_COUNT_AT: usize = 28;
    pub const FILE_COUNT_AT: usize = 40;
    pub const GROUP_LIST_HEADS_AT: usize = 62;
    pub const COMPONENT_LIST_HEADS_AT: usize = 346;

    /// Heads in each of the two tables of list heads.
    pub const LIST_HEADS: usize = 71;

    /// The most file groups or components a header is taken to hold before its lists are
    /// judged to loop.
    pub const MAX_LIST_ENTRIES: usize = 4096;
}

/// Offsets into a file descriptor. The name offset, directory index, flags and two sizes sit
/// at its start, one after another, and the MD5 of [`Build::Checksummed`](super::Build) follows
/// the data offset.
mod file_descriptor {
    pub const DATA_OFFSET_AT: usize = 38;
}

/// Offsets into a file group descriptor.
mod group_descriptor {
    pub const FIRST_FILE_AT: usize = 76;
}

/// Offsets into a component descriptor.
mod component_descriptor {
    pub const DESTINATION_AT: usize = 28;
    pub const GROUP_COUNT_AT: usize = 112;
}

/// Bytes of the length that heads each chunk of a compressed file.
const CHUNK_LENGTH_BYTES: usize = 2;

/// The size of the buffer a chunk inflates into.
const INFLATE_BUFFER_BYTES: usize = 32 * 1024;

/// An MD5 digest.
pub type Md5Digest = [u8; 16];

bitflags::bitflags! {
    /// The flags of a file descriptor.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
    pub(crate) struct FileFlags: u16 {
        /// The file continues in another volume.
        const SPLIT = 1;
        /// The file's data is obfuscated.
        const OBFUSCATED = 1 << 1;
        /// The file's data is deflated.
        const COMPRESSED = 1 << 2;
        /// The entry is a placeholder with no file.
        const INVALID = 1 << 3;
        const _ = !0;
    }
}

/// Why a cabinet could not be read.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum Error {
    /// The stream under the cabinet volume failed.
    #[error(transparent)]
    Io(#[from] io::Error),
    /// The header ends before one of its tables does.
    #[error("the cabinet header is cut short: {0}")]
    Truncated(#[from] Truncated),
    /// The header or the volume does not start with the InstallShield signature.
    #[error("not an InstallShield cabinet")]
    Signature,
    /// The cabinet was written by another major version of InstallShield.
    #[error("the cabinet is from InstallShield {0}; only version 5 is read")]
    Version(u32),
    /// The cabinet was written by a build of InstallShield 5 other than the two in [`Build`],
    /// so the layout of its file table is not known.
    #[error("the cabinet's version field is {0}, which is neither build of InstallShield 5 that is read")]
    Build(u32),
    /// An entry of the file table names a folder the header does not have.
    #[error("the cabinet header's file table is malformed")]
    Files,
    /// A file group names files the file table does not have, or the group lists loop.
    #[error("the cabinet header's file groups are malformed")]
    Groups,
    /// The component lists loop.
    #[error("the cabinet header's components are malformed")]
    Components,
    /// The file is a placeholder, or its data is kept outside the cabinet.
    #[error("{0} is not stored in the cabinet")]
    NotStored(String),
    /// The file continues in another volume or is obfuscated.
    #[error("{0} is split across volumes or obfuscated, which is not read")]
    Unsupported(String),
    /// The file's data does not inflate to the size the header gives.
    #[error("{name} is damaged: {reason}")]
    Damaged {
        /// The file.
        name: String,
        /// What is wrong with its data.
        reason: &'static str,
    },
    /// The file's contents do not hash to the MD5 the header gives.
    #[error("{0} does not match the checksum in the cabinet header")]
    Checksum(String),
}

/// The values a header and a volume both start with.
struct Front {
    build: Build,
    descriptor_at: usize,
    /// The descriptor's size, which is 0 in a volume whose header is a file of its own.
    descriptor_bytes: usize,
    /// Where the header ends. In a volume that carries its header the files' data starts here.
    end: usize,
}

impl Front {
    /// The signature and the five 32-bit values after it.
    const BYTES: usize = 24;

    fn parse(bytes: &[u8]) -> Result<Self, Error> {
        let mut front = Reader::new(bytes);
        if front.bytes(SIGNATURE.len()).ok() != Some(SIGNATURE) {
            return Err(Error::Signature);
        }
        let field = front.u32()?;
        let version = major_version(field);
        if version != SUPPORTED_VERSION {
            return Err(Error::Version(version));
        }
        let build = Build::try_from(field).map_err(|_| Error::Build(field))?;
        let _volume_info = front.u32()?;
        Ok(Self {
            build,
            descriptor_at: front.size()?,
            descriptor_bytes: front.size()?,
            end: front.size()?,
        })
    }
}

/// Reads the header that `volume`, a `.cab`, carries at its own front, without reading the
/// files' data after it. `None` when the volume's header is the `.hdr` file beside it.
///
/// # Errors
///
/// [`Error::Signature`], [`Error::Version`] or [`Error::Build`] when `volume` is no cabinet
/// that is read, [`Error::Truncated`] when it ends inside its header and [`Error::Io`] when a
/// read fails.
pub fn volume_header<R: Read + Seek>(volume: &mut R) -> Result<Option<Vec<u8>>, Error> {
    let mut header = Vec::new();
    volume.seek(SeekFrom::Start(0))?;
    volume
        .by_ref()
        .take(Front::BYTES as u64)
        .read_to_end(&mut header)?;
    let front = Front::parse(&header)?;
    if front.descriptor_bytes == 0 {
        return Ok(None);
    }
    let rest = front.end.saturating_sub(header.len());
    volume.by_ref().take(rest as u64).read_to_end(&mut header)?;
    if header.len() < front.end {
        return Err(Error::Truncated(Truncated {
            offset: header.len(),
            needed: front.end - header.len(),
        }));
    }
    Ok(Some(header))
}

/// One entry of the file table.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct FileEntry {
    name: String,
    directory: String,
    flags: FileFlags,
    expanded_size: u32,
    compressed_size: u32,
    data_offset: u32,
    md5: Option<Md5Digest>,
}

impl FileEntry {
    /// The file's name. It comes from the cabinet as written and may hold any characters. A
    /// placeholder has none.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The folder the file goes in, relative to where its file group installs. Empty for the
    /// group's own folder.
    #[must_use]
    pub fn directory(&self) -> &str {
        &self.directory
    }

    /// The file's length once extracted.
    #[must_use]
    pub fn len(&self) -> u64 {
        u64::from(self.expanded_size)
    }

    /// Whether the file is empty once extracted.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.expanded_size == 0
    }

    /// The MD5 of the file's contents, which a cabinet of [`Build::Checksummed`] records.
    #[must_use]
    pub fn md5(&self) -> Option<Md5Digest> {
        self.md5
    }

    /// Whether the cabinet holds the file's data. Placeholder entries and files the installer
    /// keeps loose beside the cabinet do not.
    #[must_use]
    pub fn is_stored(&self) -> bool {
        !self.flags.contains(FileFlags::INVALID) && self.data_offset != 0
    }
}

/// A named run of the file table.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct FileGroup {
    name: String,
    files: Range<usize>,
}

impl FileGroup {
    /// The group's name.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The positions of the group's entries in the file table.
    #[must_use]
    pub fn files(&self) -> Range<usize> {
        self.files.clone()
    }
}

/// A component: file groups and the place they install to.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Component {
    name: String,
    destination: String,
    groups: Vec<String>,
}

impl Component {
    /// The component's name.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Where the component's files install, as the installer writes it: a variable in angle
    /// brackets such as `<TARGETDIR>`, then folders separated by backslashes.
    #[must_use]
    pub fn destination(&self) -> &str {
        &self.destination
    }

    /// The names of the component's file groups.
    #[must_use]
    pub fn groups(&self) -> &[String] {
        &self.groups
    }
}

/// The file table, file groups and components of a cabinet header.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Cabinet {
    build: Build,
    files: Vec<FileEntry>,
    groups: Vec<FileGroup>,
    components: Vec<Component>,
}

impl Cabinet {
    /// The build of InstallShield 5 that wrote the cabinet.
    #[must_use]
    pub fn build(&self) -> Build {
        self.build
    }

    /// The components, in the order the header lists them.
    #[must_use]
    pub fn components(&self) -> &[Component] {
        &self.components
    }

    /// Every entry of the file table, in table order.
    #[must_use]
    pub fn files(&self) -> &[FileEntry] {
        &self.files
    }

    /// The file groups, in the order the header lists them.
    #[must_use]
    pub fn groups(&self) -> &[FileGroup] {
        &self.groups
    }

    /// The group called `name`, matched exactly.
    #[must_use]
    pub fn group(&self, name: &str) -> Option<&FileGroup> {
        self.groups.iter().find(|group| group.name == name)
    }

    /// The entries of a group, in table order.
    #[must_use]
    pub fn group_files(&self, group: &FileGroup) -> &[FileEntry] {
        self.files.get(group.files.clone()).unwrap_or_default()
    }

    /// Extracts `file` from `volume`, the `.cab` this header belongs to, and writes it to `out`.
    /// The contents are checked against the header's size, and against its MD5 when the header
    /// records one.
    ///
    /// # Errors
    ///
    /// [`Error::NotStored`] and [`Error::Unsupported`] for entries with nothing to read here,
    /// [`Error::Signature`] when `volume` is no cabinet, [`Error::Damaged`] or
    /// [`Error::Checksum`] when the data is wrong, and [`Error::Io`] when a read or write fails.
    /// `out` may have been written to before an error is returned.
    pub fn extract<R, W>(&self, volume: &mut R, file: &FileEntry, out: &mut W) -> Result<(), Error>
    where
        R: Read + Seek,
        W: Write,
    {
        if !file.is_stored() {
            return Err(Error::NotStored(file.name.clone()));
        }
        if file.flags.intersects(FileFlags::SPLIT | FileFlags::OBFUSCATED) {
            return Err(Error::Unsupported(file.name.clone()));
        }
        let mut signature = [0; SIGNATURE.len()];
        volume.seek(SeekFrom::Start(0))?;
        if volume.read_exact(&mut signature).is_err() || &signature != SIGNATURE {
            return Err(Error::Signature);
        }
        volume.seek(SeekFrom::Start(u64::from(file.data_offset)))?;
        let mut sink = Checked {
            out,
            hash: file.md5.map(|_| Md5::new()),
            left: file.len(),
        };
        let damaged = |reason| Error::Damaged {
            name: file.name.clone(),
            reason,
        };
        if file.flags.contains(FileFlags::COMPRESSED) {
            inflate_chunks(volume, u64::from(file.compressed_size), &mut sink).map_err(
                |error| match error {
                    ChunkError::Io(error) if error.kind() == io::ErrorKind::UnexpectedEof => {
                        damaged("the cabinet ends inside the file")
                    }
                    ChunkError::Io(error) => Error::Io(error),
                    ChunkError::Damaged(reason) => damaged(reason),
                },
            )?;
        } else {
            let copied = io::copy(&mut volume.take(file.len()), &mut sink)?;
            if copied != file.len() {
                return Err(damaged("the cabinet ends inside the file"));
            }
        }
        if sink.left != 0 {
            return Err(damaged("the data is shorter than the header says"));
        }
        let matches = sink
            .hash
            .zip(file.md5)
            .is_none_or(|(hash, md5)| hash.finalize().as_slice() == md5);
        if !matches {
            return Err(Error::Checksum(file.name.clone()));
        }
        Ok(())
    }
}

impl Parse<'_> for Cabinet {
    type Error = Error;

    /// Parses a cabinet header: the `.hdr` file beside the `.cab`, or what [`volume_header`]
    /// reads from the `.cab` itself.
    fn parse(header: &[u8]) -> Result<Self, Error> {
        let front = Front::parse(header)?;
        let descriptor = header.get(front.descriptor_at..).ok_or(Truncated {
            offset: header.len(),
            needed: 0,
        })?;

        let table_at = Reader::at(descriptor, descriptor::FILE_TABLE_OFFSET_AT)?.size()?;
        let directory_count = Reader::at(descriptor, descriptor::DIRECTORY_COUNT_AT)?.size()?;
        let file_count = Reader::at(descriptor, descriptor::FILE_COUNT_AT)?.size()?;
        let table = descriptor.get(table_at..).ok_or(Truncated {
            offset: table_at,
            needed: 0,
        })?;
        let mut offsets = Reader::new(table);
        let mut directories = Vec::new();
        for _ in 0..directory_count {
            directories.push(string(table, offsets.size()?)?);
        }
        let mut files = Vec::new();
        for _ in 0..file_count {
            files.push(file_entry(table, offsets.size()?, &directories, front.build)?);
        }

        let mut groups = Vec::new();
        for (name, at) in list(descriptor, descriptor::GROUP_LIST_HEADS_AT, Error::Groups)? {
            let mut range = Reader::at(descriptor, at.saturating_add(group_descriptor::FIRST_FILE_AT))?;
            let (first, last) = (range.size()?, range.size()?);
            if first > last || last >= files.len() {
                return Err(Error::Groups);
            }
            groups.push(FileGroup {
                name,
                files: first..last + 1,
            });
        }
        let mut components = Vec::new();
        for (name, at) in list(descriptor, descriptor::COMPONENT_LIST_HEADS_AT, Error::Components)? {
            let destination = Reader::at(
                descriptor,
                at.saturating_add(component_descriptor::DESTINATION_AT),
            )?
            .size()?;
            let mut fields = Reader::at(
                descriptor,
                at.saturating_add(component_descriptor::GROUP_COUNT_AT),
            )?;
            let group_count = fields.u16()?;
            let names_at = fields.size()?;
            // A component with no file groups has no table of them, and its offset leads nowhere.
            let groups = if group_count == 0 {
                Vec::new()
            } else {
                let mut names = Reader::at(descriptor, names_at)?;
                (0..group_count)
                    .map(|_| string(descriptor, names.size()?))
                    .collect::<Result<_, _>>()?
            };
            components.push(Component {
                name,
                destination: string(descriptor, destination)?,
                groups,
            });
        }
        Ok(Self {
            build: front.build,
            files,
            groups,
            components,
        })
    }
}

/// The major version in a header's version field. When the field's top byte is 1 the major
/// version is the high half of its second byte; otherwise the low 16 bits hold the version as
/// a decimal number, the major version times 100.
fn major_version(field: u32) -> u32 {
    const PACKED_MARK: u8 = 1;
    const HALF_BYTE_VALUES: u8 = 16;
    const DECIMAL_MAJOR_UNIT: u16 = 100;
    let [low, second, _, top] = field.to_le_bytes();
    if top == PACKED_MARK {
        u32::from(second / HALF_BYTE_VALUES)
    } else {
        u32::from(u16::from_le_bytes([low, second]) / DECIMAL_MAJOR_UNIT)
    }
}

/// The name and the descriptor offset of every entry of the lists whose 71 heads start at
/// `heads_at`. Each entry is three offsets: its name, its descriptor and the next entry. Lists
/// that loop give `looped`.
fn list(descriptor: &[u8], heads_at: usize, looped: Error) -> Result<Vec<(String, usize)>, Error> {
    let mut entries = Vec::new();
    let mut heads = Reader::at(descriptor, heads_at)?;
    for _ in 0..descriptor::LIST_HEADS {
        let mut next = heads.size()?;
        while next != 0 {
            if entries.len() >= descriptor::MAX_LIST_ENTRIES {
                return Err(looped);
            }
            let mut link = Reader::at(descriptor, next)?;
            let name = string(descriptor, link.size()?)?;
            entries.push((name, link.size()?));
            next = link.size()?;
        }
    }
    Ok(entries)
}

/// The zero-terminated string at `offset`, read as Latin-1.
fn string(data: &[u8], offset: usize) -> Result<String, Truncated> {
    let tail = data.get(offset..).ok_or(Truncated { offset, needed: 1 })?;
    let end = tail.iter().position(|&byte| byte == 0).ok_or(Truncated {
        offset: data.len(),
        needed: 1,
    })?;
    Ok(tail[..end].iter().copied().map(char::from).collect())
}

/// The file descriptor at `offset` of the file table. A placeholder has no name: what its
/// descriptor holds in place of one leads to no string, and on the 1999 pressing to nowhere in
/// the header, so nothing is read for it.
fn file_entry(table: &[u8], offset: usize, directories: &[String], build: Build) -> Result<FileEntry, Error> {
    let mut fields = Reader::at(table, offset)?;
    let name_at = fields.size()?;
    let directory = directories.get(fields.size()?).ok_or(Error::Files)?.clone();
    let flags = FileFlags::from_bits_retain(fields.u16()?);
    let expanded_size = fields.u32()?;
    let compressed_size = fields.u32()?;
    let mut tail = Reader::at(table, offset.saturating_add(file_descriptor::DATA_OFFSET_AT))?;
    let data_offset = tail.u32()?;
    let md5 = match build {
        Build::Plain => None,
        Build::Checksummed => Some(tail.array()?),
    };
    let name = if flags.contains(FileFlags::INVALID) {
        String::new()
    } else {
        string(table, name_at)?
    };
    Ok(FileEntry {
        name,
        directory,
        flags,
        expanded_size,
        compressed_size,
        data_offset,
        md5,
    })
}

/// Passes bytes on to a writer, hashing them when there is a checksum to compare with, and
/// refuses more than the file's length.
struct Checked<'a, W> {
    out: &'a mut W,
    hash: Option<Md5>,
    left: u64,
}

impl<W: Write> Write for Checked<'_, W> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.left = self
            .left
            .checked_sub(bytes.len() as u64)
            .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "more data than the header says"))?;
        self.out.write_all(bytes)?;
        if let Some(hash) = &mut self.hash {
            hash.update(bytes);
        }
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        self.out.flush()
    }
}

enum ChunkError {
    Io(io::Error),
    Damaged(&'static str),
}

impl From<io::Error> for ChunkError {
    fn from(error: io::Error) -> Self {
        if error.kind() == io::ErrorKind::InvalidData {
            Self::Damaged("the data is longer than the header says")
        } else {
            Self::Io(error)
        }
    }
}

/// Inflates `compressed` bytes of length-prefixed raw deflate chunks from `volume` into `out`.
fn inflate_chunks<R: Read, W: Write>(volume: &mut R, compressed: u64, out: &mut W) -> Result<(), ChunkError> {
    let mut left = compressed;
    let mut chunk = Vec::new();
    let mut buffer = vec![0; INFLATE_BUFFER_BYTES];
    let mut inflater = Decompress::new(false);
    while left > 0 {
        let mut length = [0; CHUNK_LENGTH_BYTES];
        volume.read_exact(&mut length)?;
        let length = u16::from_le_bytes(length);
        left = left
            .checked_sub(CHUNK_LENGTH_BYTES as u64 + u64::from(length))
            .ok_or(ChunkError::Damaged(
                "a chunk runs past the end of the file's data",
            ))?;
        chunk.resize(usize::from(length), 0);
        volume.read_exact(&mut chunk)?;
        inflater.reset(false);
        let mut input = chunk.as_slice();
        loop {
            let (read_before, written_before) = (inflater.total_in(), inflater.total_out());
            let status = inflater
                .decompress(input, &mut buffer, FlushDecompress::Finish)
                .map_err(|_| ChunkError::Damaged("a chunk is not valid deflate data"))?;
            let read = usize::try_from(inflater.total_in() - read_before).unwrap_or(usize::MAX);
            let written = usize::try_from(inflater.total_out() - written_before).unwrap_or(usize::MAX);
            out.write_all(&buffer[..written])?;
            input = input.get(read..).unwrap_or_default();
            match status {
                Status::StreamEnd => break,
                Status::Ok | Status::BufError if read == 0 && written == 0 => {
                    return Err(ChunkError::Damaged("a chunk ends before its deflate stream does"));
                }
                Status::Ok | Status::BufError => {}
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;
