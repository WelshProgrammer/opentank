//! AVI movies: the main header, the streams and the chunks of the `movi` list.
//!
//! A movie is a `RIFF` file of form `AVI `. Its first list, `hdrl`, opens with the `avih`
//! main header: frame length, frame count and size. A `strl` list for each stream follows,
//! holding the stream's header `strh`, which says `vids` or `auds`, and its format `strf`: a
//! `BITMAPINFOHEADER` for video and a `WAVEFORMATEX` for sound.
//!
//! The `movi` list holds the data, possibly inside `rec ` lists. A chunk's name is its stream's
//! number in two decimal digits, then `dc` or `db` for a frame or `wb` for sound. Every chunk
//! is padded to an even length.

use tt_formats::bytes::{Truncated, slice, u16_at, u32_at};

/// Where the main header's values lie within it, and how long it is at least.
const MICROSECONDS_AT: usize = 0;
const FRAMES_AT: usize = 16;
const WIDTH_AT: usize = 32;
const HEIGHT_AT: usize = 36;
const MAIN_HEADER: usize = 40;

/// A chunk's header: its name and its length.
const CHUNK_HEADER: usize = 8;

/// Where a bitmap header keeps its compression, and how long a sound format is at least.
const COMPRESSION_AT: usize = 16;
const SOUND_FORMAT: usize = 16;

/// Why a movie could not be read.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Error {
    /// The file ends inside a chunk or a header.
    #[error(transparent)]
    Truncated(#[from] Truncated),
    /// The file is not a `RIFF` file of form `AVI `.
    #[error("not an AVI file")]
    NotAvi,
    /// The file has no `hdrl` list opening with a main header, or no `movi` list.
    #[error("no {0} in the file")]
    Missing(&'static str),
}

/// How a movie's sound is stored, from its stream's `WAVEFORMATEX`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SoundFormat {
    /// The format tag: 1 for PCM.
    pub tag: u16,
    /// The channels.
    pub channels: u16,
    /// The samples a second of each channel.
    pub rate: u32,
    /// The bits of a sample.
    pub bits: u16,
}

impl SoundFormat {
    /// The format tag of PCM.
    pub const PCM: u16 = 1;
}

/// A movie's headers and the chunks of its first video and first sound stream.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Movie<'a> {
    /// The microseconds a frame lasts.
    pub frame_microseconds: u32,
    /// The frame count the main header gives.
    pub frame_count: u32,
    /// The width of a frame.
    pub width: u32,
    /// The height of a frame.
    pub height: u32,
    /// The video's compression, from its format, such as `MJPG`.
    pub compression: Option<[u8; 4]>,
    /// The video's chunks in order, one a frame. An empty chunk repeats the frame before.
    pub frames: Vec<&'a [u8]>,
    /// The sound's format, when the movie has sound.
    pub sound: Option<SoundFormat>,
    /// The sound's chunks in order.
    pub sound_chunks: Vec<&'a [u8]>,
}

impl<'a> Movie<'a> {
    /// Reads the movie `bytes`.
    ///
    /// # Errors
    ///
    /// [`Error`] when the file is not an AVI, lacks its main header or its `movi` list, or
    /// ends inside a chunk.
    pub fn parse(bytes: &'a [u8]) -> Result<Self, Error> {
        if bytes.get(..4) != Some(b"RIFF") || bytes.get(8..12) != Some(b"AVI ") {
            return Err(Error::NotAvi);
        }
        let body = &bytes[12..riff_end(bytes)];
        let mut movie = Self {
            frame_microseconds: 0,
            frame_count: 0,
            width: 0,
            height: 0,
            compression: None,
            frames: Vec::new(),
            sound: None,
            sound_chunks: Vec::new(),
        };
        let (mut header, mut data) = (false, false);
        let mut streams = Streams::default();
        for chunk in chunks(body) {
            let (name, content) = chunk?;
            match list_of(*name, content) {
                Some((b"hdrl", inner)) => {
                    movie.read_header(inner, &mut streams)?;
                    header = true;
                }
                Some((b"movi", inner)) => {
                    movie.read_data(inner, &streams)?;
                    data = true;
                }
                _ => {}
            }
        }
        if !header {
            return Err(Error::Missing("main header"));
        }
        if !data {
            return Err(Error::Missing("movi list"));
        }
        Ok(movie)
    }

