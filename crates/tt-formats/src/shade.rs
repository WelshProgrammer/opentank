//! Shade tables and light tables: lookups from palette indexes to palette indexes.
//!
//! A shade table gives, for a brightness level and a colour, the colour to draw. A light table
//! gives a third colour for two.

use crate::bytes::{self, WrongSize};
use crate::palette::COLOURS;
use crate::parse::Parse;

/// Shade tables in the pack, one item each: table `n` is item `n`.
pub const SHADE_TABLES: usize = 7;

/// Brightness levels in a shade table.
pub const SHADE_LEVELS: usize = 32;

/// The level the game stores in each shade table's descriptor. In table 0 it leaves nearly
/// every colour as it is: lower levels darken and higher levels wash out towards white.
pub const FULL_BRIGHTNESS: usize = 24;

/// Light tables in the pack, one item each.
pub const LIGHT_TABLES: usize = 4;

/// One row of a table: a palette index for each of the 256 colours.
pub type Row = [u8; COLOURS];

/// A shade table: 32 rows of 256 palette indexes. Table n is item n of
/// [`Chunk::ShadeTables`](crate::kali::Chunk::ShadeTables).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ShadeTable<'a> {
    rows: &'a [Row],
}

impl<'a> ShadeTable<'a> {
    /// The 32 rows, level 0 first.
    #[must_use]
    pub fn rows(&self) -> &'a [Row] {
        self.rows
    }

    /// The colour to draw for `colour` at `level`, or `None` for a level above 31.
    #[must_use]
    pub fn shade(&self, level: usize, colour: u8) -> Option<u8> {
        self.rows.get(level).map(|row| row[usize::from(colour)])
    }
}

impl<'a> Parse<'a> for ShadeTable<'a> {
    type Error = WrongSize;

    /// Reads a shade table from its pack item of 8,192 bytes.
    fn parse(item: &'a [u8]) -> Result<Self, WrongSize> {
        bytes::rows("shade table", item, SHADE_LEVELS).map(|rows| Self { rows })
    }
}

/// A light table: 256 rows of 256 palette indexes. The game's see-through fills read the
/// row of the colour being drawn and the column of the index already on the surface.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct LightTable<'a> {
    rows: &'a [Row],
}

impl<'a> LightTable<'a> {
    /// The 256 rows in file order.
    #[must_use]
    pub fn rows(&self) -> &'a [Row] {
        self.rows
    }

    /// The entry at `row` and `column`.
    #[must_use]
    pub fn entry(&self, row: u8, column: u8) -> u8 {
        self.rows[usize::from(row)][usize::from(column)]
    }
}

impl<'a> Parse<'a> for LightTable<'a> {
    type Error = WrongSize;

    /// Reads a light table from its pack item of 65,536 bytes.
    fn parse(item: &'a [u8]) -> Result<Self, WrongSize> {
        bytes::rows("light table", item, COLOURS).map(|rows| Self { rows })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A table whose entry at `row` and `column` is their sum, cut to a byte.
    fn table(rows: usize) -> Vec<u8> {
        (0..rows * COLOURS)
            .map(|at| u8::try_from((at / COLOURS + at % COLOURS) % 256).unwrap())
            .collect()
    }

    #[test]
    fn a_shade_table_is_32_rows_of_256() {
        let item = table(SHADE_LEVELS);
        let shades = ShadeTable::parse(&item).unwrap();
        assert_eq!(shades.rows().len(), SHADE_LEVELS);
        assert_eq!(shades.shade(0, 200), Some(200));
        assert_eq!(shades.shade(FULL_BRIGHTNESS, 10), Some(34));
        assert_eq!(shades.shade(31, 255), Some(30));
        assert_eq!(shades.shade(32, 0), None);
        let wrong = |actual| WrongSize {
            what: "shade table",
            expected: 8192,
            actual,
        };
        assert_eq!(ShadeTable::parse(&item[..8191]), Err(wrong(8191)));
        assert_eq!(ShadeTable::parse(&table(33)), Err(wrong(8448)));
        assert_eq!(ShadeTable::parse(&[]), Err(wrong(0)));
    }

    #[test]
    fn a_light_table_is_256_rows_of_256() {
        let item = table(COLOURS);
        let lights = LightTable::parse(&item).unwrap();
        assert_eq!(lights.rows().len(), COLOURS);
        assert_eq!(lights.entry(3, 4), 7);
        assert_eq!(lights.entry(255, 255), 254);
        let short = LightTable::parse(&item[..65_535]);
        assert_eq!(
            short,
            Err(WrongSize {
                what: "light table",
                expected: 65_536,
                actual: 65_535
            })
        );
    }
}
