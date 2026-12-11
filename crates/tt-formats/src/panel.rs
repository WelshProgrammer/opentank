//! The in-game panel's art: item 0 of [`kali::Chunk::PanelArt`], a `FORM` of type `CDAT` with
//! one chunk per era, `STON`, `MEDI`, `MODN` and `FUTU`, each wrapping a `BODY` that holds the
//! era's own `FORM CDAT`.
//!
//! The era's form holds a version (`IVER`), the panel's own picture (`PANL`), the pictures
//! of the map view's border with the panel shown (`BRDP`) and hidden (`BRDN`), three bytes
//! for the picture window's shadow (`TBGC`), and the items the panel draws, each a `DATA`
//! chunk and up to six `BODY` chunks, one per frame. A picture's palette bytes are copied as
//! they stand, row by row.

use crate::bytes::Truncated;
use crate::era::Era;
use crate::iff::{self, Chunk, Form, Id, u16_at};
use crate::kali::{self, PackItem};
use crate::parse::Parse;

#[cfg(test)]
mod tests;

const IVER: Id = Id(*b"IVER");
const BRDP: Id = Id(*b"BRDP");
const BRDN: Id = Id(*b"BRDN");
const TBGC: Id = Id(*b"TBGC");

/// The items of the back list, which is drawn first.
const BACK: [Id; 5] = [
    Id(*b"BMRB"),
    Id(*b"TABG"),
    Id(*b"CHBG"),
    Id(*b"PHBG"),
    Id(*b"HLTK"),
];

/// The items of the front list.
const FRONT: [Id; 13] = [
    Id(*b"BUTT"),
    Id(*b"BUTA"),
    Id(*b"TWND"),
    Id(*b"WINS"),
    Id(*b"LOSE"),
    Id(*b"BMRS"),
    Id(*b"BMRG"),
    Id(*b"RHBG"),
    Id(*b"RHGR"),
    Id(*b"CHGR"),
    Id(*b"PHGR"),
    Id(*b"MESG"),
    Id(*b"MICO"),
];

/// The versions the game accepts.
const VERSIONS: [u16; 2] = [0, 4];

/// The bytes of `IVER`'s `DATA` the game reads: the version, a word.
const VERSION_DATA: usize = 2;

/// The bytes of `TBGC`'s `DATA` the game reads.
const SHADOW_DATA: usize = 6;

/// Where `TBGC`'s `DATA` holds the shadow's colour and its offsets across and down.
const SHADOW_AT: [usize; 3] = [1, 3, 5];

/// Why the panel's art could not be read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum Error {
    /// The IFF structure is broken, a chunk is missing or one is too short.
    #[error(transparent)]
    Iff(#[from] iff::Error),
    /// A version the game stops on.
    #[error("the panel's version is {0}; the game takes 0 or 4")]
    Version(u16),
}

/// A place on the screen or in the panel's picture: x, y, width and height.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Place {
    /// The left column.
    pub x: u16,
    /// The top row.
    pub y: u16,
    /// The width.
    pub w: u16,
    /// The height.
    pub h: u16,
}

impl Place {
    /// The size of a place in a chunk's `DATA`: four words.
    const BYTES: usize = 8;

    /// The bytes of a picture this size.
    #[must_use]
    pub fn area(self) -> usize {
        usize::from(self.w) * usize::from(self.h)
    }

    /// The four words at `at` of `data`.
    pub(crate) fn read(data: &[u8], at: usize) -> Result<Self, Truncated> {
        let word = |index: usize| u16_at(data, at + index * size_of::<u16>());
        Ok(Self {
            x: word(0)?,
            y: word(1)?,
            w: word(2)?,
            h: word(3)?,
        })
    }

    /// The place's area of bytes at the start of `body`, a picture of the chunk `id`.
    pub(crate) fn cut(self, id: Id, body: &[u8]) -> Result<&[u8], iff::Error> {
        body.get(..self.area()).ok_or(iff::Error::ShortPicture {
            id,
            len: body.len(),
            width: self.w,
            height: self.h,
        })
    }
}

/// A picture and where it goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Picture<'a> {
    /// Where it goes.
    pub place: Place,
    /// Its palette bytes, row by row.
    pub pixels: &'a [u8],
}

impl<'a> Picture<'a> {
    /// The picture of a chunk of a `DATA` holding its place and a `BODY`.
    pub(crate) fn read(chunk: &Chunk<'a>) -> Result<Self, iff::Error> {
        let place = Place::read(chunk.fields(Place::BYTES)?, 0)?;
        Ok(Self {
            place,
            pixels: place.cut(chunk.id, chunk.child(Id::BODY)?.data)?,
        })
    }
}

/// One item the panel draws: the 24 bytes of its `DATA` and its frames.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Item<'a> {
    /// The item's number, byte 1.
    pub number: u8,
    /// Byte 3: an item with it set is never drawn on the panel.
    pub hidden: bool,
    /// Where it goes in the panel's picture, the words at 6 to 12.
    pub place: Place,
    /// The five ids, the words at 14 to 22, that a key code is matched against.
    pub ids: [u16; 5],
    /// The pictures of frames 0 to 5, `None` for an empty `BODY` or none.
    pub frames: [Option<&'a [u8]>; 6],
}

