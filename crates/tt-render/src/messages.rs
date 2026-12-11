//! The message box: the ring the triggers' texts wait on, the four lines of the
//! box and how each types itself out.

use std::collections::VecDeque;

/// The most texts that wait on the ring: one entry of its 20 is always left empty.
const WAITING: usize = 19;

/// The most characters of a text the ring keeps.
const TEXT_LENGTH: usize = 149;

/// The lines of the box.
const LINES: usize = 4;

/// The 16-bit characters of a line's buffer.
const LINE_LENGTH: usize = 150;

/// The frames the box stays after a text arrives.
const SHOWN_FOR: u16 = 200;

/// The characters a line being typed gains a frame.
const TYPED_A_FRAME: u16 = 2;

/// A line as a pass drew it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Line {
    /// A line typed out, drawn whole.
    Whole(Vec<u16>),
    /// A line being typed: the characters typed so far, and the one being typed.
    Typing {
        /// The characters typed.
        typed: Vec<u16>,
        /// The character of the buffer at the count, which may be one an older text left
        /// past the end of this one, or `None` for a 0, which draws nothing in the typing font.
        next: Option<u16>,
    },
}

/// The ring of texts to show and the box that shows them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Messages {
    ring: VecDeque<Vec<u16>>,
    /// Each line's buffer: its text up to the first 0, and after that whatever an older,
    /// longer text left.
    lines: [[u16; LINE_LENGTH]; LINES],
    /// The characters of each line typed so far, which stay with the line's place when the
    /// lines move up.
    counts: [u16; LINES],
    /// Whether each line is typed out, which also stays with its place.
    done: [bool; LINES],
    /// The last line in use.
    last: Option<usize>,
    timer: u16,
    shown: bool,
    drawn: Vec<Line>,
}

impl Default for Messages {
    fn default() -> Self {
        Self {
            ring: VecDeque::new(),
            lines: [[0; LINE_LENGTH]; LINES],
            counts: [0; LINES],
            done: [false; LINES],
            last: None,
            timer: 0,
            shown: false,
            drawn: Vec::new(),
        }
    }
}

impl Messages {
    /// Puts `text` on the ring, kept to its first 149 characters. When 19 texts already wait
    /// there it is lost. An empty text takes an entry as any other does.
    pub fn put(&mut self, text: &[u16]) {
        if self.ring.len() < WAITING {
            self.ring.push_back(text[..text.len().min(TEXT_LENGTH)].to_vec());
        }
    }

    /// Empties the box: the first character of every line becomes 0, the rest of each buffer
    /// keeping what it held, no line is in use and the timer goes to 0. The counts and the done
    /// flags of the lines stay as they are.
    pub fn empty(&mut self) {
        for line in &mut self.lines {
            line[0] = 0;
        }
        self.last = None;
        self.timer = 0;
    }

    /// The box's part of a frame, which gives how many clicks the typing made.
    ///
    /// At most one text a frame comes off the ring. It becomes the box's next line, moving the
    /// lines up one when all four are in use, keeps the box up for 200 frames, and the box is
    /// drawn. Otherwise the box is drawn while its timer is above 0, the timer falls by 1, and
    /// on the frame after it reaches 0 the box is emptied.
    ///
    /// The lines are drawn from the top, each only once those above it are typed out. A line
    /// being typed shows its first n characters and clicks, and n gains 2 while n + 2 is below
    /// the line's length taken as a byte. After that n goes back to 0 and the line is done.
    pub fn pass(&mut self) -> u32 {
        self.drawn.clear();
        if let Some(text) = self.ring.pop_front() {
            self.timer = SHOWN_FOR;
            self.shown = true;
            self.add_line(&text);
            self.draw()
        } else if self.timer > 0 {
            self.timer -= 1;
            self.draw()
        } else {
            if self.shown {
                self.empty();
                self.shown = false;
            }
            0
        }
    }

    /// The lines the last pass drew, from the top.
    #[must_use]
    pub fn drawn(&self) -> &[Line] {
        &self.drawn
    }

    /// Makes `text` the next line. Past the fourth the lines move up one and the text goes in
    /// the fourth. Only the new line's done flag is cleared. Each copy
    /// takes the text up to and including its terminating 0 and nothing after.
    fn add_line(&mut self, text: &[u16]) {
        let mut last = self.last.map_or(0, |last| last + 1);
        if last >= LINES {
            for line in 1..LINES {
                let moved = self.lines[line];
                copy(&mut self.lines[line - 1], text_of(&moved));
            }
            last = LINES - 1;
        }
        copy(&mut self.lines[last], text);
        self.done[last] = false;
        self.last = Some(last);
    }

    fn draw(&mut self) -> u32 {
        let Some(last) = self.last else {
            return 0;
        };
        let mut clicks = 0;
        for index in 0..=last {
            if !self.done[..index].iter().all(|done| *done) {
                break;
            }
            let buffer = &self.lines[index];
            let line = text_of(buffer);
            if self.done[index] {
                self.drawn.push(Line::Whole(line.to_vec()));
                continue;
            }
            let count = self.counts[index];
            let typed = usize::from(count).min(line.len());
            self.drawn.push(Line::Typing {
                typed: line[..typed].to_vec(),
                next: buffer.get(usize::from(count)).copied().filter(|next| *next != 0),
            });
            clicks += 1;
            let length = u16::from(line.len().to_le_bytes()[0]);
            if count + TYPED_A_FRAME < length {
                self.counts[index] = count + TYPED_A_FRAME;
            } else {
                self.counts[index] = 0;
                self.done[index] = true;
            }
        }
        clicks
    }
}

/// The text of a line's buffer: its characters before the first 0.
fn text_of(buffer: &[u16]) -> &[u16] {
    let end = buffer
        .iter()
        .position(|character| *character == 0)
        .unwrap_or(buffer.len());
    &buffer[..end]
}

/// Copies `text` and its terminating 0 into the start of `buffer`, the rest of the
/// buffer left as it was. A text too long for the buffer keeps its first 149 characters.
fn copy(buffer: &mut [u16; LINE_LENGTH], text: &[u16]) {
    let text = text_of(text);
    let kept = text.len().min(LINE_LENGTH - 1);
    buffer[..kept].copy_from_slice(&text[..kept]);
    buffer[kept] = 0;
}

#[cfg(test)]
mod tests;
