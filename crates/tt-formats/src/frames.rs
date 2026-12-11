//! The frames of the picture animations: rectangles of a texture page that a picture model
//! shows one after another.
//!
//! The reader takes them from the one item of the animated tile chunk, a text file, into a
//! table, and a frame is written onto the one face of a picture model before it is drawn.

#[cfg(test)]
mod tests;

use crate::kali::{Chunk, PackItem};
use crate::model::FaceFlags;
use crate::parse::Parse;
use crate::pictures::Rectangle;

/// How a frame is drawn: the kind its letter in the text stands for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FrameKind {
    /// Kind 0, letter `O`: a plain picture.
    Plain,
    /// Kind 1, letters `/` and `H`: blended through entry 1 of table B.
    Blend1,
    /// Kind 2, letters `C` and `^`: blended through entry 2.
    Blend2,
    /// Kind 3, letter `D`: a picture that distorts what is under it.
    Distort,
    /// Kind 4, letters `+` and `S`: blended through entry 3.
    Blend3,
    /// Kind 5, letter `-`: blended through entry 4.
    Blend4,
}

impl FrameKind {
    const PLAIN: FaceFlags = FaceFlags::PICTURE;
    const BLEND_1: FaceFlags = Self::blended(1);
    const BLEND_2: FaceFlags = Self::blended(2);
    const DISTORT: FaceFlags = Self::PLAIN.union(FaceFlags::DISPLACES);
    const BLEND_3: FaceFlags = Self::blended(3);
    const BLEND_4: FaceFlags = Self::blended(4);

    /// A flat picture blended through entry `table` of table B.
    const fn blended(table: u8) -> FaceFlags {
        Self::PLAIN.union(FaceFlags::BLENDED).with_table_b(table)
    }

    fn of(letter: u8) -> Option<Self> {
        match letter {
            b'O' => Some(Self::Plain),
            b'/' | b'H' => Some(Self::Blend1),
            b'C' | b'^' => Some(Self::Blend2),
            b'D' => Some(Self::Distort),
            b'+' | b'S' => Some(Self::Blend3),
            b'-' => Some(Self::Blend4),
            _ => None,
        }
    }

    /// The flags the game gives the face of a model that shows a frame of this kind. Each
    /// includes [`FaceFlags::PICTURE`], so the model is drawn as a flat picture.
    #[must_use]
    pub fn flags(self) -> FaceFlags {
        match self {
            Self::Plain => Self::PLAIN,
            Self::Blend1 => Self::BLEND_1,
            Self::Blend2 => Self::BLEND_2,
            Self::Distort => Self::DISTORT,
            Self::Blend3 => Self::BLEND_3,
            Self::Blend4 => Self::BLEND_4,
        }
    }
}

/// One frame: a rectangle of the page of the picture model that shows it, and its kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Frame {
    /// The rectangle, by its first and last column and row.
    pub rectangle: Rectangle,
    /// How the frame is drawn.
    pub kind: FrameKind,
}

/// What is wrong with a line of the text.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum Fault {
    /// A group's first token is not one of the letters, alone or after spaces.
    #[error("a group starts with something other than one of the letters")]
    Letter,
    /// A number is not a run of decimal digits, alone or after spaces, that fits 8 bits.
    #[error("a number is not a whole number of 0 to 255")]
    Number,
    /// The line or the text ends inside a group. The original reads the rest of the group
    /// from what follows.
    #[error("it ends inside a group")]
    Short,
    /// A rectangle is empty or reaches past column or row 255.
    #[error("a rectangle is {width} by {height} at ({x}, {y})")]
    Rectangle {
        /// The first column.
        x: u8,
        /// The first row.
        y: u8,
        /// The width.
        width: u8,
        /// The height.
        height: u8,
    },
}

/// Why the frame text could not be read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum Error {
    /// A line is malformed.
    #[error("line {line} of the frame text: {fault}")]
    Line {
        /// The line, counted from 0.
        line: usize,
        /// What is wrong with it.
        fault: Fault,
    },
    /// The text has no `*` to end it. The original reads on past the item.
    #[error("the frame text has no end mark")]
    NoEnd,
    /// Something follows the `*` that ends the text.
    #[error("the frame text goes on after its end mark")]
    Trailing,
    /// The text does not hold the 631 frames the game's table has room for.
    #[error("the frame text has {0} frames; the game's table holds 631")]
    Count(usize),
}

/// The 631 frames, numbered from 0 across the whole text.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct FrameTable {
    frames: Vec<Frame>,
}

/// What ended a token.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum End {
    Comma,
    Line,
    Text,
}

/// The text as the game's readers take it: a token at a time.
pub(crate) struct Tokens<'a> {
    pub(crate) rest: &'a [u8],
}

impl<'a> Tokens<'a> {
    /// The next token and what ended it: a comma, a line feed, or the `*` that ends the
    /// text. Carriage returns are dropped by the callers, which pass over them. `None`
    /// when the item runs out first.
    pub(crate) fn next(&mut self) -> Option<(&'a [u8], End)> {
        let at = self
            .rest
            .iter()
            .position(|byte| matches!(byte, b',' | b'\n' | b'*'))?;
        let (token, rest) = self.rest.split_at(at);
        let end = match rest[0] {
            b',' => End::Comma,
            b'\n' => End::Line,
            _ => End::Text,
        };
        self.rest = &rest[1..];
        Some((token, end))
    }
}

