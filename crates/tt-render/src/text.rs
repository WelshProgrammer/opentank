//! Text on the drawing surface: the fonts drawn over the map, where text goes and how a glyph
//! is put down.

use tt_formats::font::{Font, Glyph};
use tt_formats::kali::{Chunk, Pack};
use tt_models::Surface;

use crate::overlay::Error;

/// The fonts the text over the map is drawn in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum GameFont {
    /// Font 3, `MESSG1`: the messages.
    Messages,
    /// Font 4, `HISCRFNT`: the pop-ups, the clock and the score.
    Hud,
    /// Font 5, `LFONT`: the banners of the end of the game and the pause.
    Banner,
    /// Font 7, `MESSG2`: the character being typed in a message and its cursor.
    Typing,
}

impl GameFont {
    const ALL: [Self; 4] = [Self::Messages, Self::Hud, Self::Banner, Self::Typing];

    /// The font's item in the font chunks.
    const fn item(self) -> usize {
        match self {
            Self::Messages => 3,
            Self::Hud => 4,
            Self::Banner => 5,
            Self::Typing => 7,
        }
    }

    const fn index(self) -> usize {
        match self {
            Self::Messages => 0,
            Self::Hud => 1,
            Self::Banner => 2,
            Self::Typing => 3,
        }
    }
}

/// The messages, hud, banner and typing fonts, in that order.
#[derive(Debug, Clone)]
pub(crate) struct Fonts<'a>([Font<'a>; 4]);

impl<'a> Fonts<'a> {
    /// Reads the fonts from `pack`; the level's set-up takes the messages and banner fonts,
    /// and typing fonts.
    pub(crate) fn read(pack: &Pack<'a>) -> Result<Self, Error> {
        let item = |chunk: Chunk, item: usize| pack.item(chunk, item).ok_or(Error::Missing { chunk, item });
        let read = |number: GameFont| -> Result<Font<'a>, Error> {
            let at = number.item();
            Ok(Font::parse(
                item(Chunk::FontTables, at)?,
                item(Chunk::FontGlyphs, at)?,
            )?)
        };
        let [messages, hud, banner, typing] = GameFont::ALL;
        Ok(Self([read(messages)?, read(hud)?, read(banner)?, read(typing)?]))
    }

    /// The fonts given in the order of [`GameFont`].
    #[cfg(test)]
    pub(crate) fn of(fonts: [Font<'a>; 4]) -> Self {
        Self(fonts)
    }

    fn font(&self, number: GameFont) -> &Font<'a> {
        &self.0[number.index()]
    }

    fn glyph(&self, number: GameFont, character: u16) -> Option<Glyph<'a>> {
        self.font(number).character(character)
    }

    /// The line height of font `number`.
    pub(crate) fn line_height(&self, number: GameFont) -> i32 {
        self.font(number).line_height()
    }

    /// The width of `text` in font `number`.
    pub(crate) fn width(&self, number: GameFont, text: &[u16]) -> u16 {
        self.font(number).width(text)
    }

    /// Draws `text`, its characters before the first 0 with the length kept to a byte, in font
    /// `number` at the cursor.
    ///
    /// When the held flag is set it is cleared and the cursor goes back up a line to the held
    /// x, so the text carries on where a broken one's last piece ended. The wrapped flag is
    /// cleared. A text no wider than the room left on the line is drawn whole, and a wider one
    /// in pieces:
    ///
    /// - up to and including the next space, ".", "!", "," or "?", at most 149 characters:
    ///   drawn when x plus its width is below the room's width, and otherwise the wrapped flag
    ///   is set and the piece goes on a new line;
    /// - with no such character left, the characters that fit on the line are drawn, the held
    ///   x becomes x, a new line is made and the wrapped and held flags are set.
    ///
    /// The original retries a piece wider than a whole line for ever. Here such a piece is
    /// drawn at the start of a line anyway, and a line with no break character takes at least
    /// one character.
    pub(crate) fn write(&self, surface: &mut Surface, cursor: &mut Cursor, number: GameFont, text: &[u16]) {
        let height = self.line_height(number);
        if cursor.held {
            cursor.held = false;
            cursor.at.1 -= height;
            cursor.at.0 = cursor.held_x;
        }
        cursor.wrapped = false;
        let end = text
            .iter()
            .position(|character| *character == 0)
            .unwrap_or(text.len());
        let text = &text[..end.min(usize::from(end.to_le_bytes()[0]))];
        if i32::from(self.width(number, text)) <= cursor.room.0 - cursor.at.0 {
            self.draw(surface, cursor, number, text);
            return;
        }
        let mut i = 0;
        while i < text.len() {
            if let Some(e) = text[i..].iter().position(|character| BREAKS.contains(character)) {
                let e = i + e;
                let piece = &text[i..=e.min(i + PIECE - 1)];
                let fits = i32::from(self.width(number, piece)) + cursor.at.0 < cursor.room.0;
                if fits || cursor.at.0 == 0 {
                    self.draw(surface, cursor, number, piece);
                    i = e + 1;
                } else {
                    cursor.wrapped = true;
                    cursor.new_line(height);
                }
            } else {
                let mut k = self.fitting(number, &text[i..], cursor.room.0 - cursor.at.0);
                if k == 0 && cursor.at.0 == 0 {
                    k = 1;
                }
                self.draw(surface, cursor, number, &text[i..i + k]);
                i += k;
                cursor.held_x = cursor.at.0;
                cursor.new_line(height);
                cursor.wrapped = true;
                cursor.held = true;
            }
        }
    }

    /// How many characters of `text` fit in `room` pixels. Each takes its width off what is
    /// left while that is not 0; one that takes it below 0 is not counted and ends the count.
    /// A character with no glyph counts as no width.
    fn fitting(&self, number: GameFont, text: &[u16], room: i32) -> usize {
        let mut left = room;
        let mut count = 0;
        for character in text {
            if left == 0 {
                break;
            }
            left -= self
                .glyph(number, *character)
                .map_or(0, |glyph| i32::from(glyph.width));
            if left < 0 {
                break;
            }
            count += 1;
        }
        count
    }

    /// Draws each character of `text` that has a glyph: the glyph with its top left at the
    /// origin plus the cursor, which then moves right by the glyph's width. A glyph's bytes of
    /// 0 are left out and the others written as they are.
    fn draw(&self, surface: &mut Surface, cursor: &mut Cursor, number: GameFont, text: &[u16]) {
        for glyph in text.iter().filter_map(|character| self.glyph(number, *character)) {
            let width = usize::from(glyph.width).max(1);
            let (x, y) = (cursor.origin.0 + cursor.at.0, cursor.origin.1 + cursor.at.1);
            for (row, pixels) in (y..).zip(glyph.pixels.chunks_exact(width)) {
                put_row(surface, (x, row), pixels);
            }
            cursor.at.0 += i32::from(glyph.width);
        }
    }
}

