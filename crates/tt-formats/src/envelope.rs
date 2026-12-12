//! The envelope of opentank's own save files, the campaign saves, the high scores and the
//! quicksave: a header in the clear and a scrambled payload, which keeps the content from being
//! read or changed with a hex editor or by diff'ing two files side by side.
//!
//! | Bytes | What they hold |
//! |---|---|
//! | 0 to 3 | the kind's magic |
//! | 4 and 5 | the format's version, 16 bits with the low byte first |
//! | 6 on | the kind's own header, of a length fixed by the kind |
//! | then 1 | the length of the engine's version |
//! | then | the engine's version, in UTF-8 |
//! | then | the payload, scrambled |
//! | last 4 | the CRC-32 of the header and the unscrambled payload, low byte first |
//!
//! The payload is the value in postcard, compressed as a zlib stream for a kind that asks for
//! it. It is scrambled by an exclusive or with the bytes of a splitmix64 generator seeded with
//! the checksum, so two saves that differ in one value differ all through.
//!
//! A [`Kind`] names a file's magic and formats and does the sealing and opening. A value kept
//! in a save implements [`Save`], which names its kind and turns a save of an older format
//! into the value.

#[cfg(test)]
mod tests;

use std::io::{self, Read as _, Write as _};

use flate2::Compression;
use flate2::Crc;
use flate2::read::ZlibDecoder;
use flate2::write::ZlibEncoder;
use serde::Serialize;
use serde::de::DeserializeOwned;

/// The program's version, written into each save and printed by `opentank --version`. A build
/// given `OPENTANK_VERSION` at compile time takes that, as a release takes its tag without the
/// `v` (`0.1.0-rc3`); any other build takes the workspace's version from `Cargo.toml`.
pub const ENGINE: &str = match option_env!("OPENTANK_VERSION") {
    Some(version) => version,
    None => env!("CARGO_PKG_VERSION"),
};

/// The length of [`ENGINE`], as its header byte holds it.
#[allow(
    clippy::cast_possible_truncation,
    reason = "the assertion keeps the length within a byte"
)]
const ENGINE_LENGTH: u8 = {
    assert!(ENGINE.len() <= u8::MAX as usize);
    ENGINE.len() as u8
};

/// The bytes of the magic and of the format's version.
const MAGIC_LENGTH: usize = 4;
const FORMAT_LENGTH: usize = 2;

/// The bytes of the checksum at the end.
const CHECKSUM_LENGTH: usize = 4;

/// The most bytes a compressed payload may inflate to.
const MOST_INFLATED: u64 = 64 * 1024 * 1024;

/// Splitmix64's increment and its two multipliers.
const GAMMA: u64 = 0x9E37_79B9_7F4A_7C15;
const FIRST_MULTIPLIER: u64 = 0xBF58_476D_1CE4_E5B9;
const SECOND_MULTIPLIER: u64 = 0x94D0_49BB_1331_11EB;

/// The right shifts of splitmix64's three exclusive-or steps.
const SHIFTS: [u32; 3] = [30, 27, 31];

/// One kind of save, whose own header is `H` bytes long.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Kind<const H: usize> {
    /// The first four bytes of a file of the kind.
    pub magic: [u8; MAGIC_LENGTH],
    /// The format this build writes, the newest it reads.
    pub format: u16,
    /// The oldest format this build still reads.
    pub oldest: u16,
    /// Whether the payload is compressed.
    pub compressed: bool,
}

/// A value kept in a save of its own kind, whose own header is `H` bytes long.
pub trait Save<const H: usize = 0>: Serialize + DeserializeOwned {
    /// The kind of save that holds the value.
    const KIND: Kind<H>;

    /// The value of `opened`, a save of a format before [`Kind::format`]. A kind with one
    /// format never gets here, and the default decodes the payload as the value itself.
    ///
    /// # Errors
    ///
    /// [`Refused::Broken`] when the payload does not decode as what that format holds.
    fn from_older(opened: &Opened<H>) -> Result<Self, Refused> {
        opened.decode()
    }

