//! Windows bitmap files, as Microsoft documents `BITMAPFILEHEADER` and `BITMAPINFOHEADER`.
//!
//! A file is a 14-byte header holding `BM`, the file's size and the offset of the pixels. The
//! device-independent bitmap follows: an information header that starts with its own size, the
//! colour table and the pixels. A positive height stores the rows from the bottom up and a
//! negative one from the top down. A colour is 4 bytes, blue, green, red
//! and one unused, and each row of pixels is padded to a multiple of 4 bytes.

use tt_formats::bytes::{Truncated, i32_at, slice, u16_at, u32_at};

/// The file header's size and the information header's least size.
const FILE_HEADER: usize = 14;
const INFO_HEADER: usize = 40;

/// The information header's fields.
const WIDTH_AT: usize = 4;
const HEIGHT_AT: usize = 8;
const BITS_AT: usize = 14;
const COMPRESSION_AT: usize = 16;
const COLOURS_AT: usize = 32;

/// Uncompressed pixels, `BI_RGB`.
const UNCOMPRESSED: u32 = 0;

/// The bits of a pixel this reader draws, and the colours such a bitmap may have.
const INDEXED_BITS: u16 = 8;
const MOST_COLOURS: usize = 256;

/// A colour's bytes in the table.
const COLOUR_BYTES: usize = 4;

/// Why a bitmap could not be read.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Error {
    /// The bytes end before the headers, the colours or the pixels do.
    #[error(transparent)]
    Truncated(#[from] Truncated),
    /// The file does not start with `BM`.
    #[error("not a bitmap file")]
    NotBitmap,
    /// The information header is shorter than `BITMAPINFOHEADER`.
    #[error("an information header of {0} bytes")]
    Header(u32),
    /// The bitmap is not one this reader draws: 8 bits a pixel, uncompressed, with at most
    /// 256 colours.
    #[error("a bitmap of {bits} bits a pixel, compression {compression} and {colours} colours")]
    Unsupported {
        /// The bits of a pixel.
        bits: u16,
        /// The compression.
        compression: u32,
        /// The colours of the table.
        colours: u32,
    },
    /// The width or the height is 0, or too large to hold.
    #[error("a bitmap of {width} by {height}")]
    Size {
        /// The width.
        width: i32,
        /// The height.
        height: i32,
    },
}

/// An 8-bit bitmap: its colours and its pixels.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bitmap {
    /// Pixels in a row.
    pub width: usize,
    /// Rows.
    pub height: usize,
    /// The colours, red, green and blue, that the pixels index.
    pub colours: Vec<[u8; 3]>,
    /// One index a pixel, in rows from the top.
    pub pixels: Vec<u8>,
}

/// The bitmap file of the device-independent bitmap `dib`: the 14-byte file header, with the
/// pixels after the information header and the colour table, then `dib` as it is.
///
/// # Errors
///
/// [`Error::Truncated`] or [`Error::Header`] when `dib` does not start with an information
/// header, and [`Error::Size`] when the file would be larger than its header can count.
pub fn file_of_dib(dib: &[u8]) -> Result<Vec<u8>, Error> {
    let header = u32_at(dib, 0)?;
    if usize::try_from(header).map_or(true, |size| size < INFO_HEADER) {
        return Err(Error::Header(header));
    }
    let bits = u16_at(dib, BITS_AT)?;
    let colours = match u32_at(dib, COLOURS_AT)? {
        0 if bits <= INDEXED_BITS => 1 << bits,
        used => used,
    };
    let too_large = || Error::Size {
        width: i32_at(dib, WIDTH_AT).unwrap_or(0),
        height: i32_at(dib, HEIGHT_AT).unwrap_or(0),
    };
    let to_u32 = |value: usize| u32::try_from(value).map_err(|_| too_large());
    let pixels = u32::try_from(FILE_HEADER)
        .ok()
        .and_then(|header_bytes| header_bytes.checked_add(header))
        .and_then(|before| before.checked_add(colours.checked_mul(4)?))
        .ok_or_else(too_large)?;
    let size = to_u32(dib.len())?
        .checked_add(to_u32(FILE_HEADER)?)
        .ok_or_else(too_large)?;
    let mut file = Vec::with_capacity(dib.len() + FILE_HEADER);
    file.extend(b"BM");
    file.extend(size.to_le_bytes());
    file.extend([0; 4]);
    file.extend(pixels.to_le_bytes());
    file.extend(dib);
    Ok(file)
}

