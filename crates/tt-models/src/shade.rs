//! The shade array: the seven shade tables as one run of rows.

use tt_formats::shade::{Row, SHADE_LEVELS, SHADE_TABLES, ShadeTable};

/// The seven shade tables one after another, as the game holds them in memory: 224 rows, so
/// that row `table × 32 + level` is a level of a table.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ShadeArray<'a>([ShadeTable<'a>; SHADE_TABLES]);

impl<'a> ShadeArray<'a> {
    /// Rows in the array.
    pub const ROWS: usize = SHADE_TABLES * SHADE_LEVELS;

    /// The array of `tables`, table 0 first.
    #[must_use]
    pub fn new(tables: [ShadeTable<'a>; SHADE_TABLES]) -> Self {
        Self(tables)
    }

    /// Row `row`, or `None` past the last one.
    #[must_use]
    pub fn row(&self, row: u8) -> Option<&'a Row> {
        let row = usize::from(row);
        self.0.get(row / SHADE_LEVELS)?.rows().get(row % SHADE_LEVELS)
    }
}

#[cfg(test)]
mod tests {
    use tt_formats::Parse;

    use super::*;
    use crate::testutil::shade_items;

    #[test]
    fn a_row_is_a_level_of_a_table() {
        let items = shade_items();
        let array = ShadeArray::new(std::array::from_fn(|table| {
            ShadeTable::parse(&items[table]).unwrap()
        }));
        assert_eq!(ShadeArray::ROWS, 224);
        assert_eq!(array.row(0).map(|row| row[5]), Some(5));
        assert_eq!(array.row(33).map(|row| row[5]), Some(38));
        assert_eq!(array.row(223).map(|row| row[0]), Some(223));
        assert_eq!(array.row(224), None);
        assert_eq!(array.row(255), None);
    }
}
