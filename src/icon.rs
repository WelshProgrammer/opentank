//! The program's icon, built in as a PNG file and given to its windows at run time.

#[cfg(test)]
mod tests;

use std::io::Read as _;

use flate2::Crc;
use flate2::read::ZlibDecoder;
use tt_platform::Window;

/// The icon, 256 pixels square.
const ICON: &[u8] = include_bytes!("../res/icons/OTNK-256x256.png");

/// The eight bytes every PNG file starts with.
const SIGNATURE: [u8; 8] = [137, b'P', b'N', b'G', 13, 10, 26, 10];

/// The bytes of a chunk's length, of its type and of its CRC.
const LENGTH_BYTES: usize = 4;
const TYPE_BYTES: usize = 4;
const CRC_BYTES: usize = 4;

/// The bytes of the header chunk's data, and of the width and the height it starts with.
const HEADER_BYTES: usize = 13;
const SIDE_BYTES: usize = 4;

/// The only form of picture this reader takes: 8 bits a sample, colour with opacity, the
/// one compression and filter method, and no interlacing.
const BIT_DEPTH: u8 = 8;
const COLOUR_WITH_ALPHA: u8 = 6;
const METHODS: [u8; 3] = [0, 0, 0];

/// Bytes a pixel takes: red, green, blue and opacity.
const PIXEL_BYTES: usize = 4;

/// The filters a row may be stored with.
const NONE: u8 = 0;
const SUB: u8 = 1;
const UP: u8 = 2;
const AVERAGE: u8 = 3;
const PAETH: u8 = 4;

/// A picture of four bytes a pixel, red, green, blue and opacity, in rows from the top.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rgba {
    /// Pixels in a row.
    pub width: u32,
    /// Rows.
    pub height: u32,
    /// The pixels.
    pub pixels: Vec<u8>,
}

/// Gives `window` the program's icon. A desktop that takes no icon from a program is said
/// in the log at debug, since it is no fault.
pub fn set_on(window: &mut Window) {
    let set = decode(ICON).and_then(|icon| {
        window
            .set_icon(icon.width, icon.height, &icon.pixels)
            .map_err(|error| error.to_string())
    });
    if let Err(error) = set {
        tracing::debug!("the window has no icon: {error}");
    }
}

/// Reads a PNG file of 8-bit colour with opacity and no interlacing, the form of the
/// program's icons.
///
/// # Errors
///
/// What is wrong with the file, or the form it has that this reader does not take.
pub fn decode(file: &[u8]) -> Result<Rgba, String> {
    let mut rest = file
        .strip_prefix(&SIGNATURE)
        .ok_or("the file is not a PNG file")?;
    let mut header = None;
    let mut compressed = Vec::new();
    loop {
        let (chunk, after) = Chunk::first(rest)?;
        rest = after;
        match &chunk.kind {
            b"IHDR" => header = Some(read_header(chunk.data)?),
            b"IDAT" => compressed.extend_from_slice(chunk.data),
            b"IEND" => break,
            _ => {}
        }
    }
    let (width, height) = header.ok_or("the file has no header")?;
    let row_bytes = usize::try_from(width)
        .ok()
        .and_then(|width| width.checked_mul(PIXEL_BYTES))
        .ok_or("the picture is too wide")?;
    let rows = usize::try_from(height).map_err(|_| "the picture is too tall")?;
    let mut filtered = Vec::new();
    ZlibDecoder::new(compressed.as_slice())
        .read_to_end(&mut filtered)
        .map_err(|error| format!("the picture does not inflate: {error}"))?;
    if filtered.len() != (row_bytes + 1) * rows {
        return Err(format!(
            "{} bytes of rows for a picture of {width} by {height}",
            filtered.len()
        ));
    }
    let mut pixels = vec![0; row_bytes * rows];
    for (row, stored) in filtered.chunks_exact(row_bytes + 1).enumerate() {
        let (done, here) = pixels.split_at_mut(row * row_bytes);
        let above = (row > 0).then(|| &done[done.len() - row_bytes..]);
        unfilter(stored[0], &stored[1..], above, &mut here[..row_bytes])?;
    }
    Ok(Rgba {
        width,
        height,
        pixels,
    })
}

