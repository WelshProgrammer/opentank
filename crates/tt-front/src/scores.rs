//! The high score table: a level's block of `data\hstable`, drawing it, and entering a
//! time trial's result.

use tt_formats::clock::ClockTime;
use tt_formats::text::units;

use crate::font::TextStyle;
use crate::id;
use crate::picture::PLAIN;
use crate::strings::ENTER_NAME;
use crate::typing::{TEXT_CURSOR, Target, Typing, set, visible};
use crate::{FrontEnd, Mode};

/// The table's file, named as [`Storage`](crate::Storage) names it.
pub const FILE: &str = "data\\hstable";

/// A block of the file, one level's table: 30 cells of 150 16-bit characters, ten rows of
/// name, score and time.
const BLOCK: usize = 9_000;
/// The blocks of the file: eight for each of the four eras and eight that training and the
/// time trial share.
const BLOCKS: usize = 40;
/// The byte the file ends with, after its last block.
const LAST_BYTE: u8 = 26;
const CELL: usize = 150;
const CELL_BYTES: usize = 2 * CELL;
const COLUMNS: usize = 3;
const ROWS: usize = 10;
const CELLS: usize = ROWS * COLUMNS;

/// The cells of a row, in order.
const NAME: usize = 0;
const SCORE: usize = 1;
const TIME: usize = 2;

/// The first block of training and the time trial, which share it.
const SHARED_BLOCKS: usize = 32;

/// The word after the minutes in a time cell, matching the format of the shipped table.
const MINUTES: &str = "mins ";
/// The word after the seconds in a time cell, matching the format of the shipped table.
const SECONDS: &str = "secs";

/// Where the seconds of a time text are read from: its sixth character.
const SECONDS_AT: usize = 5;

/// The rows of a table the engine makes ([`fresh_file`]), best first. Every row has the name
/// [`FRESH_NAME`]. A campaign level's rows score [`FRESH_BOTTOM_SCORE`] at the bottom and
/// [`FRESH_SCORE_STEP`] more with each row up, and all show [`FRESH_CAMPAIGN_TIME`], in
/// minutes and seconds, which a campaign result is never ranked by. The rows of a block that
/// training and the time trial share score [`FRESH_TRIAL_SCORE`], so a time trial won with any
/// score is ranked by its time alone, and have [`FRESH_TRIAL_SECONDS`] of time left.
const FRESH_NAME: &str = "DMA DESIGN";
const FRESH_BOTTOM_SCORE: u32 = 0;
const FRESH_SCORE_STEP: u32 = 5_000;
const FRESH_CAMPAIGN_TIME: (u32, u32) = (59, 59);
const FRESH_TRIAL_SCORE: u32 = 0;
const FRESH_TRIAL_SECONDS: [u32; ROWS] = [10, 9, 8, 7, 6, 5, 4, 3, 2, 1];

/// The whole file of a table as the engine makes it for a game folder that has none: every
/// block full of the engine's own rows, best first, then the last byte.
#[must_use]
pub fn fresh_file() -> Vec<u8> {
    let from_the_bottom: Vec<u32> = (0..)
        .map(|rows_up| FRESH_BOTTOM_SCORE + FRESH_SCORE_STEP * rows_up)
        .take(ROWS)
        .collect();
    let campaign = Table::fresh(
        from_the_bottom
            .into_iter()
            .rev()
            .map(|score| (score, FRESH_CAMPAIGN_TIME)),
    );
    let shared = Table::fresh(
        FRESH_TRIAL_SECONDS
            .into_iter()
            .map(|seconds| (FRESH_TRIAL_SCORE, (0, seconds))),
    );
    let mut bytes = Vec::with_capacity(BLOCKS * BLOCK + 1);
    for block in 0..BLOCKS {
        let table = if block < SHARED_BLOCKS { &campaign } else { &shared };
        bytes.extend_from_slice(&table.bytes);
    }
    bytes.push(LAST_BYTE);
    bytes
}

/// A level's time as the original splits the clock up.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub(crate) struct Time {
    seconds: u32,
    minutes: u32,
    hours: u32,
}

impl Time {
    /// The time of the clock at `clock` steps, split as [`ClockTime::hms`] splits it.
    pub(crate) fn of_clock(clock: i32) -> Self {
        let (hours, minutes, seconds) = ClockTime(clock).hms();
        Self {
            seconds,
            minutes,
            hours,
        }
    }
}

/// The table: the 9,000 bytes of the block last read, zeros before any, and
/// the block they came from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Table {
    bytes: Vec<u8>,
    block: usize,
}

impl Default for Table {
    fn default() -> Self {
        Self {
            bytes: vec![0; BLOCK],
            block: 0,
        }
    }
}