/// The characters a text is broken after: space, ".", "!", "," and "?".
const BREAKS: [u16; 5] = [32, 46, 33, 44, 63];

/// The most characters of a piece of a broken text.
const PIECE: usize = 149;

pub(crate) use tt_formats::text::units;

/// Where text goes on the surface: an origin in surface pixels, the room from it, and a cursor
/// from the origin.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Cursor {
    pub(crate) origin: (i32, i32),
    pub(crate) room: (i32, i32),
    pub(crate) at: (i32, i32),
    /// The wrapped flag: the last text drawn was broken.
    pub(crate) wrapped: bool,
    /// The held flag and the held x: the last text ended a line without a break character,
    /// and where its last piece ended.
    held: bool,
    held_x: i32,
}

impl Cursor {
    /// The cursor for a surface region from (`left`, `top`) to (`right`, `bottom`), at the
    /// origin with the wrapped and held flags and the held x 0.
    pub(crate) fn new((left, top): (i32, i32), (right, bottom): (i32, i32)) -> Self {
        Self {
            origin: (left, top),
            room: (right - left, bottom - top),
            at: (0, 0),
            wrapped: false,
            held: false,
            held_x: 0,
        }
    }

    /// Moves the cursor: each coordinate only when it lies within the room.
    pub(crate) fn move_to(&mut self, (x, y): (i32, i32)) {
        if (0..self.room.0).contains(&x) {
            self.at.0 = x;
        }
        if (0..self.room.1).contains(&y) {
            self.at.1 = y;
        }
    }

    /// Starts a new line `height` rows down: x goes back to 0, and y to 0 when it is then
    /// above the room's height.
    pub(crate) fn new_line(&mut self, height: i32) {
        self.at.0 = 0;
        self.at.1 += height;
        if self.at.1 > self.room.1 {
            self.at.1 = 0;
        }
    }
}

/// Writes the bytes of `pixels` other than 0 along the row from (`x`, `y`) of `surface`.
/// What would fall off the surface is left out.
pub(crate) fn put_row(surface: &mut Surface, (x, y): (i32, i32), pixels: &[u8]) {
    let (width, height) = (i32::from(surface.width()), i32::from(surface.height()));
    if !(0..height).contains(&y) {
        return;
    }
    let row = usize::try_from(y * width).unwrap_or(0);
    let out = surface.pixels_mut();
    for (column, pixel) in (x..).zip(pixels) {
        if *pixel != 0
            && (0..width).contains(&column)
            && let Ok(column) = usize::try_from(column)
        {
            out[row + column] = *pixel;
        }
    }
}

#[cfg(test)]
pub(crate) mod tests;
