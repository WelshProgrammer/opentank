//! The campaign save of a slot: the file opentank writes, and the import of a save in the
//! original game's layout.
//!
//! A slot's file is `SAVES\SLOTn.SAV`, a save in the envelope every save of opentank's shares,
//! `OTCS` with no header of its own and no compression, whose payload is a [`Campaign`]. The
//! original's `SAVES\SAVE.00n` is read only when the slot has no file of opentank's, and is
//! never written.

#[cfg(test)]
mod tests;

use serde::{Deserialize, Serialize};
use tt_formats::envelope::{Kind, Opened, Refused, Save};

use crate::kept::Imported;
use crate::{Mode, Progress};

/// The campaign saves' kind of save. Each format that has shipped stays readable: a new
/// field means a new format, whose loader turns a save of an older one into the newest.
const CAMPAIGN: Kind<0> = Kind {
    magic: *b"OTCS",
    format: 2,
    oldest: BEFORE_CHEATS,
    compressed: false,
};

/// The format of a campaign save from before cheat mode, which holds a
/// [`CampaignBeforeCheats`].
const BEFORE_CHEATS: u16 = 1;

/// The most characters a save's name holds, as the original's layout keeps them.
pub(crate) const NAME_CHARACTERS: usize = 20;

/// A save in the original's layout: the tough byte, the six progress records, the mode, then
/// the name, 20 characters of 16 bits, 72 bytes in all.
const TOUGH_AT: usize = 0;
const RECORDS_AT: usize = 1;
const MODE_AT: usize = 31;
const NAME_AT: usize = 32;
const ORIGINAL_SIZE: usize = NAME_AT + 2 * NAME_CHARACTERS;

/// The file of opentank's save in slot `slot`, 0 to 9.
pub(crate) fn save_file(slot: usize) -> String {
    format!("SAVES\\SLOT{slot}.SAV")
}

/// The file of the original's save in slot `slot`, 0 to 9.
pub(crate) fn original_file(slot: usize) -> String {
    format!("SAVES\\SAVE.00{slot}")
}

/// What a campaign save holds: whether the game is tough, the progress in each mode, the
/// mode, the slot's name and whether cheat mode has been on in a level of the game.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Campaign {
    pub(crate) tough: bool,
    pub(crate) progress: Progress,
    pub(crate) mode: Mode,
    pub(crate) name: Name,
    pub(crate) cheated: bool,
}

/// What a campaign save of format 1 holds: format 2's campaign without whether it cheated.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct CampaignBeforeCheats {
    tough: bool,
    progress: Progress,
    mode: Mode,
    name: Name,
}

impl From<CampaignBeforeCheats> for Campaign {
    fn from(before: CampaignBeforeCheats) -> Self {
        let CampaignBeforeCheats {
            tough,
            progress,
            mode,
            name,
        } = before;
        Self {
            tough,
            progress,
            mode,
            name,
            cheated: false,
        }
    }
}

/// A save's name: up to 20 characters of 16 bits, none of them 0.
pub(crate) type Name = crate::name::Name<NAME_CHARACTERS>;

impl Save for Campaign {
    const KIND: Kind<0> = CAMPAIGN;

    /// A save of format 1 gives a game that has not cheated.
    fn from_older(opened: &Opened<0>) -> Result<Self, Refused> {
        opened.decode::<CampaignBeforeCheats>().map(Into::into)
    }
}

impl Imported for Campaign {
    /// The campaign of `bytes`, a save in the original's layout: 72 bytes, the tough byte
    /// tough when not 0, and a mode from 0 to 5. The name ends at its first 0. The original
    /// has no cheat mode, so the game has not cheated.
    ///
    /// # Errors
    ///
    /// A save of another size or of a mode above 5.
    fn from_original(bytes: &[u8]) -> Result<Self, String> {
        let bytes: &[u8; ORIGINAL_SIZE] = bytes
            .try_into()
            .map_err(|_| format!("{} bytes, where the original writes {ORIGINAL_SIZE}", bytes.len()))?;
        let mut records = [0; MODE_AT - RECORDS_AT];
        records.copy_from_slice(&bytes[RECORDS_AT..MODE_AT]);
        let mode = Mode::from_raw(bytes[MODE_AT]).ok_or_else(|| format!("mode {}", bytes[MODE_AT]))?;
        let name: Vec<u16> = bytes[NAME_AT..]
            .as_chunks::<2>()
            .0
            .iter()
            .map(|pair| u16::from_le_bytes(*pair))
            .collect();
        Ok(Self {
            tough: bytes[TOUGH_AT] != 0,
            progress: Progress::from_bytes(&records),
            mode,
            name: Name::of(&name),
            cheated: false,
        })
    }
}