impl Bitmap {
    /// Reads the bitmap file `bytes`, which must be 8 bits a pixel and uncompressed.
    ///
    /// # Errors
    ///
    /// [`Error`] when the file is not a bitmap, is of another kind, or ends early.
    pub fn parse(bytes: &[u8]) -> Result<Self, Error> {
        if bytes.get(..2) != Some(b"BM") {
            return Err(Error::NotBitmap);
        }
        let start = usize::try_from(u32_at(bytes, 10)?).unwrap_or(usize::MAX);
        let dib = bytes.get(FILE_HEADER..).ok_or(Truncated {
            offset: 0,
            needed: FILE_HEADER,
        })?;
        let header = u32_at(dib, 0)?;
        let header_bytes = usize::try_from(header).unwrap_or(usize::MAX);
        if header_bytes < INFO_HEADER {
            return Err(Error::Header(header));
        }
        let (bits, compression) = (u16_at(dib, BITS_AT)?, u32_at(dib, COMPRESSION_AT)?);
        let used = u32_at(dib, COLOURS_AT)?;
        let count = if used == 0 {
            MOST_COLOURS
        } else {
            usize::try_from(used).unwrap_or(usize::MAX)
        };
        if bits != INDEXED_BITS || compression != UNCOMPRESSED || count > MOST_COLOURS {
            return Err(Error::Unsupported {
                bits,
                compression,
                colours: used,
            });
        }
        let (width, height) = (i32_at(dib, WIDTH_AT)?, i32_at(dib, HEIGHT_AT)?);
        let size = Error::Size { width, height };
        let columns = usize::try_from(width)
            .ok()
            .filter(|columns| *columns > 0)
            .ok_or(size.clone())?;
        let rows = usize::try_from(height.unsigned_abs())
            .ok()
            .filter(|rows| *rows > 0)
            .ok_or(size.clone())?;
        let table = slice(dib, header_bytes, count * COLOUR_BYTES)?;
        let colours = table
            .as_chunks::<COLOUR_BYTES>()
            .0
            .iter()
            .map(|[blue, green, red, _]| [*red, *green, *blue])
            .collect();
        let stride = columns.checked_add(3).ok_or(size.clone())? & !3;
        let stored = slice(bytes, start, stride.checked_mul(rows).ok_or(size)?)?;
        let mut pixels = Vec::with_capacity(columns * rows);
        for row in 0..rows {
            let source = if height > 0 { rows - 1 - row } else { row };
            pixels.extend_from_slice(&stored[source * stride..source * stride + columns]);
        }
        Ok(Self {
            width: columns,
            height: rows,
            colours,
            pixels,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A DIB of `width` by `height`, rows from the bottom up when `height` is positive, with
    /// three colours and pixel (x, y) of the picture holding x + 10 × y.
    fn dib(width: i32, height: i32) -> Vec<u8> {
        let mut bytes = Vec::new();
        bytes.extend(40_u32.to_le_bytes());
        bytes.extend(width.to_le_bytes());
        bytes.extend(height.to_le_bytes());
        bytes.extend(1_u16.to_le_bytes());
        bytes.extend(8_u16.to_le_bytes());
        bytes.extend([0; 16]);
        bytes.extend(3_u32.to_le_bytes());
        bytes.extend([0; 4]);
        bytes.extend([1, 2, 3, 0, 4, 5, 6, 0, 7, 8, 9, 0]);
        let rows = height.unsigned_abs();
        let stride = (width.unsigned_abs() + 3) & !3;
        for stored in 0..rows {
            let y = if height > 0 { rows - 1 - stored } else { stored };
            for x in 0..stride {
                bytes.push(if x < width.unsigned_abs() {
                    u8::try_from(x + 10 * y).unwrap()
                } else {
                    99
                });
            }
        }
        bytes
    }

    #[test]
    fn a_dib_becomes_a_file_whose_pixels_follow_its_colours() {
        let dib = dib(5, 3);
        let file = file_of_dib(&dib).unwrap();
        assert_eq!(&file[..2], b"BM");
        assert_eq!(u32_at(&file, 2), Ok(u32::try_from(dib.len() + 14).unwrap()));
        assert_eq!(u32_at(&file, 10), Ok(14 + 40 + 12));
        assert_eq!(&file[14..], &dib[..]);
        assert_eq!(file_of_dib(&[12, 0, 0, 0]), Err(Error::Header(12)));
    }

    #[test]
    fn a_bitmap_reads_top_down_whichever_way_it_is_stored() {
        for height in [3, -3] {
            let bitmap = Bitmap::parse(&file_of_dib(&dib(5, height)).unwrap()).unwrap();
            assert_eq!((bitmap.width, bitmap.height), (5, 3));
            assert_eq!(bitmap.colours, [[3, 2, 1], [6, 5, 4], [9, 8, 7]]);
            assert_eq!(&bitmap.pixels[..5], [0, 1, 2, 3, 4], "height {height}");
            assert_eq!(&bitmap.pixels[10..], [20, 21, 22, 23, 24]);
        }
    }

    #[test]
    fn other_bitmaps_and_short_files_are_errors() {
        let file = file_of_dib(&dib(5, 3)).unwrap();
        assert_eq!(Bitmap::parse(b"XX"), Err(Error::NotBitmap));
        assert!(matches!(
            Bitmap::parse(&file[..file.len() - 1]),
            Err(Error::Truncated(_))
        ));
        let mut deep = file.clone();
        deep[14 + BITS_AT] = 24;
        assert!(matches!(
            Bitmap::parse(&deep),
            Err(Error::Unsupported { bits: 24, .. })
        ));
        let mut empty = file;
        empty[14 + WIDTH_AT] = 0;
        assert!(matches!(Bitmap::parse(&empty), Err(Error::Size { width: 0, .. })));
    }
}