impl Table {
    /// A block whose rows, from the top, have the name [`FRESH_NAME`] and the score and the
    /// time, in minutes and seconds, that `rows` gives each.
    fn fresh(rows: impl Iterator<Item = (u32, (u32, u32))>) -> Self {
        let mut table = Self::default();
        for (row, (score, (minutes, seconds))) in rows.take(ROWS).enumerate() {
            let first = row * COLUMNS;
            table.set_cell(first + NAME, &units(FRESH_NAME));
            table.set_cell(first + SCORE, &units(&score.to_string()));
            table.set_cell(first + TIME, &time_text(minutes, seconds));
        }
        table
    }

    /// The 150 characters of cell `cell`.
    fn cell(&self, cell: usize) -> Vec<u16> {
        let bytes = &self.bytes[cell * CELL_BYTES..(cell + 1) * CELL_BYTES];
        bytes
            .as_chunks::<2>()
            .0
            .iter()
            .map(|pair| u16::from_le_bytes(*pair))
            .collect()
    }

    /// Cell `cell` cleared, then `text` written at its start.
    fn set_cell(&mut self, cell: usize, text: &[u16]) {
        let bytes = &mut self.bytes[cell * CELL_BYTES..(cell + 1) * CELL_BYTES];
        bytes.fill(0);
        for (to, character) in bytes.as_chunks_mut::<2>().0.iter_mut().zip(text) {
            *to = character.to_le_bytes();
        }
    }

    /// The text of cell `cell` as the original narrows it: the low byte of each character up
    /// to the first 0.
    fn narrow(&self, cell: usize) -> Vec<u8> {
        visible(&self.cell(cell))
            .iter()
            .map(|character| character.to_le_bytes()[0])
            .collect()
    }
}

/// The block of `level` of `mode`: 8 × mode + level, but 32 + level for both training
/// and the time trial.
fn block(mode: Mode, level: u8) -> usize {
    match mode {
        Mode::Training | Mode::TimeTrial => SHARED_BLOCKS + usize::from(level),
        era => 8 * usize::from(era.raw()) + usize::from(level),
    }
}

/// The time text of `minutes` and `seconds`: each in decimal with no padding, followed by
/// its word.
fn time_text(minutes: u32, seconds: u32) -> Vec<u16> {
    time_bytes(minutes, seconds).into_iter().map(u16::from).collect()
}

/// The C library's `atoi` on the bytes of `text` up to its first 0: leading
/// white space skipped, a sign, then the digits up to the first other byte.
fn atoi(text: &[u8]) -> i32 {
    let mut bytes = text
        .iter()
        .copied()
        .take_while(|byte| *byte != 0)
        .skip_while(|byte| matches!(byte, b' ' | b'\t'..=b'\r'))
        .peekable();
    let negative = match bytes.peek() {
        Some(b'-') => {
            bytes.next();
            true
        }
        Some(b'+') => {
            bytes.next();
            false
        }
        _ => false,
    };
    let value = bytes.take_while(u8::is_ascii_digit).fold(0_i32, |value, digit| {
        value.wrapping_mul(10).wrapping_add(i32::from(digit - b'0'))
    });
    if negative { value.wrapping_neg() } else { value }
}

/// The seconds of a time text, as the original reads them: 60 × atoi(text) + atoi(the text
/// from its sixth character). With two digits of minutes the sixth character is a letter,
/// so the seconds count as 0.
fn seconds_of(text: &[u8]) -> u32 {
    let mut text = text.to_vec();
    text.resize(text.len().max(SECONDS_AT), 0);
    let minutes = atoi(&text);
    let seconds = atoi(&text[SECONDS_AT..]);
    minutes.wrapping_mul(60).wrapping_add(seconds).cast_unsigned()
}

