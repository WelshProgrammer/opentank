//! IFF files: chunks with 4-character ids and big-endian 32-bit sizes, in a `FORM`.
//!
//! The game's IFF files are a `FORM` of type `CDAT`. Some of their chunks hold further chunks,
//! and some hold a whole nested `FORM`.
//!
//! A chunk of odd size is followed by one pad byte here, as the IFF standard has it. The game's
//! own reader steps over a chunk by its size alone and adds no pad byte. The files of the
//! retail disc that have been checked hold no chunk of odd size, so both readings give the same
//! chunks there.
//!
//! Every number in the files is big-endian. A chunk that has fields keeps them in a `DATA`
//! child, and a picture is a `DATA` of four words (x, y, width and height) and a `BODY` of
//! its width times its height of palette bytes, which may be padded past that.

use crate::bytes::{self, Reader, Truncated};
use crate::era::Era;

/// A chunk id or a form type: four characters.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct Id(pub [u8; 4]);

impl Id {
    /// The id of the chunk that wraps a file or a nested file.
    pub const FORM: Self = Self(*b"FORM");

    /// The form type of the game's files.
    pub const CDAT: Self = Self(*b"CDAT");

    /// The id of the chunk that holds another chunk's contents.
    pub const BODY: Self = Self(*b"BODY");

    /// The id of the chunk that holds another chunk's fields.
    pub const DATA: Self = Self(*b"DATA");

    /// The id of the chunk of the panel's picture or a screen's background.
    pub const PANL: Self = Self(*b"PANL");
}

/// What a chunk's size must be a multiple of for no pad byte to follow it.
const CHUNK_ALIGNMENT: u32 = 2;

impl std::fmt::Debug for Id {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{self}")
    }
}

impl std::fmt::Display for Id {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.0
            .iter()
            .try_for_each(|&byte| write!(f, "{}", byte.escape_ascii()))
    }
}

/// Why an IFF file could not be read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum Error {
    /// A chunk's header or contents run past the end of what holds it.
    #[error(transparent)]
    Truncated(#[from] Truncated),
    /// Where a `FORM` should be there is another chunk.
    #[error("expected a FORM chunk and found {0}")]
    NotAForm(Id),
    /// A `FORM` is of another type than the one asked for.
    #[error("expected a FORM of type {expected} and found type {found}")]
    FormType {
        /// The type asked for.
        expected: Id,
        /// The type the form has.
        found: Id,
    },
    /// Bytes follow the `FORM` that should be the whole of the data.
    #[error("{0} bytes follow the FORM")]
    Trailing(usize),
    /// A chunk that should be there is not.
    #[error("there is no {0} chunk")]
    Missing(Id),
    /// A `DATA` chunk is shorter than what is read from it.
    #[error("a {id} chunk's DATA is {len} bytes long")]
    ShortData {
        /// The chunk.
        id: Id,
        /// The length of its `DATA`.
        len: usize,
    },
    /// A picture is shorter than its width times its height.
    #[error("a {id} chunk's picture is {len} bytes long, short of {width} by {height}")]
    ShortPicture {
        /// The chunk.
        id: Id,
        /// The length of its `BODY`.
        len: usize,
        /// The picture's width.
        width: u16,
        /// The picture's height.
        height: u16,
    },
}

/// The big-endian `u16` at `offset` of `data`.
///
/// # Errors
///
/// [`Truncated`] when the value runs past the end.
pub fn u16_at(data: &[u8], offset: usize) -> Result<u16, Truncated> {
    let found = bytes::slice(data, offset, size_of::<u16>())?;
    Ok(u16::from_be_bytes([found[0], found[1]]))
}

/// One chunk: its id and its contents, without the pad byte.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Chunk<'a> {
    /// The chunk's id.
    pub id: Id,
    /// The chunk's contents.
    pub data: &'a [u8],
}

impl<'a> Chunk<'a> {
    /// The chunks the contents hold, for a chunk that is a list of chunks.
    #[must_use]
    pub fn chunks(&self) -> Chunks<'a> {
        chunks(self.data)
    }

    /// The first chunk called `id` among the chunks the contents hold.
    ///
    /// # Errors
    ///
    /// [`Error::Missing`] when there is none, and [`Error::Truncated`] when the contents are
    /// not a list of chunks up to that point.
    pub fn child(&self, id: Id) -> Result<Chunk<'a>, Error> {
        find(self.chunks(), id)
    }

    /// The contents of the chunk's `DATA` child, which must be at least `len` bytes long.
    ///
    /// # Errors
    ///
    /// [`Error::ShortData`] when it is shorter, and the errors of [`Chunk::child`].
    pub fn fields(&self, len: usize) -> Result<&'a [u8], Error> {
        let data = self.child(Id::DATA)?.data;
        if data.len() < len {
            return Err(Error::ShortData {
                id: self.id,
                len: data.len(),
            });
        }
        Ok(data)
    }
}

