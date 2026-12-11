//! Bounds-checked little-endian reading over byte slices.

use crate::record::{self, Record, RecordBytes};

/// The input ended before a read could be satisfied.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("input truncated: needed {needed} bytes at offset {offset}")]
pub struct Truncated {
    /// Where the read started.
    pub offset: usize,
    /// How many bytes it wanted.
    pub needed: usize,
}

/// A cursor over a byte slice whose reads fail with [`Truncated`] and never panic.
#[derive(Debug, Clone)]
pub struct Reader<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> Reader<'a> {
    /// Starts reading at the beginning of `data`.
    #[must_use]
    pub fn new(data: &'a [u8]) -> Self {
        Self { data, pos: 0 }
    }

    /// Starts reading `data` at `offset`.
    ///
    /// # Errors
    ///
    /// [`Truncated`] when `offset` lies past the end.
    pub fn at(data: &'a [u8], offset: usize) -> Result<Self, Truncated> {
        if offset > data.len() {
            return Err(Truncated { offset, needed: 0 });
        }
        Ok(Self { data, pos: offset })
    }

    /// The current offset from the start of the slice.
    #[must_use]
    pub fn position(&self) -> usize {
        self.pos
    }

    /// Bytes left after the current position.
    #[must_use]
    pub fn remaining(&self) -> usize {
        self.data.len() - self.pos
    }

    /// Whether the cursor has reached the end.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.remaining() == 0
    }

    /// Skips `len` bytes.
    ///
    /// # Errors
    ///
    /// [`Truncated`] when fewer than `len` bytes remain.
    pub fn skip(&mut self, len: usize) -> Result<(), Truncated> {
        self.bytes(len).map(|_| ())
    }

    /// Returns the next `len` bytes and advances past them.
    ///
    /// # Errors
    ///
    /// [`Truncated`] when fewer than `len` bytes remain.
    pub fn bytes(&mut self, len: usize) -> Result<&'a [u8], Truncated> {
        let out = slice(self.data, self.pos, len)?;
        self.pos += len;
        Ok(out)
    }

    /// Returns the next `N` bytes as an array.
    ///
    /// # Errors
    ///
    /// [`Truncated`] when fewer than `N` bytes remain.
    pub fn array<const N: usize>(&mut self) -> Result<[u8; N], Truncated> {
        let mut out = [0; N];
        out.copy_from_slice(self.bytes(N)?);
        Ok(out)
    }

    /// Reads a byte.
    ///
    /// # Errors
    ///
    /// [`Truncated`] at the end of the input.
    pub fn u8(&mut self) -> Result<u8, Truncated> {
        self.array::<1>().map(|[b]| b)
    }

    /// Reads a little-endian `u16`.
    ///
    /// # Errors
    ///
    /// [`Truncated`] when fewer than 2 bytes remain.
    pub fn u16(&mut self) -> Result<u16, Truncated> {
        self.array().map(u16::from_le_bytes)
    }

    /// Reads a little-endian `i16`.
    ///
    /// # Errors
    ///
    /// [`Truncated`] when fewer than 2 bytes remain.
    pub fn i16(&mut self) -> Result<i16, Truncated> {
        self.array().map(i16::from_le_bytes)
    }

    /// Reads a little-endian `u32`.
    ///
    /// # Errors
    ///
    /// [`Truncated`] when fewer than 4 bytes remain.
    pub fn u32(&mut self) -> Result<u32, Truncated> {
        self.array().map(u32::from_le_bytes)
    }

    /// Reads a little-endian `i32`.
    ///
    /// # Errors
    ///
    /// [`Truncated`] when fewer than 4 bytes remain.
    pub fn i32(&mut self) -> Result<i32, Truncated> {
        self.array().map(i32::from_le_bytes)
    }

    /// Reads a little-endian `u64`.
    ///
    /// # Errors
    ///
    /// [`Truncated`] when fewer than 8 bytes remain.
    pub fn u64(&mut self) -> Result<u64, Truncated> {
        self.array().map(u64::from_le_bytes)
    }

    /// Returns the next `count` records of `R` as their bytes.
    ///
    /// # Errors
    ///
    /// [`Truncated`] when the records run past the end, including on overflow.
    pub fn records<R: Record>(&mut self, count: usize) -> Result<&'a [R::Bytes], Truncated> {
        let needed = count.checked_mul(record::size_of::<R>()).ok_or(Truncated {
            offset: self.pos,
            needed: usize::MAX,
        })?;
        let (records, _) = R::Bytes::split(self.bytes(needed)?);
        Ok(records)
    }

    /// Reads a little-endian `u32` holding a size, count or offset.
    ///
    /// # Errors
    ///
    /// [`Truncated`] when fewer than 4 bytes remain.
    pub fn size(&mut self) -> Result<usize, Truncated> {
        self.u32().map(to_usize)
    }
}

