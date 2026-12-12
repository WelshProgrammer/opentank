//! The high scores as opentank keeps them, and the import of a table in the original game's
//! layout.
//!
//! The file is `SAVES\SCORES.SAV`, a save in the envelope every save of opentank's shares,
//! `OTHS` with no header of its own and no compression, whose payload is a [`Scores`]. The
//! original's `data\hstable` is read only when there is no file of opentank's, and is never
//! written.

use serde::{Deserialize, Serialize};
use tt_formats::envelope::{Kind, Save};
use tt_formats::text::units;

use crate::Mode;
use crate::kept::Imported;

/// The file of opentank's high scores, named as [`Storage`](crate::Storage) names it.
pub(crate) const FILE: &str = "SAVES\\SCORES.SAV";

/// The file of the original's table.
pub(crate) const ORIGINAL_FILE: &str = "data\\hstable";

/// The high scores' kind of save. Each format that has shipped stays readable: a new field
/// means a new format, which [`Save::from_older`] turns a save of an older one into.
const HIGH_SCORES: Kind<0> = Kind {
    magic: *b"OTHS",
    format: 1,
    oldest: 1,
    compressed: false,
};

/// The eras, each with a table for every one of its levels.
const ERAS: usize = 4;
/// The levels of an era, and of the tables training and the time trial share.
const LEVELS: usize = 8;
/// The rows of a table.
pub(crate) const ROWS: usize = 10;

/// The original's table: a block for each of the 40 tables, the eras' before the shared, then
/// one byte more. A block is ten rows of name, score and time, each a cell of 150 characters
/// of 16 bits whose text ends at a 0.
const CHARACTER_BYTES: usize = 2;
const CELL: usize = 150;
const CELL_BYTES: usize = CHARACTER_BYTES * CELL;
const ROW_BYTES: usize = Column::ALL.len() * CELL_BYTES;
const BLOCK: usize = ROWS * ROW_BYTES;
const BLOCKS: usize = (ERAS + 1) * LEVELS;
const ORIGINAL_SIZE: usize = BLOCKS * BLOCK + 1;

/// The most characters a row's name holds: a cell of the original's table less the 0 that
/// ends its text.
const NAME_CHARACTERS: usize = CELL - 1;

/// The word after the minutes of a time's text, as the original's table has it.
const MINUTES: &str = "mins ";
/// The word after the seconds.
const SECONDS: &str = "secs";

/// The rows of the tables the engine starts with, best first. Every row has the name
/// [`FRESH_NAME`]. A campaign level's rows score [`FRESH_BOTTOM_SCORE`] at the bottom and
/// [`FRESH_SCORE_STEP`] more with each row up, and all show [`FRESH_CAMPAIGN_TIME`], in
/// minutes and seconds, which a campaign result is never ranked by. The rows of a table that
/// training and the time trial share score [`FRESH_TRIAL_SCORE`], so a time trial won with any
/// score is ranked by its time alone, and have [`FRESH_TRIAL_SECONDS`] of time left.
const FRESH_NAME: &str = "DMA DESIGN";
const FRESH_BOTTOM_SCORE: u32 = 0;
const FRESH_SCORE_STEP: u32 = 5_000;
const FRESH_CAMPAIGN_TIME: (u32, u32) = (59, 59);
const FRESH_TRIAL_SCORE: u32 = 0;
const FRESH_TRIAL_SECONDS: [u32; ROWS] = [10, 9, 8, 7, 6, 5, 4, 3, 2, 1];

/// A row's name: up to 149 characters of 16 bits, none of them 0.
pub(crate) type RowName = crate::name::Name<NAME_CHARACTERS>;

/// The columns of a table, in the order its rows are drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Column {
    Name,
    Score,
    Time,
}

impl Column {
    /// Every column, in order.
    pub(crate) const ALL: [Self; 3] = [Self::Name, Self::Score, Self::Time];
}

/// A row of a table: who took it, the score, and the time as the row shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Row {
    pub(crate) name: RowName,
    pub(crate) score: u32,
    pub(crate) minutes: u32,
    pub(crate) seconds: u32,
}

impl Row {
    /// The text the row shows in `column`: the name, the score in decimal, or the time as
    /// [`time_text`] writes it.
    pub(crate) fn text(&self, column: Column) -> Vec<u16> {
        match column {
            Column::Name => self.name.characters().to_vec(),
            Column::Score => units(&self.score.to_string()),
            Column::Time => units(&time_text(self.minutes, self.seconds)),
        }
    }

    /// The row of `cells`, a row of the original's table. An empty score reads as 0 and an
    /// empty time as no minutes and no seconds, as the original reads them.
    fn from_cells(cells: &[u8; ROW_BYTES]) -> Result<Self, String> {
        let (cells, _) = cells.as_chunks::<CELL_BYTES>();
        let [name, score, time] = Column::ALL.map(|column| cell_text(&cells[column as usize]));
        let score = String::from_utf16_lossy(&score?);
        let time = String::from_utf16_lossy(&time?);
        let (minutes, seconds) = if time.is_empty() {
            (0, 0)
        } else {
            time_of(&time).ok_or_else(|| format!("{time:?} is no time"))?
        };
        Ok(Self {
            name: RowName::of(&name?),
            score: if score.is_empty() {
                0
            } else {
                number(&score).ok_or_else(|| format!("{score:?} is no score"))?
            },
            minutes,
            seconds,
        })
    }
}

