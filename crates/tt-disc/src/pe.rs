//! Resources of a Windows program, found through the resource directory of its Portable
//! Executable image as Microsoft's PE/COFF specification lays it out.
//!
//! The DOS header points at the `PE\0\0` signature, which the COFF file header and the
//! optional header follow. The optional header's magic says whether the image is PE32 or
//! PE32+, which moves its data directories; the third of them is the resource table. The
//! section table turns the table's relative virtual address into a file offset.
//!
//! The resource table is a tree of three levels: type, name and language. Each directory
//! counts its named and numbered entries, and each entry is an identifier and an offset from
//! the table's start, with the top bit set for a subdirectory. A data entry at the bottom gives
//! the resource's relative virtual address and its size.

use tt_formats::bytes::{Truncated, slice, to_usize, u16_at, u32_at};

/// The resource type of a device-independent bitmap, `RT_BITMAP`.
pub const BITMAP: u32 = 2;

/// Where the DOS header keeps the offset of the PE signature.
const SIGNATURE_OFFSET_AT: usize = 60;
const SIGNATURE: &[u8; 4] = b"PE\0\0";

/// The COFF file header's size and the fields read from it.
const FILE_HEADER: usize = 20;
const SECTION_COUNT_AT: usize = 2;
const OPTIONAL_SIZE_AT: usize = 16;

/// The optional header's magic numbers and where each places its data directories.
const PE32: u16 = 267;
const PE32_PLUS: u16 = 523;
const PE32_DIRECTORIES: usize = 96;
const PE32_PLUS_DIRECTORIES: usize = 112;
const PE32_DIRECTORY_COUNT_AT: usize = 92;
const PE32_PLUS_DIRECTORY_COUNT_AT: usize = 108;

/// The resource table's place among the data directories, and a directory's size.
const RESOURCE_DIRECTORY: usize = 2;
const DATA_DIRECTORY: usize = 8;

/// A section header's size and the fields read from it.
const SECTION_HEADER: usize = 40;
const VIRTUAL_SIZE_AT: usize = 8;
const VIRTUAL_ADDRESS_AT: usize = 12;
const RAW_SIZE_AT: usize = 16;
const RAW_OFFSET_AT: usize = 20;

/// A resource directory's size, where it counts its entries, and an entry's size.
const RESOURCE_HEADER: usize = 16;
const NAMED_COUNT_AT: usize = 12;
const NUMBERED_COUNT_AT: usize = 14;
const RESOURCE_ENTRY: usize = 8;

/// The bit of an entry's identifier that marks a name, and of its offset that marks a
/// subdirectory.
const HIGH_BIT: u32 = 1 << 31;

/// The most directories a lookup passes through, which a table that loops back on itself
/// cannot exceed.
const LEVELS: usize = 3;

/// Why a resource could not be found.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Error {
    /// The image ends before a structure it points to.
    #[error(transparent)]
    Truncated(#[from] Truncated),
    /// The image lacks the `MZ` or `PE\0\0` signature.
    #[error("not a Portable Executable image")]
    NotPe,
    /// The optional header's magic is neither PE32's nor PE32+'s.
    #[error("an optional header of magic {0}")]
    Magic(u16),
    /// The image has no resource table.
    #[error("no resource table")]
    NoResources,
    /// A relative virtual address lies in no section's data.
    #[error("the address {0} lies in no section")]
    Unmapped(u32),
    /// The table has no resource of this type and number.
    #[error("no resource of type {kind} numbered {number}")]
    Missing {
        /// The resource type.
        kind: u32,
        /// The resource's number.
        number: u32,
    },
}

/// The bytes of resource `number` of type `kind` in the image `bytes`, in the first language
/// the table lists for it.
///
/// # Errors
///
/// [`Error`] when the image is not a PE image, has no resource table, points outside itself,
/// or has no such resource.
pub fn resource(bytes: &[u8], kind: u32, number: u32) -> Result<&[u8], Error> {
    let image = Image::read(bytes)?;
    let table = image.offset_of(image.resources)?;
    let missing = Error::Missing { kind, number };
    let mut directory = 0;
    for (level, wanted) in [Some(kind), Some(number), None].into_iter().enumerate() {
        let entry = find(bytes, table, directory, wanted)?.ok_or(missing.clone())?;
        let is_directory = entry & HIGH_BIT != 0;
        let offset = to_usize(entry & !HIGH_BIT);
        if level + 1 < LEVELS {
            if !is_directory {
                return Err(missing);
            }
            directory = offset;
        } else {
            if is_directory {
                return Err(missing);
            }
            let address = u32_at(bytes, table + offset)?;
            let size = to_usize(u32_at(bytes, table + offset + 4)?);
            let start = image.offset_of(address)?;
            return Ok(slice(bytes, start, size)?);
        }
    }
    Err(missing)
}

