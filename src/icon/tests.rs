use std::fmt::Write as _;
use std::io::Write as _;

use flate2::write::ZlibEncoder;
use flate2::{Compression, Crc};
use sha2::{Digest as _, Sha256};

use super::{AVERAGE, ICON, NONE, PAETH, Rgba, SIGNATURE, SUB, UP, decode, paeth};

/// The SHA-256 of the built-in icon's pixels as ffmpeg decodes it to RGBA.
const ICON_PIXELS_SHA256: &str = "4b54838b09c4f5c0bf5c7eb2243e20b6f917e86c0aed4da946128d1ea20010c5";

/// A row stored with `filter`, given the row above it.
fn filter_row(filter: u8, row: &[u8], above: Option<&[u8]>) -> Vec<u8> {
    let up = |at: usize| above.map_or(0, |above| above[at]);
    let mut stored = vec![filter];
    for at in 0..row.len() {
        let left = if at >= 4 { row[at - 4] } else { 0 };
        let up_left = if at >= 4 { up(at - 4) } else { 0 };
        let predicted = match filter {
            NONE => 0,
            SUB => left,
            UP => up(at),
            AVERAGE => u8::midpoint(left, up(at)),
            PAETH => paeth(left, up(at), up_left),
            _ => unreachable!(),
        };
        stored.push(row[at].wrapping_sub(predicted));
    }
    stored
}

fn chunk(file: &mut Vec<u8>, kind: [u8; 4], data: &[u8]) {
    let mut crc = Crc::new();
    crc.update(&kind);
    crc.update(data);
    file.extend(u32::try_from(data.len()).unwrap().to_be_bytes());
    file.extend(kind);
    file.extend(data);
    file.extend(crc.sum().to_be_bytes());
}

/// A PNG file of `picture` with each row stored with the filter `filters` gives it in turn,
/// its rows split over two data chunks.
fn png(picture: &Rgba, filters: &[u8], form: [u8; 5]) -> Vec<u8> {
    let row_bytes = usize::try_from(picture.width).unwrap() * 4;
    let rows: Vec<&[u8]> = picture.pixels.chunks(row_bytes).collect();
    let mut stored = Vec::new();
    for (index, row) in rows.iter().enumerate() {
        let above = index.checked_sub(1).map(|above| rows[above]);
        stored.extend(filter_row(filters[index % filters.len()], row, above));
    }
    let mut encoder = ZlibEncoder::new(Vec::new(), Compression::default());
    encoder.write_all(&stored).unwrap();
    let compressed = encoder.finish().unwrap();
    let mut header = Vec::new();
    header.extend(picture.width.to_be_bytes());
    header.extend(picture.height.to_be_bytes());
    header.extend(form);
    let (first, second) = compressed.split_at(compressed.len() / 2);
    let mut file = SIGNATURE.to_vec();
    chunk(&mut file, *b"IHDR", &header);
    chunk(&mut file, *b"tEXt", b"Comment\0made up");
    chunk(&mut file, *b"IDAT", first);
    chunk(&mut file, *b"IDAT", second);
    chunk(&mut file, *b"IEND", &[]);
    file
}

const RGBA_FORM: [u8; 5] = [8, 6, 0, 0, 0];

/// A picture of 5 by 6 pixels whose bytes rise and fall so every filter predicts some
/// wrongly.
fn picture() -> Rgba {
    let pixels = (0..5 * 6 * 4)
        .map(|at: u32| u8::try_from((at * 37 + at * at * 11) % 256).unwrap())
        .collect();
    Rgba {
        width: 5,
        height: 6,
        pixels,
    }
}

#[test]
fn rows_of_every_filter_decode_to_the_picture() {
    let picture = picture();
    for filters in [
        &[NONE][..],
        &[SUB],
        &[UP],
        &[AVERAGE],
        &[PAETH],
        &[PAETH, AVERAGE, UP, SUB, NONE],
    ] {
        assert_eq!(
            decode(&png(&picture, filters, RGBA_FORM)),
            Ok(picture.clone()),
            "{filters:?}"
        );
    }
}

#[test]
fn the_built_in_icon_decodes_as_ffmpeg_decodes_it() {
    let icon = decode(ICON).unwrap();
    assert_eq!((icon.width, icon.height), (256, 256));
    let digest = Sha256::digest(&icon.pixels)
        .iter()
        .fold(String::new(), |mut hex, byte| {
            let _ = write!(hex, "{byte:02x}");
            hex
        });
    assert_eq!(digest, ICON_PIXELS_SHA256);
}

#[test]
fn a_file_that_is_not_the_form_read_is_refused() {
    let picture = picture();
    let good = png(&picture, &[SUB], RGBA_FORM);
    assert!(decode(&good[1..]).is_err());
    assert!(decode(&good[..good.len() - 1]).is_err());
    let mut damaged = good.clone();
    let last_data = damaged.len() - 20;
    damaged[last_data] ^= 1;
    assert!(decode(&damaged).unwrap_err().contains("CRC"));
    for form in [[8, 2, 0, 0, 0], [16, 6, 0, 0, 0], [8, 6, 0, 0, 1]] {
        assert!(decode(&png(&picture, &[NONE], form)).is_err(), "{form:?}");
    }
    let mut bad_filter = SIGNATURE.to_vec();
    let mut header = Vec::new();
    header.extend(1_u32.to_be_bytes());
    header.extend(1_u32.to_be_bytes());
    header.extend(RGBA_FORM);
    chunk(&mut bad_filter, *b"IHDR", &header);
    let mut encoder = ZlibEncoder::new(Vec::new(), Compression::default());
    encoder.write_all(&[9, 1, 2, 3, 4]).unwrap();
    chunk(&mut bad_filter, *b"IDAT", &encoder.finish().unwrap());
    chunk(&mut bad_filter, *b"IEND", &[]);
    assert_eq!(decode(&bad_filter), Err("a row with filter 9".to_owned()));
}