impl Item<'_> {
    /// The bytes of an item's `DATA` the game reads.
    const DATA: usize = 24;

    const NUMBER_AT: usize = 1;
    const HIDDEN_AT: usize = 3;
    const PLACE_AT: usize = 6;
    const IDS_AT: [usize; 5] = [14, 16, 18, 20, 22];
}

/// The panel of one era.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct EraPanel<'a> {
    /// The version, `IVER`.
    pub version: u16,
    /// The panel's own picture, `PANL`.
    pub picture: Picture<'a>,
    /// The border round the map view with the panel shown, `BRDP`, in the order of the file.
    pub borders_shown: Vec<Picture<'a>>,
    /// The border with the panel hidden, `BRDN`.
    pub borders_hidden: Vec<Picture<'a>>,
    /// Bytes 1, 3 and 5 of `TBGC`: the picture window's shadow colour and its offsets across
    /// and down.
    pub shadow: [u8; 3],
    /// The back list, in the order it is drawn, which is the reverse of the file's.
    pub back: Vec<Item<'a>>,
    /// The front list, likewise.
    pub front: Vec<Item<'a>>,
}

/// The panel's art for the four eras: item 0 of [`kali::Chunk::PanelArt`].
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct PanelArt<'a> {
    eras: [EraPanel<'a>; Era::ALL.len()],
}

impl<'a> PanelArt<'a> {
    /// The panel of `era`.
    #[must_use]
    pub fn era(&self, era: Era) -> &EraPanel<'a> {
        &self.eras[era.index()]
    }
}

impl<'a> PackItem<'a> for PanelArt<'a> {
    const CHUNK: kali::Chunk = kali::Chunk::PanelArt;
}

impl<'a> Parse<'a> for PanelArt<'a> {
    type Error = Error;

    /// Reads the panel's art from its pack item. Chunks of ids the game does not read are
    /// passed over.
    fn parse(item: &'a [u8]) -> Result<Self, Error> {
        let file = Form::parse(item, Id::CDAT)?;
        let [stone_age, medieval, modern, future] = Era::ALL;
        Ok(Self {
            eras: [
                read_era(&file, stone_age)?,
                read_era(&file, medieval)?,
                read_era(&file, modern)?,
                read_era(&file, future)?,
            ],
        })
    }
}

fn read_era<'a>(file: &Form<'a>, era: Era) -> Result<EraPanel<'a>, Error> {
    let inner = file.era(era)?;
    let mut panel = EraPanel {
        version: 0,
        picture: Picture {
            place: Place::default(),
            pixels: &[],
        },
        borders_shown: Vec::new(),
        borders_hidden: Vec::new(),
        shadow: [0; 3],
        back: Vec::new(),
        front: Vec::new(),
    };
    let mut picture = None;
    for chunk in inner.chunks() {
        let chunk = chunk?;
        match chunk.id {
            IVER => panel.version = u16_at(chunk.fields(VERSION_DATA)?, 0).map_err(iff::Error::from)?,
            Id::PANL => picture = Some(Picture::read(&chunk)?),
            BRDP => panel.borders_shown.push(Picture::read(&chunk)?),
            BRDN => panel.borders_hidden.push(Picture::read(&chunk)?),
            TBGC => {
                let bytes = chunk.fields(SHADOW_DATA)?;
                panel.shadow = SHADOW_AT.map(|at| bytes[at]);
            }
            id if BACK.contains(&id) => panel.back.insert(0, read_item(&chunk)?),
            id if FRONT.contains(&id) => panel.front.insert(0, read_item(&chunk)?),
            _ => {}
        }
    }
    if !VERSIONS.contains(&panel.version) {
        return Err(Error::Version(panel.version));
    }
    panel.picture = picture.ok_or(iff::Error::Missing(Id::PANL))?;
    Ok(panel)
}

fn read_item<'a>(chunk: &Chunk<'a>) -> Result<Item<'a>, iff::Error> {
    let bytes = chunk.fields(Item::DATA)?;
    let place = Place::read(bytes, Item::PLACE_AT)?;
    let mut frames = [None; 6];
    let bodies = chunk
        .chunks()
        .filter_map(|child| child.ok().filter(|child| child.id == Id::BODY));
    for (frame, body) in frames.iter_mut().zip(bodies) {
        if !body.data.is_empty() {
            *frame = Some(place.cut(chunk.id, body.data)?);
        }
    }
    let mut ids = [0; Item::IDS_AT.len()];
    for (id, at) in ids.iter_mut().zip(Item::IDS_AT) {
        *id = u16_at(bytes, at)?;
    }
    Ok(Item {
        number: bytes[Item::NUMBER_AT],
        hidden: bytes[Item::HIDDEN_AT] != 0,
        place,
        ids,
        frames,
    })
}