/// The offset field of the entry of the directory at `directory`, from the table at
/// `table`, whose identifier is the number `wanted`, or of its first entry when `wanted` is
/// `None`. Named entries are passed over when a number is wanted.
fn find(bytes: &[u8], table: usize, directory: usize, wanted: Option<u32>) -> Result<Option<u32>, Error> {
    let at = table + directory;
    let named = usize::from(u16_at(bytes, at + NAMED_COUNT_AT)?);
    let numbered = usize::from(u16_at(bytes, at + NUMBERED_COUNT_AT)?);
    let first = at + RESOURCE_HEADER;
    for index in 0..named + numbered {
        let entry = first + index * RESOURCE_ENTRY;
        let id = u32_at(bytes, entry)?;
        let offset = u32_at(bytes, entry + 4)?;
        match wanted {
            None => return Ok(Some(offset)),
            Some(number) if id & HIGH_BIT == 0 && id == number => return Ok(Some(offset)),
            Some(_) => {}
        }
    }
    Ok(None)
}

/// What a lookup needs of the headers: the sections and the resource table's address.
struct Image<'a> {
    bytes: &'a [u8],
    sections: usize,
    count: usize,
    resources: u32,
}

impl<'a> Image<'a> {
    fn read(bytes: &'a [u8]) -> Result<Self, Error> {
        if bytes.get(..2) != Some(b"MZ") {
            return Err(Error::NotPe);
        }
        let signature = to_usize(u32_at(bytes, SIGNATURE_OFFSET_AT)?);
        if slice(bytes, signature, SIGNATURE.len())? != SIGNATURE {
            return Err(Error::NotPe);
        }
        let header = signature + SIGNATURE.len();
        let count = usize::from(u16_at(bytes, header + SECTION_COUNT_AT)?);
        let optional = header + FILE_HEADER;
        let optional_size = usize::from(u16_at(bytes, header + OPTIONAL_SIZE_AT)?);
        let (directories, count_at) = match u16_at(bytes, optional)? {
            PE32 => (PE32_DIRECTORIES, PE32_DIRECTORY_COUNT_AT),
            PE32_PLUS => (PE32_PLUS_DIRECTORIES, PE32_PLUS_DIRECTORY_COUNT_AT),
            other => return Err(Error::Magic(other)),
        };
        if to_usize(u32_at(bytes, optional + count_at)?) <= RESOURCE_DIRECTORY {
            return Err(Error::NoResources);
        }
        let resources = u32_at(
            bytes,
            optional + directories + RESOURCE_DIRECTORY * DATA_DIRECTORY,
        )?;
        if resources == 0 {
            return Err(Error::NoResources);
        }
        Ok(Self {
            bytes,
            sections: optional + optional_size,
            count,
            resources,
        })
    }

    /// The file offset of the relative virtual address `address`.
    fn offset_of(&self, address: u32) -> Result<usize, Error> {
        for index in 0..self.count {
            let at = self.sections + index * SECTION_HEADER;
            let virtual_size = u32_at(self.bytes, at + VIRTUAL_SIZE_AT)?;
            let start = u32_at(self.bytes, at + VIRTUAL_ADDRESS_AT)?;
            let raw_size = u32_at(self.bytes, at + RAW_SIZE_AT)?;
            let raw_offset = u32_at(self.bytes, at + RAW_OFFSET_AT)?;
            let size = if virtual_size == 0 { raw_size } else { virtual_size };
            let within = address.checked_sub(start).filter(|within| *within < size);
            if let Some(within) = within.filter(|within| *within < raw_size) {
                return Ok(to_usize(raw_offset) + to_usize(within));
            }
        }
        Err(Error::Unmapped(address))
    }
}

#[cfg(any(test, feature = "test-support"))]
pub mod build;
#[cfg(test)]
mod tests;
