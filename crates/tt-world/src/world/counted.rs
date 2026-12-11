//! The tables of the parts and the sheep, which the maker of a counted object fills and the
//! wide search goes through.

use crate::object::{Kind, ObjectNumber};

/// How many entries each table has.
const ENTRIES: usize = 512;

/// One table: an entry for each object, from a cursor that wraps at the end.
#[derive(Debug, Clone, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
struct Table {
    entries: Vec<Option<ObjectNumber>>,
    cursor: usize,
}

impl Default for Table {
    fn default() -> Self {
        Self {
            entries: vec![None; ENTRIES],
            cursor: 0,
        }
    }
}

impl Table {
    /// Puts `number` in the first free entry from the cursor, back to 0 after the last,
    /// and leaves the cursor on it.
    fn put(&mut self, number: ObjectNumber) {
        let free = (0..ENTRIES)
            .map(|step| (self.cursor + step) % ENTRIES)
            .find(|&entry| self.entries[entry].is_none());
        if let Some(entry) = free {
            self.entries[entry] = Some(number);
            self.cursor = entry;
        }
    }

    /// Frees the entry of `number`, which leaves the cursor where it is.
    fn free(&mut self, number: ObjectNumber) {
        for entry in &mut self.entries {
            if *entry == Some(number) {
                *entry = None;
            }
        }
    }
}

/// The two tables, all free with both cursors at 0 as each level is set up.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub(crate) struct Counted {
    parts: Table,
    sheep: Table,
}

impl Counted {
    /// Lists `number`, an object of kind `kind`, in its kind's table when it has one.
    pub(super) fn made(&mut self, number: ObjectNumber, kind: Kind) {
        match kind {
            Kind::Part(_) => self.parts.put(number),
            Kind::Sheep(_) => self.sheep.put(number),
            _ => {}
        }
    }

    /// Takes `number` out of whichever table lists it.
    pub(super) fn freed(&mut self, number: ObjectNumber) {
        self.parts.free(number);
        self.sheep.free(number);
    }

    /// The parts, in the order of their entries from 0.
    pub(super) fn parts(&self) -> impl Iterator<Item = usize> + '_ {
        self.parts.entries.iter().flatten().map(|number| number.index())
    }

    /// The sheep, in the order of their entries from 0.
    pub(super) fn sheep(&self) -> impl Iterator<Item = usize> + '_ {
        self.sheep.entries.iter().flatten().map(|number| number.index())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_entry_freed_behind_the_cursor_is_reused_only_once_the_cursor_comes_round() {
        let number = |n: usize| ObjectNumber::new(n).unwrap();
        let mut table = Table::default();
        for n in [7, 3, 5] {
            table.put(number(n));
        }
        table.free(number(3));
        table.put(number(9));
        let listed: Vec<usize> = table.entries.iter().flatten().map(|n| n.index()).collect();
        assert_eq!(listed, [7, 5, 9], "the order of making, with entry 1 left free");
        table.cursor = ENTRIES - 1;
        table.entries[ENTRIES - 1] = Some(number(1));
        table.put(number(2));
        assert_eq!(
            (table.entries[1], table.cursor),
            (Some(number(2)), 1),
            "wrapped round to it"
        );
    }
}
