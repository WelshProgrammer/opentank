//! The high score table: the level's table of the scores opentank keeps, drawing it, and
//! entering a result.

pub(crate) mod table;
#[cfg(test)]
pub(crate) mod tests;

use tt_formats::clock::ClockTime;
use tt_formats::envelope::Refused;

pub(crate) use self::table::Table;
use self::table::{Column, FILE, ORIGINAL_FILE, ROWS, Row, RowName, Scores, time_text};
use crate::FrontEnd;
use crate::font::TextStyle;
use crate::id;
use crate::picture::PLAIN;
use crate::strings::ENTER_NAME;
use crate::typing::{TEXT_CURSOR, Target, Typing};

/// Where the seconds of a time text are read from: its sixth character.
const SECONDS_AT: usize = 5;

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
fn seconds_of(text: &str) -> u32 {
    let mut text = text.as_bytes().to_vec();
    text.resize(text.len().max(SECONDS_AT), 0);
    let minutes = atoi(&text);
    let seconds = atoi(&text[SECONDS_AT..]);
    minutes.wrapping_mul(60).wrapping_add(seconds).cast_unsigned()
}

impl Row {
    /// The seconds the row's time ranks as, read back from its text ([`seconds_of`]).
    fn ranked_seconds(&self) -> u32 {
        seconds_of(&time_text(self.minutes, self.seconds))
    }
}

impl FrontEnd<'_> {
    /// The scores kept in the game's folder ([`FrontEnd::read_kept`]), which are the tables
    /// the engine starts with when the folder has none. A file of opentank's that is refused
    /// is set aside there, and counts as none.
    ///
    /// # Errors
    ///
    /// [`Refused`] when opentank's file does not open and cannot be set aside.
    fn kept_scores(&mut self) -> Result<Scores, Refused> {
        self.read_kept(FILE, ORIGINAL_FILE).map(Option::unwrap_or_default)
    }

    /// Reads the chosen level's table over the one held. A file of opentank's that is refused
    /// and cannot be set aside gives the table the engine starts with, and a level with no
    /// table leaves the one held.
    fn read_scores(&mut self) {
        let scores = self.kept_scores().unwrap_or_default();
        if let Some(table) = scores.table(self.mode, self.level) {
            self.scores = table.clone();
        }
    }

    /// Writes the table held as the chosen level's, with every other table as the folder has
    /// it. A file of opentank's that is refused and cannot be set aside is left as it is, so
    /// a newer build's scores are not lost to this one, and the result is not kept.
    fn write_scores(&mut self) {
        let mut scores = match self.kept_scores() {
            Ok(scores) => scores,
            Err(refused) => {
                tracing::warn!("the high score is not kept: {refused}");
                return;
            }
        };
        if let Some(table) = scores.table_mut(self.mode, self.level) {
            *table = self.scores.clone();
            self.write_kept(FILE, &scores);
        }
    }

    /// Draws each cell centred in its item in the lit style, on its resting picture.
    pub(crate) fn draw_scores(&mut self) {
        for row in 0..ROWS {
            for column in Column::ALL {
                self.draw_cell(row, column);
            }
        }
    }

    /// Draws the cell of `row` in `column` centred in its item in the lit style, on its
    /// resting picture.
    fn draw_cell(&mut self, row: usize, column: Column) {
        let Some(index) = self.cell_item(row, column) else {
            return;
        };
        let text = self.scores.rows[row].text(column);
        self.write(index, text, TextStyle::Lit, PLAIN);
    }

    /// The item of the cell of `row` in `column`: the cells' items run along each row in turn.
    fn cell_item(&self, row: usize, column: Column) -> Option<usize> {
        let cell = row * Column::ALL.len() + column as usize;
        let cell = id::SCORE_CELLS.start() + u16::try_from(cell).ok()?;
        self.items.iter().position(|item| item.id == cell)
    }

    /// Tries the result against the level's table as the high score screen opens, after a won
    /// level or in view mode, where the score is 0. A time trial win goes by time and score,
    /// anything else by score alone. A row that takes the result pushes the rows below it
    /// down one, and `true` comes back while its name is typed. Otherwise the table is drawn
    /// unchanged, as it is for a result of a game that has cheated, which the original has no
    /// way to.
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
        let seconds = seconds_of(&time_text(minutes, time.seconds));
        self.read_scores();
        let row = self.scores.rows.iter().position(|row| {
            if timed {
                row.ranked_seconds() < seconds && row.score <= score
            } else {
                row.score < score
            }
        });
        let Some(row) = row else {
            self.draw_scores();
            return false;
        };
        self.scores.rows[row..].rotate_right(1);
        self.scores.rows[row] = Row {
            name: RowName::default(),
            score,
            minutes: minutes.wrapping_add(time.hours.wrapping_mul(60)),
            seconds: time.seconds,
        };
        self.draw_scores();
        self.type_score_name(row);
        true
    }

    /// Shows [`ENTER_NAME`] in the status bar and makes the name of `row` the text cursor,
    /// drawn in the lit style, for the name to be typed.
    fn type_score_name(&mut self, row: usize) {
        self.write_string(ENTER_NAME);
        let name = vec![TEXT_CURSOR];
        self.scores.rows[row].name = RowName::of(&name);
        self.draw_cell(row, Column::Name);
        let Some(item) = self.cell_item(row, Column::Name) else {
            self.end_score(row, &[]);
            return;
        };
        self.typing = Some(Typing {
            target: Target::Score { item, row },
            name,
        });
    }

    /// Ends a high score's name, `name`, for `row`: the row takes it and is drawn again, the
    /// table is written back, and the palette cycling starts.
    pub(crate) fn end_score(&mut self, row: usize, name: &[u16]) {
        self.scores.rows[row].name = RowName::of(name);
        self.draw_cell(row, Column::Name);
        self.write_scores();
        self.start_cycling();
    }
}
