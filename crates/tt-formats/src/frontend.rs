//! The front end's screens: item n of
//! [`Chunk::FrontEndScreens`](crate::kali::Chunk::FrontEndScreens) is screen n.
//!
//! A screen is a `FORM` of type `CDAT` holding the 640 by 480 background (`PANL`, a picture)
//! and the screen's items: `FEND` chunks for the front list and `NEND` chunks for the back
//! list. Each item has a 20-byte `DATA`, then its pictures, one `BODY` each, and may have a
//! `TEXT`.
//! Each list holds its items in the reverse of the file's order. Unused screens are 2-byte
//! placeholders.

use crate::iff::{self, Chunk, Form, Id, u16_at};
use crate::panel::{Picture, Place};
use crate::parse::Parse;

#[cfg(test)]
mod tests;

const FEND: Id = Id(*b"FEND");
const NEND: Id = Id(*b"NEND");
const TEXT: Id = Id(*b"TEXT");

/// The most pictures an item keeps, f0 to f19.
pub const PICTURES: usize = 20;

/// Why a screen could not be read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum Error {
    /// The IFF structure is broken, a chunk is missing or one is too short.
    #[error(transparent)]
    Iff(#[from] iff::Error),
}

/// An item's type, byte 1 of its `DATA`. It decides how the item handles hover, press,
/// release and being put back.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ItemKind {
    /// A push button (type 0): f0 at rest, f1 drawn over it on hover, f2 while pressed.
    Button,
    /// The main menu's toggle between a standard and a tough game (type 1): f0 shows a standard
    /// game and f2 a tough one, f3 and f4 their pressed pictures.
    Toggle,
    /// Type 2. It has no hover picture, does nothing on press or release and has no action
    /// table. No item of the type is known.
    Kind2,
    /// The knob of a slider (type 4).
    SliderKnob,
    /// The up arrow of a slider (type 5).
    SliderUp,
    /// The down arrow of a slider (type 6).
    SliderDown,
    /// The track of a slider (type 7), which has no hover picture.
    SliderTrack,
    /// A box that only names itself in the status bar (type 8).
    Inert,
    /// A level icon of a map (type 12).
    LevelIcon,
    /// An era icon of the campaign menu (type 13).
    EraIcon,
    /// A slot of the load screen (type 14).
    LoadSlot,
    /// A slot of the save screen (type 15).
    SaveSlot,
    /// An animation (type 16), which steps through its frames and has no hover picture.
    Animation,
    /// Type 17. Like [`Self::Kind2`], and press and release pass it over as they do
    /// [`Self::Animation`].
    Kind17,
    /// A box of the engine's game options (type 18), which no screen of the disc has: a load
    /// slot's pictures, showing a setting and its value.
    Choice,
    /// Any other type (3, 9 to 11 and 19 to 255). The parser takes any byte, and such an item
    /// draws its hover picture and does nothing else. Only [`ItemKind::from`] makes this
    /// variant, so a named type never lands here.
    Other(u8),
}

impl ItemKind {
    /// The type's number.
    #[must_use]
    pub const fn raw(self) -> u8 {
        match self {
            Self::Button => 0,
            Self::Toggle => 1,
            Self::Kind2 => 2,
            Self::SliderKnob => 4,
            Self::SliderUp => 5,
            Self::SliderDown => 6,
            Self::SliderTrack => 7,
            Self::Inert => 8,
            Self::LevelIcon => 12,
            Self::EraIcon => 13,
            Self::LoadSlot => 14,
            Self::SaveSlot => 15,
            Self::Animation => 16,
            Self::Kind17 => 17,
            Self::Choice => 18,
            Self::Other(raw) => raw,
        }
    }
}

