//! The samples of the sound banks, ready to play.

use std::sync::Arc;

use tt_formats::era::Era;
use tt_formats::kali::{Chunk, Pack};
use tt_formats::sound::SoundBank;
use tt_world::sound::{Bank, Sample};

/// Why the banks of a pack cannot be read.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Error {
    /// The pack has no such item among its sound banks or their directories.
    #[error("the pack has no sound bank {0}")]
    Missing(usize),
    /// A bank and its directory do not fit together.
    #[error("sound bank {bank}: {source}")]
    Bank {
        /// The bank's number.
        bank: usize,
        /// What is wrong with it.
        source: tt_formats::sound::Error,
    },
}

/// One sample: signed 16-bit mono at its own rate.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Clip {
    /// The rate in hertz, the 32-bit value at offset 8 of the sample's record.
    pub rate: u32,
    /// The samples.
    pub data: Arc<[i16]>,
}

/// Bank `bank` of `pack`, its samples in order: item `bank` of the banks and of the
/// directories, as the original loads them.
fn read_bank(pack: &Pack<'_>, bank: Bank) -> Result<Vec<Clip>, Error> {
    let bank = usize::from(bank.0);
    let data = pack.item(Chunk::SoundBanks, bank).ok_or(Error::Missing(bank))?;
    let directory = pack
        .item(Chunk::SoundDirectories, bank)
        .ok_or(Error::Missing(bank))?;
    let parsed = SoundBank::parse(directory, data).map_err(|source| Error::Bank { bank, source })?;
    let clip = |sample: &tt_formats::sound::Sample<'_>| Clip {
        rate: sample.rate,
        data: sample
            .data
            .as_chunks::<2>()
            .0
            .iter()
            .map(|pair| i16::from_le_bytes(*pair))
            .collect(),
    };
    Ok(parsed.samples().iter().map(clip).collect())
}

/// Banks 0 to 4, which the original reads from items 0 to 4 of the pack's sound banks, and
/// which of them are loaded. The sixth item is the front end's.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Banks {
    clips: Vec<Vec<Clip>>,
    loaded: [bool; Self::COUNT],
}

impl Banks {
    /// How many banks the game loads.
    pub const COUNT: usize = 5;

    /// Reads the five banks of `pack`.
    ///
    /// # Errors
    ///
    /// [`Error`] when a bank is missing or does not fit its directory.
    pub fn read(pack: &Pack<'_>) -> Result<Self, Error> {
        (0..Self::COUNT)
            .map(|bank| read_bank(pack, Bank(u8::try_from(bank).unwrap_or(u8::MAX))))
            .collect::<Result<_, _>>()
            .map(Self::of)
    }

    /// The front end's bank, item 5 of the sound banks, which no level loads.
    ///
    /// # Errors
    ///
    /// [`Error`] when the bank is missing or does not fit its directory.
    pub fn read_front_end(pack: &Pack<'_>) -> Result<Vec<Clip>, Error> {
        read_bank(pack, Bank::FRONT_END)
    }

    /// Banks made of `clips`, one list for each bank from 0 up, every one of them loaded.
    #[must_use]
    pub fn of(clips: Vec<Vec<Clip>>) -> Self {
        Self {
            clips,
            loaded: [true; Self::COUNT],
        }
    }

    /// `sample`, when its bank is loaded and holds it.
    #[must_use]
    pub fn clip(&self, sample: Sample) -> Option<&Clip> {
        if !self.is_loaded(sample.bank) {
            return None;
        }
        self.clips
            .get(usize::from(sample.bank.0))?
            .get(usize::from(sample.number))
    }

    /// Whether `bank` is loaded.
    #[must_use]
    pub fn is_loaded(&self, bank: Bank) -> bool {
        let bank = usize::from(bank.0);
        self.loaded.get(bank).copied().unwrap_or(false) && self.clips.get(bank).is_some()
    }

    /// The banks a level of `era` has: the shared bank with banks 0 and 1 for
    /// the stone age, 1 and 2 for the medieval era, 2 and 3 for the modern era and 3 alone
    /// for the future. A level of no era has the shared bank alone.
    pub(crate) fn load_for(&mut self, era: Option<Era>) {
        let first = era.map(|era| usize::from(Bank::of_era(era).0));
        let shared = usize::from(Bank::SHARED.0);
        for (bank, loaded) in self.loaded.iter_mut().enumerate() {
            let of_era = first.is_some_and(|first| bank == first || bank == first + 1);
            *loaded = bank == shared || (bank < shared && of_era);
        }
    }

    /// The banks once the sound is closed and opened again:
    /// every bank freed, and the shared bank loaded again.
    pub(crate) fn speech_only(&mut self) {
        self.load_for(None);
    }

    /// The rate of `sample`, 0 when there is none.
    #[must_use]
    pub fn rate(&self, sample: Sample) -> i32 {
        let rate = self.clip(sample).map_or(0, |clip| clip.rate);
        i32::try_from(rate).unwrap_or(i32::MAX)
    }
}
