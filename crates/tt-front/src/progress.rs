//! The modes, the progress made in each and the levels they open.

use serde::{Deserialize, Serialize};
use tt_formats::era::Era;

use crate::Screen;

/// What is being played. A campaign save holds it as its number, and refuses any other.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "u8", into = "u8")]
pub enum Mode {
    /// Mode 0, the stone age campaign.
    StoneAge,
    /// Mode 1, the medieval campaign.
    Medieval,
    /// Mode 2, the modern campaign.
    Modern,
    /// Mode 3, the future campaign.
    Future,
    /// Mode 4, training.
    Training,
    /// Mode 5, the time trial.
    TimeTrial,
}

impl Mode {
    /// Every mode, in order.
    pub const ALL: [Self; 6] = [
        Self::StoneAge,
        Self::Medieval,
        Self::Modern,
        Self::Future,
        Self::Training,
        Self::TimeTrial,
    ];

    /// The mode's number.
    #[must_use]
    pub const fn raw(self) -> u8 {
        self as u8
    }

    /// The mode numbered `raw`, when there is one.
    #[must_use]
    pub fn from_raw(raw: u8) -> Option<Self> {
        Self::ALL.get(usize::from(raw)).copied()
    }

    /// Whether the mode is one of the four campaign eras.
    #[must_use]
    pub const fn is_campaign(self) -> bool {
        (self as u8) < 4
    }

    /// The era of a campaign mode, and none for training and the time trial.
    #[must_use]
    pub fn era(self) -> Option<Era> {
        Era::try_from(self as u8).ok()
    }

    /// The pack's level for `level` of this mode: 6 × mode + level for the eras, 24 + level for
    /// training and 32 + level for the time trial.
    #[must_use]
    pub fn level_index(self, level: u8) -> u8 {
        match self {
            Self::Training => 24 + level,
            Self::TimeTrial => 32 + level,
            era => 6 * era.raw() + level,
        }
    }

    /// The map screen of the mode.
    #[must_use]
    pub const fn map_screen(self) -> Screen {
        match self {
            Self::StoneAge => Screen::StoneAgeMap,
            Self::Medieval => Screen::MedievalMap,
            Self::Modern => Screen::ModernMap,
            Self::Future => Screen::FutureMap,
            Self::Training => Screen::TrainingMap,
            Self::TimeTrial => Screen::TimeTrialMap,
        }
    }
}

impl TryFrom<u8> for Mode {
    type Error = String;

    fn try_from(raw: u8) -> Result<Self, String> {
        Self::from_raw(raw).ok_or_else(|| format!("there is no mode {raw}"))
    }
}

impl From<Mode> for u8 {
    fn from(mode: Mode) -> Self {
        mode.raw()
    }
}

/// How many levels an era's campaign has; progress at this or above is complete.
const ERA_LEVELS: u32 = 6;

/// Training's progress after a new game, which also reads as complete.
const TRAINING_START: u32 = 8;

/// The first byte of each record after a new game.
const RECORD_START: u8 = 99;

/// The six progress records, one per mode, of 5 bytes each: a byte whose meaning is unknown,
/// then the mode's progress. A campaign save holds the records as they are, so their shape is
/// the save's.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Progress {
    records: [(u8, u32); 6],
}

impl Default for Progress {
    fn default() -> Self {
        Self::new()
    }
}

impl Progress {
    /// The progress of a new game: 0 in every mode but training, which starts at 8. Each
    /// record's first byte is 99.
    #[must_use]
    pub fn new() -> Self {
        let mut records = [(RECORD_START, 0); 6];
        records[usize::from(Mode::Training.raw())].1 = TRAINING_START;
        Self { records }
    }

    /// The progress of `mode`.
    #[must_use]
    pub fn of(&self, mode: Mode) -> u32 {
        self.records[usize::from(mode.raw())].1
    }

    /// The 30 bytes of the records, as a save holds them.
    #[must_use]
    pub fn to_bytes(&self) -> [u8; 30] {
        let mut bytes = [0; 30];
        for (record, (first, value)) in bytes.as_chunks_mut::<5>().0.iter_mut().zip(self.records) {
            record[0] = first;
            record[1..].copy_from_slice(&value.to_le_bytes());
        }
        bytes
    }