impl FrontEnd<'_> {
    /// Reads the chosen level's block of the file over the table. A missing file leaves the
    /// table as it was, and bytes past a short file's end keep their old values.
    fn read_scores(&mut self) {
        let block = block(self.mode, self.level);
        self.scores.block = block;
        let Some(bytes) = self.storage.read(FILE) else {
            return;
        };
        let read = bytes.get(block * BLOCK..).unwrap_or_default();
        let length = read.len().min(BLOCK);
        self.scores.bytes[..length].copy_from_slice(&read[..length]);
    }

    /// Writes the table over its block of the file. A missing file is not made, and what lies
    /// past the block is kept.
    fn write_scores(&mut self) {
        let Some(mut bytes) = self.storage.read(FILE) else {
            return;
        };
        let start = self.scores.block * BLOCK;
        if bytes.len() < start + BLOCK {
            bytes.resize(start + BLOCK, 0);
        }
        bytes[start..start + BLOCK].copy_from_slice(&self.scores.bytes);
        self.storage.write(FILE, &bytes);
    }

    /// Draws each cell centred in its item in the lit style, on its resting picture.
    pub(crate) fn draw_scores(&mut self) {
        for cell in 0..CELLS {
            self.draw_cell(cell);
        }
    }

    /// Draws cell `cell` centred in its item in the lit style, on its resting picture.
    fn draw_cell(&mut self, cell: usize) {
        let Some(index) = self.cell_item(cell) else {
            return;
        };
        let text = visible(&self.scores.cell(cell)).to_vec();
        self.write(index, text, TextStyle::Lit, PLAIN);
    }

    fn cell_item(&self, cell: usize) -> Option<usize> {
        let cell = id::SCORE_CELLS.start() + u16::try_from(cell).ok()?;
        self.items.iter().position(|item| item.id == cell)
    }

    /// Tries the result against the level's table as the high score screen opens, after a won
    /// level or in view mode, where the score is 0. A time trial win goes by time and score,
    /// anything else by score alone. A row that takes the result gets the score and then the
    /// time, the table drawn after each, and `true` comes back while its name is typed.
    /// Otherwise the table is drawn unchanged, as it is for a result of a game that has
    /// cheated, which the original has no way to.
    pub(crate) fn enter_result(&mut self) -> bool {
        if !self.won && !self.view_only {
            return false;
        }
        if self.cheated && !self.view_only {
            self.enter_score = false;
            self.read_scores();
            self.draw_scores();
            return false;
        }
        let (score, time) = if self.view_only {
            (0, Time::default())
        } else {
            self.result
        };
        let timed = std::mem::take(&mut self.enter_score);
        let minutes = if timed {
            time.minutes.wrapping_add(time.hours.wrapping_mul(60))
        } else {
            time.minutes
        };
        let seconds = seconds_of(&time_bytes(minutes, time.seconds));
        self.read_scores();
        let row = (0..ROWS).find(|row| {
            let row_score = atoi(&self.scores.narrow(row * COLUMNS + SCORE)).cast_unsigned();
            if timed {
                seconds_of(&self.scores.narrow(row * COLUMNS + TIME)) < seconds && row_score <= score
            } else {
                row_score < score
            }
        });
        let Some(row) = row else {
            self.draw_scores();
            return false;
        };
        let first = row * COLUMNS * CELL_BYTES;
        self.scores.bytes.copy_within(
            first..(ROWS - 1) * COLUMNS * CELL_BYTES,
            first + COLUMNS * CELL_BYTES,
        );
        self.scores.bytes[first..first + COLUMNS * CELL_BYTES].fill(0);
        self.scores
            .set_cell(row * COLUMNS + SCORE, &units(&score.to_string()));
        self.draw_scores();
        let written = minutes.wrapping_add(time.hours.wrapping_mul(60));
        self.scores
            .set_cell(row * COLUMNS + TIME, &time_text(written, time.seconds));
        self.draw_scores();
        self.type_score_name(row);
        true
    }

    /// Shows [`ENTER_NAME`] in the status bar and clears the name cell of `row` to the text
    /// cursor, drawn in the lit style, for the name to be typed.
    fn type_score_name(&mut self, row: usize) {
        self.write_string(ENTER_NAME);
        let cell = row * COLUMNS + NAME;
        let mut name = vec![0; CELL];
        set(&mut name, 0, TEXT_CURSOR);
        self.scores.set_cell(cell, &name);
        self.draw_cell(cell);
        let Some(item) = self.cell_item(cell) else {
            self.end_score(row, &[]);
            return;
        };
        self.typing = Some(Typing {
            target: Target::Score { item, row },
            name,
        });
    }

    /// Ends a high score's name, `name`, for `row`: the cell takes it and is drawn again, the
    /// block is written back, and the palette cycling starts.
    pub(crate) fn end_score(&mut self, row: usize, name: &[u16]) {
        let cell = row * COLUMNS + NAME;
        self.scores.set_cell(cell, visible(name));
        self.draw_cell(cell);
        self.write_scores();
        self.start_cycling();
    }
}

/// The time text of `minutes` and `seconds` as bytes.
fn time_bytes(minutes: u32, seconds: u32) -> Vec<u8> {
    format!("{minutes}{MINUTES}{seconds}{SECONDS}").into_bytes()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_time_text_reads_right_only_with_one_digit_of_minutes() {
        assert_eq!(time_text(3, 7), units("3mins 7secs"));
        assert_eq!(seconds_of(b"3mins 7secs"), 187);
        assert_eq!(seconds_of(b"12mins 34secs"), 720);
        assert_eq!(seconds_of(b""), 0);
    }

    #[test]
    fn the_clock_splits_into_hours_minutes_and_seconds() {
        let time = Time::of_clock(20 * 3_725 + 19);
        assert_eq!((time.hours, time.minutes, time.seconds), (1, 2, 5));
    }

    #[test]
    fn training_and_the_time_trial_share_a_block() {
        assert_eq!(block(Mode::Training, 3), 35);
        assert_eq!(block(Mode::TimeTrial, 3), 35);
        assert_eq!(block(Mode::Modern, 3), 19);
    }

    #[test]
    fn atoi_skips_spaces_and_stops_at_the_first_other_byte() {
        assert_eq!(atoi(b"  50000x"), 50_000);
        assert_eq!(atoi(b"-12"), -12);
        assert_eq!(atoi(b"s7"), 0);
    }
}
