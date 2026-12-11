//! Sound effect banks: a pack item of samples and a second item that says where each one is.
//!
//! Item *n* of the sample directory chunk describes item *n* of the sound bank chunk.

use std::convert::Infallible;

use crate::bytes::{slice, to_usize};
use crate::era::Era;
use crate::raw::raw_enum;
use crate::record::{self, Fields, Record};

raw_enum! {
    /// A sample of the front end's bank, item 5 of the sound banks, that the front end asks
    /// for by its number.
    pub enum FrontSound(u8) as "front end sound" {
        /// A press (sample 0), which each step of a bar on the sheet plays too.
        Press = 0,
        /// A release (sample 1).
        Release = 1,
        /// A refusal (sample 2).
        Refused = 2,
        /// A hover (sample 3).
        Hover = 3,
        /// Sample 4, one of the three that may play in a hover's place.
        Sample4 = 4,
        /// Sample 5, one of the three that may play in a hover's place, and what the credits
        /// play as their line flashes.
        Sample5 = 5,
        /// Sample 6, one of the three that may play in a hover's place.
        Sample6 = 6,
    }
}

/// The music the front end asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MenuMusic {
    /// The music of an era's campaign map (front end music 0 to 3).
    Era(Era),
    /// The menus' music (front end music 4).
    Menus,
}

/// Why a sound bank could not be read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum Error {
    /// The directory is not a whole number of 12-byte records.
    #[error("the sample directory is {0} bytes long, which is not a whole number of 12-byte records")]
    DirectorySize(usize),
    /// A sample runs past the end of the bank.
    #[error("sample {sample} is {length} bytes at offset {offset}, past the end of the bank")]
    Sample {
        /// The sample's position in the directory.
        sample: usize,
        /// Where its data starts in the bank.
        offset: u32,
        /// Its length in bytes.
        length: u32,
    },
}

/// One record of a sample directory: where a sample is in the bank and its rate.
struct SampleRecord {
    offset: u32,
    length: u32,
    rate: u32,
}

impl SampleRecord {
    const OFFSET_AT: usize = 0;
    const LENGTH_AT: usize = 4;
    const RATE_AT: usize = 8;
}

impl Record for SampleRecord {
    const NAME: &'static str = "sample directory";
    type Bytes = [u8; 12];
    type Error = Infallible;

    fn read(bytes: &Self::Bytes) -> Result<Self, Infallible> {
        Ok(Self {
            offset: bytes.u32_at::<{ Self::OFFSET_AT }>(),
            length: bytes.u32_at::<{ Self::LENGTH_AT }>(),
            rate: bytes.u32_at::<{ Self::RATE_AT }>(),
        })
    }
}

/// One sound effect.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Sample<'a> {
    /// The sample rate in hertz.
    pub rate: u32,
    /// The sample's bytes as the bank holds them. On the retail disc they read as signed 16-bit
    /// little-endian mono PCM.
    pub data: &'a [u8],
}

/// The samples of one bank, borrowing the bank's bytes.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct SoundBank<'a> {
    samples: Vec<Sample<'a>>,
}

impl<'a> SoundBank<'a> {
    /// Reads a bank from its directory and its sample data.
    ///
    /// # Errors
    ///
    /// [`Error::DirectorySize`] when the directory has a part record, and [`Error::Sample`] when
    /// a record points outside `bank`.
    pub fn parse(directory: &[u8], bank: &'a [u8]) -> Result<Self, Error> {
        let records =
            record::split_whole::<SampleRecord>(directory).ok_or(Error::DirectorySize(directory.len()))?;
        let samples = record::read_all::<SampleRecord>(records)
            .into_iter()
            .enumerate()
            .map(|(sample, SampleRecord { offset, length, rate })| {
                let data = slice(bank, to_usize(offset), to_usize(length)).map_err(|_| Error::Sample {
                    sample,
                    offset,
                    length,
                })?;
                Ok(Sample { rate, data })
            })
            .collect::<Result<_, Error>>()?;
        Ok(Self { samples })
    }

    /// Every sample, in directory order.
    #[must_use]
    pub fn samples(&self) -> &[Sample<'a>] {
        &self.samples
    }

    /// The sample at position `index` of the directory.
    #[must_use]
    pub fn sample(&self, index: usize) -> Option<Sample<'a>> {
        self.samples.get(index).copied()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record(offset: u32, length: u32, rate: u32) -> Vec<u8> {
        [offset.to_le_bytes(), length.to_le_bytes(), rate.to_le_bytes()].concat()
    }

    #[test]
    fn samples_are_cut_from_the_bank() {
        let directory = [record(0, 4, 11_025), record(4, 2, 8_200)].concat();
        let bank = [1, 2, 3, 4, 5, 6];
        let parsed = SoundBank::parse(&directory, &bank).unwrap();
        assert_eq!(parsed.samples().len(), 2);
        assert_eq!(
            parsed.sample(0),
            Some(Sample {
                rate: 11_025,
                data: &[1, 2, 3, 4]
            })
        );
        assert_eq!(parsed.sample(1).unwrap().data, [5, 6]);
        assert_eq!(parsed.sample(2), None);
    }

    #[test]
    fn part_records_and_samples_outside_the_bank_are_errors() {
        let directory = record(0, 4, 11_025);
        assert_eq!(
            SoundBank::parse(&directory[..11], &[0; 4]),
            Err(Error::DirectorySize(11))
        );
        assert_eq!(
            SoundBank::parse(&directory, &[0; 3]),
            Err(Error::Sample {
                sample: 0,
                offset: 0,
                length: 4
            })
        );
        let far = record(u32::MAX, u32::MAX, 0);
        assert!(matches!(
            SoundBank::parse(&far, &[0; 3]),
            Err(Error::Sample { .. })
        ));
    }
}