/// The chunks of `data`, one after another.
#[must_use]
pub fn chunks(data: &[u8]) -> Chunks<'_> {
    Chunks {
        reader: Reader::new(data),
    }
}

/// The first chunk called `id` in `chunks`.
///
/// # Errors
///
/// [`Error::Missing`] when there is none, and [`Error::Truncated`] when a chunk before it is
/// cut short.
pub fn find(mut chunks: Chunks<'_>, id: Id) -> Result<Chunk<'_>, Error> {
    chunks
        .find(|chunk| chunk.as_ref().map_or(true, |chunk| chunk.id == id))
        .unwrap_or(Err(Error::Missing(id)))
}

/// An iterator over the chunks of a run of bytes. It ends after the first error.
#[derive(Debug, Clone)]
pub struct Chunks<'a> {
    reader: Reader<'a>,
}

impl<'a> Iterator for Chunks<'a> {
    type Item = Result<Chunk<'a>, Error>;

    fn next(&mut self) -> Option<Self::Item> {
        if self.reader.is_empty() {
            return None;
        }
        let chunk = read_chunk(&mut self.reader);
        if chunk.is_err() {
            self.reader = Reader::new(&[]);
        }
        Some(chunk.map_err(Error::from))
    }
}

fn read_chunk<'a>(reader: &mut Reader<'a>) -> Result<Chunk<'a>, Truncated> {
    let id = Id(reader.array()?);
    let size = u32::from_be_bytes(reader.array()?);
    let data = reader.bytes(crate::bytes::to_usize(size))?;
    if !size.is_multiple_of(CHUNK_ALIGNMENT) && !reader.is_empty() {
        reader.u8()?;
    }
    Ok(Chunk { id, data })
}

/// A `FORM`: a type and the chunks after it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Form<'a> {
    kind: Id,
    body: &'a [u8],
}

impl<'a> Form<'a> {
    /// Reads `data` as one `FORM` of type `kind` and nothing else.
    ///
    /// # Errors
    ///
    /// [`Error::Truncated`], [`Error::NotAForm`], [`Error::FormType`] or [`Error::Trailing`].
    pub fn parse(data: &'a [u8], kind: Id) -> Result<Self, Error> {
        let mut reader = Reader::new(data);
        let chunk = read_chunk(&mut reader)?;
        if chunk.id != Id::FORM {
            return Err(Error::NotAForm(chunk.id));
        }
        if !reader.is_empty() {
            return Err(Error::Trailing(reader.remaining()));
        }
        let mut contents = Reader::new(chunk.data);
        let found = Id(contents.array()?);
        if found != kind {
            return Err(Error::FormType {
                expected: kind,
                found,
            });
        }
        Ok(Self {
            kind,
            body: contents.bytes(contents.remaining())?,
        })
    }

    /// The form's type.
    #[must_use]
    pub fn kind(&self) -> Id {
        self.kind
    }

    /// The form's chunks.
    #[must_use]
    pub fn chunks(&self) -> Chunks<'a> {
        chunks(self.body)
    }

    /// The form's first chunk called `id`.
    ///
    /// # Errors
    ///
    /// [`Error::Missing`] when there is none, and [`Error::Truncated`] when a chunk before it is
    /// cut short.
    pub fn chunk(&self, id: Id) -> Result<Chunk<'a>, Error> {
        find(self.chunks(), id)
    }

    /// The nested `FORM CDAT` of `era`, in a file that has one chunk per era
    /// ([`Era::chunk_id`]), each wrapping its era's form in a `BODY`.
    ///
    /// # Errors
    ///
    /// The errors of [`Form::chunk`], [`Chunk::child`] and [`Form::parse`].
    pub fn era(&self, era: Era) -> Result<Form<'a>, Error> {
        let body = self.chunk(era.chunk_id())?.child(Id::BODY)?;
        Form::parse(body.data, Id::CDAT)
    }
}

#[cfg(test)]
mod tests;
