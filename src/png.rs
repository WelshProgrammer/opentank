//! A writer for PNG files of palette indexes, which is all the game's pictures need.

use std::io::{self, Write as _};

use flate2::write::ZlibEncoder;
use flate2::{Compression, Crc};

/// The eight bytes every PNG file starts with.
const SIGNATURE: [u8; 8] = [137, b'P', b'N', b'G', 13, 10, 26, 10];

/// Bits in a pixel: one byte, an index into the palette.
const BIT_DEPTH: u8 = 8;

/// The PNG colour type of a picture whose pixels index a palette.
const INDEXED: u8 = 3;

/// The only compression method, filter method and interlace method this writer uses, which
/// are deflate, the standard filters and no interlacing.
const METHODS: [u8; 3] = [0, 0, 0];

/// The filter byte that starts a row whose bytes are stored as they are.
const NO_FILTER: u8 = 0;

/// Adds one chunk to `file`: its length, its type, its data and the CRC of the last two.
fn chunk(file: &mut Vec<u8>, kind: [u8; 4], data: &[u8]) -> io::Result<()> {
    let length = u32::try_from(data.len()).map_err(io::Error::other)?;
    let mut crc = Crc::new();
    crc.update(&kind);
    crc.update(data);
    file.extend(length.to_be_bytes());
    file.extend(kind);
    file.extend(data);
    file.extend(crc.sum().to_be_bytes());
    Ok(())
}

/// A PNG file of `pixels`, rows of `width` palette indexes from the top, shown in `palette`.
///
/// # Errors
///
/// When the picture is too large for a PNG file or the compressor fails.
pub fn indexed(width: u16, palette: &[[u8; 3]], pixels: &[u8]) -> io::Result<Vec<u8>> {
    let rows = pixels.chunks_exact(usize::from(width.max(1)));
    let height = u32::try_from(rows.len()).map_err(io::Error::other)?;
    let mut header = Vec::new();
    header.extend(u32::from(width).to_be_bytes());
    header.extend(height.to_be_bytes());
    header.extend([BIT_DEPTH, INDEXED]);
    header.extend(METHODS);
    let mut packed = ZlibEncoder::new(Vec::new(), Compression::default());
    for row in rows {
        packed.write_all(&[NO_FILTER])?;
        packed.write_all(row)?;
    }

    let mut file = SIGNATURE.to_vec();
    chunk(&mut file, *b"IHDR", &header)?;
    chunk(&mut file, *b"PLTE", palette.as_flattened())?;
    chunk(&mut file, *b"IDAT", &packed.finish()?)?;
    chunk(&mut file, *b"IEND", &[])?;
    Ok(file)
}

#[cfg(test)]
mod tests {
    use std::io::Read as _;

    use flate2::read::ZlibDecoder;

    use super::*;

    /// The chunks of a PNG file: each one's type and data.
    fn chunks(mut file: &[u8]) -> Vec<([u8; 4], Vec<u8>)> {
        let mut found = Vec::new();
        while let Some((length, rest)) = file.split_first_chunk::<4>() {
            let length = usize::try_from(u32::from_be_bytes(*length)).unwrap();
            let (kind, rest) = rest.split_first_chunk::<4>().unwrap();
            let (data, rest) = rest.split_at(length);
            let (crc, rest) = rest.split_first_chunk::<4>().unwrap();
            let mut expected = Crc::new();
            expected.update(kind);
            expected.update(data);
            assert_eq!(u32::from_be_bytes(*crc), expected.sum());
            found.push((*kind, data.to_vec()));
            file = rest;
        }
        found
    }

    #[test]
    fn a_picture_is_a_header_a_palette_and_its_rows_packed() {
        let palette = [[0, 0, 0], [252, 0, 0], [0, 252, 0]];
        let file = indexed(3, &palette, &[0, 1, 2, 2, 1, 0]).unwrap();
        let (signature, rest) = file.split_first_chunk::<8>().unwrap();
        assert_eq!(*signature, SIGNATURE);
        let chunks = chunks(rest);
        let kinds: Vec<&[u8; 4]> = chunks.iter().map(|(kind, _)| kind).collect();
        assert_eq!(kinds, [b"IHDR", b"PLTE", b"IDAT", b"IEND"]);
        assert_eq!(chunks[0].1, [0, 0, 0, 3, 0, 0, 0, 2, 8, 3, 0, 0, 0]);
        assert_eq!(chunks[1].1, [0, 0, 0, 252, 0, 0, 0, 252, 0]);
        let mut rows = Vec::new();
        ZlibDecoder::new(chunks[2].1.as_slice())
            .read_to_end(&mut rows)
            .unwrap();
        assert_eq!(rows, [0, 0, 1, 2, 0, 2, 1, 0]);
    }
}