/// A token with its carriage returns dropped and the spaces before it passed over.
fn trimmed(token: &[u8]) -> Vec<u8> {
    token
        .iter()
        .copied()
        .filter(|byte| *byte != b'\r')
        .skip_while(|byte| *byte == b' ')
        .collect()
}

fn number(token: &[u8]) -> Result<u8, Fault> {
    let digits = trimmed(token);
    let text = str::from_utf8(&digits).map_err(|_| Fault::Number)?;
    if text.is_empty() || !text.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err(Fault::Number);
    }
    text.parse().map_err(|_| Fault::Number)
}

impl FrameTable {
    /// How many frames the table holds.
    pub const FRAMES: usize = 631;

    /// The frames, in order of their numbers.
    #[must_use]
    pub fn frames(&self) -> &[Frame] {
        &self.frames
    }

    /// Frame `number`, or `None` past the last.
    #[must_use]
    pub fn get(&self, number: u16) -> Option<&Frame> {
        self.frames.get(usize::from(number))
    }

    /// One group after its letter token: four numbers, of which only the last may end the
    /// line or the text.
    pub(crate) fn group(letter: &[u8], tokens: &mut Tokens<'_>) -> Result<(Frame, End), Fault> {
        let [kind] = trimmed(letter)[..] else {
            return Err(Fault::Letter);
        };
        let kind = FrameKind::of(kind).ok_or(Fault::Letter)?;
        let mut numbers = [0_u8; 4];
        let mut end = End::Comma;
        for value in &mut numbers {
            if end != End::Comma {
                return Err(Fault::Short);
            }
            let (token, ended) = tokens.next().ok_or(Fault::Short)?;
            (*value, end) = (number(token)?, ended);
        }
        let [x, y, width, height] = numbers;
        let last = |first: u8, size: u8| size.checked_sub(1).and_then(|more| first.checked_add(more));
        let (Some(u1), Some(v1)) = (last(x, width), last(y, height)) else {
            return Err(Fault::Rectangle { x, y, width, height });
        };
        let rectangle = Rectangle { u0: x, v0: y, u1, v1 };
        Ok((Frame { rectangle, kind }, end))
    }
}

impl PackItem<'_> for FrameTable {
    const CHUNK: Chunk = Chunk::AnimatedTiles;
}

impl Parse<'_> for FrameTable {
    type Error = Error;

    /// Reads the text as the game does.
    ///
    /// A comma ends a token, a line feed ends a token and the line, and `*` ends a token and
    /// the text; carriage returns are dropped. A line is a header, everything up to its
    /// first comma, which is not used, and then groups of a letter and four numbers: x, y,
    /// width and height. A line with no comma adds no frames.
    ///
    /// The game checks nothing. This reader requires the `*` as the last byte, whole
    /// groups, a known letter alone or after spaces, numbers of 0 to 255 alone or after
    /// spaces, rectangles that stay on the page, and 631 frames in all.
    fn parse(item: &[u8]) -> Result<Self, Error> {
        if !item.contains(&b'*') {
            return Err(Error::NoEnd);
        }
        let mut tokens = Tokens { rest: item };
        let mut frames = Vec::with_capacity(Self::FRAMES);
        let mut line = 0;
        loop {
            let (_, mut end) = tokens.next().ok_or(Error::NoEnd)?;
            while end == End::Comma {
                let fault = |fault: Fault| Error::Line { line, fault };
                let (letter, ended) = tokens.next().ok_or(Error::NoEnd)?;
                if ended != End::Comma {
                    return Err(fault(Fault::Short));
                }
                let (frame, ended) = Self::group(letter, &mut tokens).map_err(fault)?;
                frames.push(frame);
                end = ended;
            }
            if end == End::Text {
                break;
            }
            line += 1;
        }
        if !tokens.rest.is_empty() {
            return Err(Error::Trailing);
        }
        if frames.len() != Self::FRAMES {
            return Err(Error::Count(frames.len()));
        }
        Ok(Self { frames })
    }
}

/// The text of 631 frames for tests, `per_line` to a line: frame `n` is `frame(n)`, as a
/// letter and x, y, width and height.
#[cfg(any(test, feature = "test-support"))]
#[must_use]
pub fn text(per_line: usize, frame: impl Fn(usize) -> (char, [u8; 4])) -> Vec<u8> {
    let numbers: Vec<usize> = (0..FrameTable::FRAMES).collect();
    let lines: Vec<String> = numbers
        .chunks(per_line.max(1))
        .enumerate()
        .map(|(line, numbers)| {
            let groups: Vec<String> = numbers
                .iter()
                .map(|number| {
                    let (letter, [x, y, width, height]) = frame(*number);
                    format!("{letter},{x},{y},{width},{height}")
                })
                .collect();
            format!(
                "line{line} fr={:02} tb=1 disp shared,{}",
                numbers.len(),
                groups.join(",")
            )
        })
        .collect();
    format!("{}*", lines.join("\r\n")).into_bytes()
}