/// The text of a time of `minutes` and `seconds`: each in decimal with no padding, followed
/// by its word.
pub(crate) fn time_text(minutes: u32, seconds: u32) -> String {
    format!("{minutes}{MINUTES}{seconds}{SECONDS}")
}

/// The minutes and seconds of `text`, a time as [`time_text`] writes one. The installed table
/// pads some of its seconds with a 0, which reads the same.
fn time_of(text: &str) -> Option<(u32, u32)> {
    let (minutes, rest) = text.split_once(MINUTES)?;
    Some((number(minutes)?, number(rest.strip_suffix(SECONDS)?)?))
}

/// The number `text` writes with decimal digits alone, when it has any and they fit.
fn number(text: &str) -> Option<u32> {
    if text.is_empty() || !text.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    text.parse().ok()
}

/// The characters of `cell` up to the 0 that ends its text.
fn cell_text(cell: &[u8; CELL_BYTES]) -> Result<Vec<u16>, String> {
    let (characters, _) = cell.as_chunks::<CHARACTER_BYTES>();
    let mut text: Vec<u16> = characters.iter().map(|pair| u16::from_le_bytes(*pair)).collect();
    let end = text
        .iter()
        .position(|character| *character == 0)
        .ok_or("a cell's text has no end")?;
    text.truncate(end);
    Ok(text)
}

/// One level's table: ten rows, best first.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Table {
    pub(crate) rows: [Row; ROWS],
}

impl Table {
    /// The table a campaign level starts with.
    pub(crate) fn fresh_campaign() -> Self {
        let from_the_bottom: Vec<u32> = (0..)
            .map(|rows_up| FRESH_BOTTOM_SCORE + FRESH_SCORE_STEP * rows_up)
            .take(ROWS)
            .collect();
        Self::fresh(
            from_the_bottom
                .into_iter()
                .rev()
                .map(|score| (score, FRESH_CAMPAIGN_TIME)),
        )
    }

    /// The table a level of training and the time trial starts with.
    fn fresh_shared() -> Self {
        Self::fresh(
            FRESH_TRIAL_SECONDS
                .into_iter()
                .map(|seconds| (FRESH_TRIAL_SCORE, (0, seconds))),
        )
    }

    /// A table whose rows, from the top, have the name [`FRESH_NAME`] and the score and the
    /// time, in minutes and seconds, that `rows` gives each.
    fn fresh(rows: impl IntoIterator<Item = (u32, (u32, u32))>) -> Self {
        let mut rows = rows.into_iter();
        Self {
            rows: std::array::from_fn(|_| {
                let (score, (minutes, seconds)) = rows.next().unwrap_or_default();
                Row {
                    name: RowName::of(&units(FRESH_NAME)),
                    score,
                    minutes,
                    seconds,
                }
            }),
        }
    }
}

/// Every table: one for each level of the four eras, and one for each level number that
/// training and the time trial share.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Scores {
    eras: [[Table; LEVELS]; ERAS],
    shared: [Table; LEVELS],
}

impl Default for Scores {
    /// The tables the engine starts with, for a game folder that has none.
    fn default() -> Self {
        Self {
            eras: std::array::from_fn(|_| std::array::from_fn(|_| Table::fresh_campaign())),
            shared: std::array::from_fn(|_| Table::fresh_shared()),
        }
    }
}

impl Scores {
    /// The table of `level` of `mode`, when the level is one of the mode's eight. Training's
    /// level and the time trial's of the same number share one.
    pub(crate) fn table(&self, mode: Mode, level: u8) -> Option<&Table> {
        let tables = match mode {
            Mode::Training | Mode::TimeTrial => &self.shared,
            era => &self.eras[usize::from(era.raw())],
        };
        tables.get(usize::from(level))
    }

    /// [`Scores::table`], to change.
    pub(crate) fn table_mut(&mut self, mode: Mode, level: u8) -> Option<&mut Table> {
        let tables = match mode {
            Mode::Training | Mode::TimeTrial => &mut self.shared,
            era => &mut self.eras[usize::from(era.raw())],
        };
        tables.get_mut(usize::from(level))
    }
}

impl Save for Scores {
    const KIND: Kind<0> = HIGH_SCORES;
}

impl Imported for Scores {
    /// The scores of `bytes`, a table in the original's layout: 360,001 bytes, whose last is
    /// never read. Every cell's text has to end at a 0, a score to be decimal digits and a
    /// time to read "3mins 7secs", with an empty score or time taken as 0. That covers the
    /// installed table and every row the original or an earlier opentank writes.
    ///
    /// # Errors
    ///
    /// A table of another size, or the first row with a cell that does not read so.
    fn from_original(bytes: &[u8]) -> Result<Self, String> {
        if bytes.len() != ORIGINAL_SIZE {
            return Err(format!(
                "{} bytes, where the original's table is {ORIGINAL_SIZE}",
                bytes.len()
            ));
        }
        let (blocks, _) = bytes.as_chunks::<BLOCK>();
        let mut scores = Self::default();
        let tables = scores.eras.iter_mut().flatten().chain(&mut scores.shared);
        for (block, (table, bytes)) in tables.zip(blocks).enumerate() {
            let (rows, _) = bytes.as_chunks::<ROW_BYTES>();
            for (number, (row, cells)) in table.rows.iter_mut().zip(rows).enumerate() {
                *row =
                    Row::from_cells(cells).map_err(|why| format!("row {number} of block {block}: {why}"))?;
            }
        }
        Ok(scores)
    }
}