    /// The bytes of a save of the value, with the kind's own `header`.
    ///
    /// # Errors
    ///
    /// When the value does not encode.
    fn seal(&self, header: [u8; H]) -> Result<Vec<u8>, Unsealable> {
        Self::KIND.seal(header, self)
    }

    /// The value of `opened`, whichever of the kind's formats it is of.
    ///
    /// # Errors
    ///
    /// [`Refused::Broken`] when the payload does not decode as what its format holds.
    fn of(opened: &Opened<H>) -> Result<Self, Refused> {
        if opened.format == Self::KIND.format {
            opened.decode()
        } else {
            Self::from_older(opened)
        }
    }

    /// The value of save `bytes`, for a caller with no use for the header.
    ///
    /// # Errors
    ///
    /// [`Refused`] as [`Kind::open`] gives it, and for a payload that does not decode.
    fn open(bytes: &[u8]) -> Result<Self, Refused> {
        Self::of(&Self::KIND.open(bytes)?)
    }
}

/// Why a file does not open as a save of a kind.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Refused {
    /// The file is too short for the envelope or starts with another magic.
    #[error("the file is not a save of this kind")]
    NotASave,
    /// The file is of a format this build does not read.
    #[error("the save is of format {found}, and this build reads formats {oldest} to {newest}")]
    Format {
        /// The format the file is of.
        found: u16,
        /// The oldest format this build reads.
        oldest: u16,
        /// The newest.
        newest: u16,
    },
    /// The checksum does not match the header and the payload.
    #[error("the save's checksum does not match what it holds")]
    Checksum,
    /// The payload does not decode.
    #[error("the save's contents do not decode: {0}")]
    Broken(String),
}

/// Why a value cannot be sealed.
#[derive(Debug, thiserror::Error)]
pub enum Unsealable {
    /// The value does not encode in postcard.
    #[error("the save does not encode: {0}")]
    Encode(#[from] postcard::Error),
    /// The payload cannot be compressed.
    #[error("the save does not compress: {0}")]
    Compress(#[from] io::Error),
}

/// A save opened: its format, its kind's header, the engine's version that wrote it and the
/// payload, checked against the checksum and inflated, for [`Opened::decode`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Opened<const H: usize> {
    /// The format the file is of.
    pub format: u16,
    /// The kind's own header.
    pub header: [u8; H],
    /// The version of the engine that wrote the file, any byte that is no UTF-8 replaced.
    pub engine: String,
    payload: Vec<u8>,
}

impl<const H: usize> Opened<H> {
    /// The payload as a value of type `T`, which has to take every byte of it.
    ///
    /// # Errors
    ///
    /// [`Refused::Broken`] when the payload does not decode as `T` or holds more.
    pub fn decode<T: DeserializeOwned>(&self) -> Result<T, Refused> {
        let (value, rest) =
            postcard::take_from_bytes(&self.payload).map_err(|error| Refused::Broken(error.to_string()))?;
        if !rest.is_empty() {
            return Err(Refused::Broken(format!(
                "the value leaves {} of the payload's bytes unread",
                rest.len()
            )));
        }
        Ok(value)
    }
}

impl<const H: usize> Kind<H> {
    /// The bytes of a save of `value` in this kind's format, with the kind's own `header`.
    ///
    /// # Errors
    ///
    /// When the value does not encode.
    pub fn seal<T: Serialize>(&self, header: [u8; H], value: &T) -> Result<Vec<u8>, Unsealable> {
        let mut bytes = self.magic.to_vec();
        bytes.extend_from_slice(&self.format.to_le_bytes());
        bytes.extend_from_slice(&header);
        bytes.push(ENGINE_LENGTH);
        bytes.extend_from_slice(ENGINE.as_bytes());
        let plain = postcard::to_stdvec(value)?;
        let mut payload = if self.compressed {
            let mut zlib = ZlibEncoder::new(Vec::new(), Compression::default());
            zlib.write_all(&plain)?;
            zlib.finish()?
        } else {
            plain
        };
        let checksum = checksum(&bytes, &payload);
        scramble(&mut payload, checksum);
        bytes.extend_from_slice(&payload);
        bytes.extend_from_slice(&checksum.to_le_bytes());
        Ok(bytes)
    }