/// Returns `len` bytes of `data` starting at `offset`.
///
/// # Errors
///
/// [`Truncated`] when the range runs past the end, including on overflow.
pub fn slice(data: &[u8], offset: usize, len: usize) -> Result<&[u8], Truncated> {
    offset
        .checked_add(len)
        .and_then(|end| data.get(offset..end))
        .ok_or(Truncated { offset, needed: len })
}

/// The `N` bytes of `data` at `offset`.
fn array_at<const N: usize>(data: &[u8], offset: usize) -> Result<[u8; N], Truncated> {
    let mut out = [0; N];
    out.copy_from_slice(slice(data, offset, N)?);
    Ok(out)
}

/// The little-endian `u16` at `offset` of `data`.
///
/// # Errors
///
/// [`Truncated`] when the value runs past the end.
pub fn u16_at(data: &[u8], offset: usize) -> Result<u16, Truncated> {
    array_at(data, offset).map(u16::from_le_bytes)
}

/// The little-endian `u32` at `offset` of `data`.
///
/// # Errors
///
/// [`Truncated`] when the value runs past the end.
pub fn u32_at(data: &[u8], offset: usize) -> Result<u32, Truncated> {
    array_at(data, offset).map(u32::from_le_bytes)
}

/// The little-endian `i32` at `offset` of `data`.
///
/// # Errors
///
/// [`Truncated`] when the value runs past the end.
pub fn i32_at(data: &[u8], offset: usize) -> Result<i32, Truncated> {
    array_at(data, offset).map(i32::from_le_bytes)
}

/// A pack item of a fixed size has another size.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("the {what} is {actual} bytes long; it should be {expected}")]
pub struct WrongSize {
    /// What the item is.
    pub what: &'static str,
    /// The size it should have.
    pub expected: usize,
    /// The size it has.
    pub actual: usize,
}

/// `item` as rows of `N` bytes, `rows` of them.
pub(crate) fn rows<'a, const N: usize>(
    what: &'static str,
    item: &'a [u8],
    rows: usize,
) -> Result<&'a [[u8; N]], WrongSize> {
    let (whole, rest) = item.as_chunks::<N>();
    if whole.len() != rows || !rest.is_empty() {
        return Err(WrongSize {
            what,
            expected: rows * N,
            actual: item.len(),
        });
    }
    Ok(whole)
}

/// Widens a 32-bit file field to `usize`, saturating on 16-bit targets.
#[must_use]
pub fn to_usize(value: u32) -> usize {
    usize::try_from(value).unwrap_or(usize::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_little_endian_values_in_order() {
        let mut r = Reader::new(&[1, 2, 3, 4, 5, 6, 255, 255]);
        assert_eq!(r.u8(), Ok(1));
        assert_eq!(r.u16(), Ok(u16::from_le_bytes([2, 3])));
        assert_eq!(r.bytes(3), Ok(&[4, 5, 6][..]));
        assert_eq!(r.i16(), Ok(-1));
        assert!(r.is_empty());
    }

    #[test]
    fn a_short_read_fails_and_leaves_the_cursor_alone() {
        let mut r = Reader::new(&[1, 2, 3]);
        assert_eq!(r.u32(), Err(Truncated { offset: 0, needed: 4 }));
        assert_eq!(r.position(), 0);
        assert!(slice(&[0; 4], usize::MAX, 2).is_err());
        assert!(Reader::at(&[0; 4], 5).is_err());
        assert_eq!(Reader::at(&[0; 4], 4).map(|r| r.remaining()), Ok(0));
    }

    #[test]
    fn values_at_an_offset_read_little_endian_or_fail_past_the_end() {
        let data = [9, 1, 2, 3, 4, 255, 255, 255, 255];
        assert_eq!(u16_at(&data, 1), Ok(513));
        assert_eq!(u32_at(&data, 1), Ok(67_305_985));
        assert_eq!(i32_at(&data, 5), Ok(-1));
        assert_eq!(u16_at(&data, 8), Err(Truncated { offset: 8, needed: 2 }));
        assert_eq!(
            u32_at(&data, usize::MAX),
            Err(Truncated {
                offset: usize::MAX,
                needed: 4
            })
        );
    }
}