/// A chunk of a PNG file.
struct Chunk<'a> {
    kind: [u8; TYPE_BYTES],
    data: &'a [u8],
}

impl<'a> Chunk<'a> {
    /// The first chunk of `file` and what follows it, once its CRC is checked.
    fn first(file: &'a [u8]) -> Result<(Self, &'a [u8]), String> {
        let (length, rest) = file
            .split_first_chunk::<LENGTH_BYTES>()
            .ok_or("the file ends inside a chunk")?;
        let length = usize::try_from(u32::from_be_bytes(*length)).map_err(|_| "a chunk is too long")?;
        let (kind, rest) = rest
            .split_first_chunk::<TYPE_BYTES>()
            .ok_or("the file ends inside a chunk")?;
        let (data, rest) = rest
            .split_at_checked(length)
            .ok_or("the file ends inside a chunk")?;
        let (crc, rest) = rest
            .split_first_chunk::<CRC_BYTES>()
            .ok_or("the file ends inside a chunk")?;
        let mut sum = Crc::new();
        sum.update(kind);
        sum.update(data);
        if sum.sum() != u32::from_be_bytes(*crc) {
            return Err(format!(
                "the {} chunk's CRC does not match",
                String::from_utf8_lossy(kind)
            ));
        }
        Ok((Self { kind: *kind, data }, rest))
    }
}

/// The width and height the header chunk gives, once its form is one this reader takes.
fn read_header(data: &[u8]) -> Result<(u32, u32), String> {
    let data: &[u8; HEADER_BYTES] = data.try_into().map_err(|_| "the header is the wrong size")?;
    let (width, rest) = data.split_first_chunk::<SIDE_BYTES>().ok_or("no width")?;
    let (height, form) = rest.split_first_chunk::<SIDE_BYTES>().ok_or("no height")?;
    let (width, height) = (u32::from_be_bytes(*width), u32::from_be_bytes(*height));
    if form != [BIT_DEPTH, COLOUR_WITH_ALPHA, METHODS[0], METHODS[1], METHODS[2]] {
        return Err(format!(
            "a picture of bit depth {}, colour type {} and interlacing {}, where only 8-bit colour \
             with opacity and no interlacing is read",
            form[0], form[1], form[4]
        ));
    }
    if width == 0 || height == 0 {
        return Err("a picture with no pixels".to_owned());
    }
    Ok((width, height))
}

/// Writes the row `stored`, filtered by `filter`, to `row`, given the row `above` it.
fn unfilter(filter: u8, stored: &[u8], above: Option<&[u8]>, row: &mut [u8]) -> Result<(), String> {
    let up = |at: usize| above.map_or(0, |above| above[at]);
    for at in 0..stored.len() {
        let left = if at >= PIXEL_BYTES {
            row[at - PIXEL_BYTES]
        } else {
            0
        };
        let up_left = if at >= PIXEL_BYTES {
            up(at - PIXEL_BYTES)
        } else {
            0
        };
        let predicted = match filter {
            NONE => 0,
            SUB => left,
            UP => up(at),
            AVERAGE => u8::midpoint(left, up(at)),
            PAETH => paeth(left, up(at), up_left),
            other => return Err(format!("a row with filter {other}")),
        };
        row[at] = stored[at].wrapping_add(predicted);
    }
    Ok(())
}

/// Whichever of the byte to the `left`, the one `up` and the one up and left is nearest
/// their sum less the last, ties going in that order.
fn paeth(left: u8, up: u8, up_left: u8) -> u8 {
    let estimate = i16::from(left) + i16::from(up) - i16::from(up_left);
    let from_left = (estimate - i16::from(left)).abs();
    let from_up = (estimate - i16::from(up)).abs();
    let from_up_left = (estimate - i16::from(up_left)).abs();
    if from_left <= from_up && from_left <= from_up_left {
        left
    } else if from_up <= from_up_left {
        up
    } else {
        up_left
    }
}