    /// The save in `bytes`, of a format from [`Kind::oldest`] to [`Kind::format`]. The format
    /// is read before the checksum, so a file of a format this build does not know is refused
    /// as such whatever follows its header.
    ///
    /// # Errors
    ///
    /// [`Refused`] for a file of no save of the kind, of another format, whose checksum does
    /// not match or whose payload does not inflate.
    pub fn open(&self, bytes: &[u8]) -> Result<Opened<H>, Refused> {
        let (magic, rest) = bytes
            .split_first_chunk::<MAGIC_LENGTH>()
            .ok_or(Refused::NotASave)?;
        if *magic != self.magic {
            return Err(Refused::NotASave);
        }
        let (format, rest) = rest
            .split_first_chunk::<FORMAT_LENGTH>()
            .ok_or(Refused::NotASave)?;
        let format = u16::from_le_bytes(*format);
        if !(self.oldest..=self.format).contains(&format) {
            return Err(Refused::Format {
                found: format,
                oldest: self.oldest,
                newest: self.format,
            });
        }
        let (header, rest) = rest.split_first_chunk::<H>().ok_or(Refused::NotASave)?;
        let (engine_length, rest) = rest.split_first().ok_or(Refused::NotASave)?;
        let (engine, rest) = rest
            .split_at_checked(usize::from(*engine_length))
            .ok_or(Refused::NotASave)?;
        let (scrambled, stored) = rest
            .split_last_chunk::<CHECKSUM_LENGTH>()
            .ok_or(Refused::NotASave)?;
        let stored = u32::from_le_bytes(*stored);
        let mut payload = scrambled.to_vec();
        scramble(&mut payload, stored);
        if checksum(&bytes[..bytes.len() - rest.len()], &payload) != stored {
            return Err(Refused::Checksum);
        }
        if self.compressed {
            payload = inflate(&payload)?;
        }
        Ok(Opened {
            format,
            header: *header,
            engine: String::from_utf8_lossy(engine).into_owned(),
            payload,
        })
    }
}

/// The CRC-32 of `header` followed by `payload`.
fn checksum(header: &[u8], payload: &[u8]) -> u32 {
    let mut crc = Crc::new();
    crc.update(header);
    crc.update(payload);
    crc.sum()
}

/// `payload` as a zlib stream inflates it, up to [`MOST_INFLATED`] bytes.
fn inflate(payload: &[u8]) -> Result<Vec<u8>, Refused> {
    let mut inflated = Vec::new();
    ZlibDecoder::new(payload)
        .take(MOST_INFLATED + 1)
        .read_to_end(&mut inflated)
        .map_err(|error| Refused::Broken(error.to_string()))?;
    if inflated.len() as u64 > MOST_INFLATED {
        return Err(Refused::Broken(format!(
            "the payload inflates past {MOST_INFLATED} bytes"
        )));
    }
    Ok(inflated)
}

/// `bytes` each taken by an exclusive or with the next byte of a splitmix64 stream seeded with
/// `seed`, each output giving eight bytes, low byte first. Doing it twice gives `bytes` back.
fn scramble(bytes: &mut [u8], seed: u32) {
    let mut stream = SplitMix64(u64::from(seed));
    for chunk in bytes.chunks_mut(8) {
        for (byte, key) in chunk.iter_mut().zip(stream.next_u64().to_le_bytes()) {
            *byte ^= key;
        }
    }
}

/// Sebastiano Vigna's splitmix64 generator.
#[derive(Debug, Clone)]
struct SplitMix64(u64);

impl SplitMix64 {
    fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(GAMMA);
        let [first, second, third] = SHIFTS;
        let mut z = self.0;
        z = (z ^ (z >> first)).wrapping_mul(FIRST_MULTIPLIER);
        z = (z ^ (z >> second)).wrapping_mul(SECOND_MULTIPLIER);
        z ^ (z >> third)
    }
}
