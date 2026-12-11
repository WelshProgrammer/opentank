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
use tt_formats::envelope::{Kind, Refused, Unsealable};

use crate::typing::visible;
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
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "Vec<u16>", into = "Vec<u16>")]
pub(crate) struct Name(Vec<u16>);

impl Name {
    /// The name of the characters of `text` up to its first 0, cut at 20.
    pub(crate) fn of(text: &[u16]) -> Self {
        let characters = visible(text);
        Self(characters[..characters.len().min(NAME_CHARACTERS)].to_vec())
    }

    /// The characters.
    pub(crate) fn characters(&self) -> &[u16] {
        &self.0
    }
}

impl TryFrom<Vec<u16>> for Name {
    type Error = String;

    fn try_from(characters: Vec<u16>) -> Result<Self, String> {
        if characters.len() > NAME_CHARACTERS {
            Err(format!("a name of {} characters is too long", characters.len()))
        } else if characters.contains(&0) {
            Err("a name holds a character 0".to_owned())
        } else {
            Ok(Self(characters))
        }
    }
}

impl From<Name> for Vec<u16> {
    fn from(name: Name) -> Self {
        name.0
    }
}

impl Campaign {
    /// The bytes of a save of this campaign.
    ///
    /// # Errors
    ///
    /// When the campaign does not encode.
    pub(crate) fn seal(&self) -> Result<Vec<u8>, Unsealable> {
        CAMPAIGN.seal([], self)
    }

    /// The campaign of save `bytes`, logging the version of the engine that wrote it. A save
    /// of format 1 gives a game that has not cheated.
    ///
    /// # Errors
    ///
    /// [`Refused`] for bytes of no campaign save, of a format this build does not read, whose
    /// checksum does not match or that do not decode.
    pub(crate) fn open(bytes: &[u8]) -> Result<Self, Refused> {
        let opened = CAMPAIGN.open(bytes)?;
        tracing::debug!("the save was written by opentank {}", opened.engine);
        match opened.format {
            BEFORE_CHEATS => opened.decode::<CampaignBeforeCheats>().map(Into::into),
            _ => opened.decode(),
        }
    }

    /// The campaign of `bytes`, a save in the original's layout: 72 bytes, the tough byte
    /// tough when not 0, and a mode from 0 to 5. The name ends at its first 0. The original
    /// has no cheat mode, so the game has not cheated.
    ///
    /// # Errors
    ///
    /// A save of another size or of a mode above 5.
    pub(crate) fn from_original(bytes: &[u8]) -> Result<Self, String> {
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