    fn read_header(&mut self, list: &[u8], streams: &mut Streams) -> Result<(), Error> {
        let mut main = false;
        let mut number = 0;
        for chunk in chunks(list) {
            let (name, content) = chunk?;
            if name == b"avih" {
                if content.len() < MAIN_HEADER {
                    return Err(Error::Missing("main header"));
                }
                self.frame_microseconds = u32_at(content, MICROSECONDS_AT)?;
                self.frame_count = u32_at(content, FRAMES_AT)?;
                self.width = u32_at(content, WIDTH_AT)?;
                self.height = u32_at(content, HEIGHT_AT)?;
                main = true;
            } else if let Some((b"strl", inner)) = list_of(*name, content) {
                self.read_stream(inner, number, streams)?;
                number += 1;
            }
        }
        if main {
            Ok(())
        } else {
            Err(Error::Missing("main header"))
        }
    }

    fn read_stream(&mut self, list: &[u8], number: u8, streams: &mut Streams) -> Result<(), Error> {
        let mut kind = None;
        for chunk in chunks(list) {
            let (name, content) = chunk?;
            match name {
                b"strh" => kind = content.get(..4).map(|kind| [kind[0], kind[1], kind[2], kind[3]]),
                b"strf" => match &kind {
                    Some(kind) if kind == b"vids" && streams.video.is_none() => {
                        let compression = slice(content, COMPRESSION_AT, 4)?;
                        self.compression =
                            Some([compression[0], compression[1], compression[2], compression[3]]);
                        streams.video = Some(number);
                    }
                    Some(kind) if kind == b"auds" && streams.sound.is_none() => {
                        slice(content, 0, SOUND_FORMAT)?;
                        self.sound = Some(SoundFormat {
                            tag: u16_at(content, 0)?,
                            channels: u16_at(content, 2)?,
                            rate: u32_at(content, 4)?,
                            bits: u16_at(content, 14)?,
                        });
                        streams.sound = Some(number);
                    }
                    _ => {}
                },
                _ => {}
            }
        }
        Ok(())
    }

    fn read_data(&mut self, list: &'a [u8], streams: &Streams) -> Result<(), Error> {
        for chunk in chunks(list) {
            let (name, content) = chunk?;
            if let Some((b"rec ", inner)) = list_of(*name, content) {
                self.read_data(inner, streams)?;
                continue;
            }
            let stream = stream_number(*name);
            if stream.is_some() && stream == streams.video && matches!(&name[2..], b"dc" | b"db") {
                self.frames.push(content);
            } else if stream.is_some() && stream == streams.sound && &name[2..] == b"wb" {
                self.sound_chunks.push(content);
            }
        }
        Ok(())
    }
}

/// The streams' numbers, in the order of their `strl` lists.
#[derive(Default)]
struct Streams {
    video: Option<u8>,
    sound: Option<u8>,
}

/// Where the `RIFF` chunk's content ends: its stated length, or the file's end when that is
/// sooner.
fn riff_end(bytes: &[u8]) -> usize {
    u32_at(bytes, 4)
        .ok()
        .and_then(|length| usize::try_from(length).ok())
        .and_then(|length| length.checked_add(CHUNK_HEADER))
        .map_or(bytes.len(), |end| end.min(bytes.len()))
}

/// The chunks of `bytes`, each its name and its content. A chunk that runs past the end is
/// an error, and so ends the run.
fn chunks(bytes: &[u8]) -> impl Iterator<Item = Result<(&[u8; 4], &[u8]), Truncated>> {
    let mut at = 0;
    let mut failed = false;
    std::iter::from_fn(move || {
        if failed || at + CHUNK_HEADER > bytes.len() {
            return None;
        }
        let name: &[u8; 4] = bytes[at..at + 4].try_into().ok()?;
        let found = u32_at(bytes, at + 4).and_then(|length| {
            let length = usize::try_from(length).unwrap_or(usize::MAX);
            slice(bytes, at + CHUNK_HEADER, length).map(|content| (name, content))
        });
        match &found {
            Ok((_, content)) => at += CHUNK_HEADER + content.len() + content.len() % 2,
            Err(_) => failed = true,
        }
        Some(found)
    })
}

/// The form and content of a `LIST` chunk, or `None` for any other chunk.
fn list_of(name: [u8; 4], content: &[u8]) -> Option<(&[u8; 4], &[u8])> {
    if &name != b"LIST" {
        return None;
    }
    let form = content.get(..4)?.try_into().ok()?;
    Some((form, &content[4..]))
}

/// The stream number of a data chunk's name: its first two characters as decimal digits.
fn stream_number(name: [u8; 4]) -> Option<u8> {
    let digit = |byte: u8| byte.is_ascii_digit().then(|| byte - b'0');
    Some(digit(name[0])? * 10 + digit(name[1])?)
}

#[cfg(any(test, feature = "test-support"))]
pub mod build;
#[cfg(test)]
mod tests;