    /// The records from the 30 bytes a save holds.
    #[must_use]
    pub fn from_bytes(bytes: &[u8; 30]) -> Self {
        let mut records = [(0, 0); 6];
        for (record, bytes) in records.iter_mut().zip(bytes.as_chunks::<5>().0) {
            *record = (
                bytes[0],
                u32::from_le_bytes([bytes[1], bytes[2], bytes[3], bytes[4]]),
            );
        }
        Self { records }
    }

    /// Whether `level` of `mode` may be played: any level of training and the time trial, and
    /// an era's levels up to its progress.
    #[must_use]
    pub fn allows(&self, mode: Mode, level: u8) -> bool {
        !mode.is_campaign() || u32::from(level) <= self.of(mode)
    }

    /// The progress after `level` of `mode` is won. An era gains 1 when its progress is below 6
    /// and equal to the level. Training and the time trial set the level's won bit, bit
    /// 4 × level.
    pub fn advance(&mut self, mode: Mode, level: u8) {
        let value = &mut self.records[usize::from(mode.raw())].1;
        if mode.is_campaign() {
            if *value < ERA_LEVELS && *value == u32::from(level) {
                *value += 1;
            }
        } else {
            *value |= 1_u32.checked_shl(4 * u32::from(level)).unwrap_or(0);
        }
    }

    /// Whether `mode` is complete: progress of 6 or more, or for training 8 or more.
    #[must_use]
    pub fn is_complete(&self, mode: Mode) -> bool {
        let limit = if mode == Mode::Training {
            TRAINING_START
        } else {
            ERA_LEVELS
        };
        self.of(mode) >= limit
    }

    /// The latest era open: 3 when the modern era is complete, else 2 when the medieval one
    /// is, else 1 when the stone age is, else 0.
    #[must_use]
    pub fn latest_era(&self) -> u8 {
        [Mode::Modern, Mode::Medieval, Mode::StoneAge]
            .into_iter()
            .find(|mode| self.is_complete(*mode))
            .map_or(0, |mode| mode.raw() + 1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_era_is_played_in_order_and_replaying_a_level_does_not_advance_it() {
        let mut progress = Progress::new();
        assert!(progress.allows(Mode::StoneAge, 0));
        assert!(!progress.allows(Mode::StoneAge, 1));
        progress.advance(Mode::StoneAge, 1);
        assert_eq!(progress.of(Mode::StoneAge), 0);
        for level in 0..6 {
            progress.advance(Mode::StoneAge, level);
            progress.advance(Mode::StoneAge, level);
        }
        assert_eq!(progress.of(Mode::StoneAge), 6);
        progress.advance(Mode::StoneAge, 6);
        assert_eq!(progress.of(Mode::StoneAge), 6, "no further than 6");
        assert_eq!(progress.latest_era(), 1);
    }

    #[test]
    fn training_and_the_time_trial_keep_a_bit_for_each_level_won() {
        let mut progress = Progress::new();
        assert_eq!(progress.of(Mode::Training), 8);
        assert!(progress.is_complete(Mode::Training));
        assert!(progress.allows(Mode::TimeTrial, 7));
        progress.advance(Mode::TimeTrial, 7);
        progress.advance(Mode::TimeTrial, 1);
        assert_eq!(progress.of(Mode::TimeTrial), (1 << 28) | (1 << 4));
        assert_eq!(progress.latest_era(), 0);
    }

    #[test]
    fn the_records_go_to_and_from_bytes() {
        let mut progress = Progress::new();
        progress.advance(Mode::Training, 2);
        let bytes = progress.to_bytes();
        assert_eq!(bytes[..5], [99, 0, 0, 0, 0]);
        assert_eq!(bytes[20..25], [99, 8, 1, 0, 0]);
        assert_eq!(Progress::from_bytes(&bytes), progress);
    }

    #[test]
    fn a_mode_has_its_levels_and_its_map() {
        assert_eq!(Mode::Modern.level_index(4), 16);
        assert_eq!(Mode::Training.level_index(7), 31);
        assert_eq!(Mode::TimeTrial.level_index(0), 32);
        assert_eq!(
            Mode::ALL.map(Mode::map_screen),
            [
                Screen::StoneAgeMap,
                Screen::MedievalMap,
                Screen::ModernMap,
                Screen::FutureMap,
                Screen::TrainingMap,
                Screen::TimeTrialMap,
            ]
        );
    }
}
