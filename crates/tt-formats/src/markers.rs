//! The pictures of the markers: rectangles of a texture page that the game shows above an
//! instance while a marker animation runs on its object.
//!
//! The reader takes them from the one item of the sprite rectangle chunk, a text file, into
//! a table, a line to a marker.

#[cfg(test)]
mod tests;

use crate::frames::{End, Fault, FrameKind, FrameTable, Tokens};
use crate::kali::{Chunk, PackItem};
use crate::model::FaceFlags;
use crate::parse::Parse;
use crate::pictures::Rectangle;

/// One marker: a rectangle of the last page of the shared set, and the kind its letter in
/// the text stands for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct MarkerPicture {
    /// The rectangle, by its first and last column and row.
    pub rectangle: Rectangle,
    /// The kind of the letter, by the table the frames of the picture animations share.
    pub kind: FrameKind,
}

impl MarkerPicture {
    const PLAIN: FaceFlags = FaceFlags::PICTURE.union(FaceFlags::TEXTURED);
    const BLEND_1: FaceFlags = Self::blended(1);
    const BLEND_2: FaceFlags = Self::blended(2);
    const BLEND_3: FaceFlags = Self::blended(3);
    const HAZE: FaceFlags = Self::PLAIN.union(FaceFlags::DISPLACES);

    /// A textured flat picture blended through entry `table` of table B.
    const fn blended(table: u8) -> FaceFlags {
        Self::PLAIN.union(FaceFlags::BLENDED).with_table_b(table)
    }

    /// The face flags of a marker of this kind. They differ from a frame's: a marker is always
    /// textured, a [`FrameKind::Distort`] marker is blended through entry 3 of table B, and a
    /// [`FrameKind::Blend3`] marker distorts. `None` for [`FrameKind::Blend4`], whose marker
    /// keeps the flags it held before.
    #[must_use]
    pub fn flags(&self) -> Option<FaceFlags> {
        match self.kind {
            FrameKind::Plain => Some(Self::PLAIN),
            FrameKind::Blend1 => Some(Self::BLEND_1),
            FrameKind::Blend2 => Some(Self::BLEND_2),
            FrameKind::Distort => Some(Self::BLEND_3),
            FrameKind::Blend3 => Some(Self::HAZE),
            FrameKind::Blend4 => None,
        }
    }
}

/// Why the marker text could not be read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum Error {
    /// A group of a line is malformed.
    #[error("line {line} of the marker text: {fault}")]
    Line {
        /// The line, counted from 0.
        line: usize,
        /// What is wrong with it.
        fault: Fault,
    },
    /// A line has no group. The original leaves the line's marker as the table held it.
    #[error("line {0} of the marker text has no rectangle")]
    Empty(usize),
    /// The text has no `*` to end it. The original reads on past the item.
    #[error("the marker text has no end mark")]
    NoEnd,
    /// The text does not hold the 123 markers the marker animations show.
    #[error("the marker text has {0} lines; the marker animations show 123 markers")]
    Count(usize),
}

/// The 123 markers, numbered by their lines from 0.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct MarkerTable {
    markers: Vec<MarkerPicture>,
}

impl MarkerTable {
    /// How many markers the marker animations show: 0 to 122. An instance whose marker is
    /// 123 shows none.
    pub const MARKERS: usize = 123;

    /// The markers, in order of their numbers.
    #[must_use]
    pub fn markers(&self) -> &[MarkerPicture] {
        &self.markers
    }

    /// Marker `number`, or `None` past the last.
    #[must_use]
    pub fn get(&self, number: u8) -> Option<&MarkerPicture> {
        self.markers.get(usize::from(number))
    }
}

impl PackItem<'_> for MarkerTable {
    const CHUNK: Chunk = Chunk::SpriteRectangles;
}

impl Parse<'_> for MarkerTable {
    type Error = Error;

    /// Reads the text as the game does, with the token readers of the frame text
    /// ([`FrameTable`]).
    ///
    /// A line is a name, everything up to its first comma, which is not used, and then
    /// groups of a letter and four numbers: x, y, width and height. Each group of a line
    /// writes the line's marker, so the last one stands.
    ///
    /// The game checks nothing. This reader requires the `*`, a group on every line, whole
    /// groups, a known letter alone or after spaces, numbers of 0 to 255 alone or after
    /// spaces, rectangles that stay on the page, and 123 lines in all. What follows the `*`
    /// is passed over, as the game never reads it.
    fn parse(item: &[u8]) -> Result<Self, Error> {
        if !item.contains(&b'*') {
            return Err(Error::NoEnd);
        }
        let mut tokens = Tokens { rest: item };
        let mut markers = Vec::with_capacity(Self::MARKERS);
        loop {
            let line = markers.len();
            let (_, mut end) = tokens.next().ok_or(Error::NoEnd)?;
            let mut marker = None;
            while end == End::Comma {
                let fault = |fault: Fault| Error::Line { line, fault };
                let (letter, ended) = tokens.next().ok_or(Error::NoEnd)?;
                if ended != End::Comma {
                    return Err(fault(Fault::Short));
                }
                let (frame, ended) = FrameTable::group(letter, &mut tokens).map_err(fault)?;
                marker = Some(MarkerPicture {
                    rectangle: frame.rectangle,
                    kind: frame.kind,
                });
                end = ended;
            }
            markers.push(marker.ok_or(Error::Empty(line))?);
            if end == End::Text {
                break;
            }
        }
        if markers.len() != Self::MARKERS {
            return Err(Error::Count(markers.len()));
        }
        Ok(Self { markers })
    }
}

/// The text of 123 markers for tests, a line each: marker `n` is `marker(n)`, as a letter
/// and x, y, width and height.
#[cfg(any(test, feature = "test-support"))]
#[must_use]
pub fn text(marker: impl Fn(usize) -> (char, [u8; 4])) -> Vec<u8> {
    let lines: Vec<String> = (0..MarkerTable::MARKERS)
        .map(|number| {
            let (letter, [x, y, width, height]) = marker(number);
            format!("MARKER_{number},{letter},{x},{y},{width},{height}")
        })
        .collect();
    format!("{}*", lines.join("\r\n")).into_bytes()
}