impl From<u8> for ItemKind {
    fn from(raw: u8) -> Self {
        match raw {
            0 => Self::Button,
            1 => Self::Toggle,
            2 => Self::Kind2,
            4 => Self::SliderKnob,
            5 => Self::SliderUp,
            6 => Self::SliderDown,
            7 => Self::SliderTrack,
            8 => Self::Inert,
            12 => Self::LevelIcon,
            13 => Self::EraIcon,
            14 => Self::LoadSlot,
            15 => Self::SaveSlot,
            16 => Self::Animation,
            17 => Self::Kind17,
            18 => Self::Choice,
            other => Self::Other(other),
        }
    }
}

/// One item of a screen.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Item<'a> {
    /// Byte 1, the item's type.
    pub kind: ItemKind,
    /// The word at 2: the hotspot's handler number and the item's string number.
    pub id: u16,
    /// The top left corner and the size, the words at 4 to 10.
    pub place: Place,
    /// Byte 13, the frame count of an animation.
    pub frames: u8,
    /// The words at 14 and 16, read and kept.
    pub kept: [u16; 2],
    /// The pictures in the file's order, `None` for a `BODY` of length 0.
    pub pictures: Vec<Option<&'a [u8]>>,
    /// The `TEXT` chunk's bytes, when the item has one.
    pub text: Option<&'a [u8]>,
}

impl Item<'_> {
    /// The bytes of an item's `DATA` the parser reads.
    const DATA: usize = 18;

    const KIND_AT: usize = 1;
    const ID_AT: usize = 2;
    const PLACE_AT: usize = 4;
    const FRAMES_AT: usize = 13;
    const KEPT_AT: [usize; 2] = [14, 16];

    /// Picture `number`, when the item has it.
    #[must_use]
    pub fn picture(&self, number: usize) -> Option<&[u8]> {
        self.pictures.get(number).copied().flatten()
    }
}

/// One screen of the front end.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Screen<'a> {
    /// The background, `PANL`.
    pub background: Picture<'a>,
    /// The front list, the reverse of the file's order of the `FEND` items.
    pub front: Vec<Item<'a>>,
    /// The back list, likewise for the `NEND` items.
    pub back: Vec<Item<'a>>,
}

impl<'a> Parse<'a> for Screen<'a> {
    type Error = Error;

    /// Reads a screen from its pack item. Chunks of other ids are passed over.
    fn parse(item: &'a [u8]) -> Result<Self, Error> {
        let form = Form::parse(item, Id::CDAT)?;
        let mut background = None;
        let (mut front, mut back) = (Vec::new(), Vec::new());
        for chunk in form.chunks() {
            let chunk = chunk?;
            match chunk.id {
                Id::PANL => background = Some(Picture::read(&chunk)?),
                FEND => front.insert(0, read_item(&chunk)?),
                NEND => back.insert(0, read_item(&chunk)?),
                _ => {}
            }
        }
        Ok(Self {
            background: background.ok_or(iff::Error::Missing(Id::PANL))?,
            front,
            back,
        })
    }
}

fn read_item<'a>(chunk: &Chunk<'a>) -> Result<Item<'a>, iff::Error> {
    let bytes = chunk.fields(Item::DATA)?;
    let place = Place::read(bytes, Item::PLACE_AT)?;
    let mut pictures = Vec::new();
    let mut text = None;
    for child in chunk.chunks() {
        let child = child?;
        if child.id == Id::BODY && pictures.len() < PICTURES {
            let picture = if child.data.is_empty() {
                None
            } else {
                Some(place.cut(chunk.id, child.data)?)
            };
            pictures.push(picture);
        } else if child.id == TEXT {
            text = Some(child.data);
        }
    }
    let [first_kept, second_kept] = Item::KEPT_AT;
    Ok(Item {
        kind: ItemKind::from(bytes[Item::KIND_AT]),
        id: u16_at(bytes, Item::ID_AT)?,
        place,
        frames: bytes[Item::FRAMES_AT],
        kept: [u16_at(bytes, first_kept)?, u16_at(bytes, second_kept)?],
        pictures,
        text,
    })
}
