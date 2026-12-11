//! The trig tables: sines, and four tables that turn a ratio back into an angle.
//!
//! Angles count 4,096 to a full turn. The loader reads five tables from the one
//! item, in this order: 5,120 sines, then 128 entries each of arcsines, arccosines, arctangents
//! of ratios up to 1 and arctangents of ratios from 1 to 10.
//!
//! The sines cover one turn and a quarter turn more, so a cosine is the entry a quarter turn
//! after its sine. The four inverse tables hold angles rounded down and capped at 1,023.

use crate::bytes::{Reader, WrongSize};
use crate::fixed::Fixed;
use crate::kali::{Chunk, PackItem};
use crate::parse::Parse;

/// Angle units in a full turn.
pub const TURN: usize = 4096;

/// Angle units in a quarter turn.
pub const QUARTER_TURN: usize = TURN / 4;

/// One of the inverse tables: 128 angles.
pub type InverseTable = [u16; TrigTable::INVERSE_ENTRIES];

/// The five trig tables, item 0 of [`Chunk::Trig`], copied out in order.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct TrigTable {
    sines: Vec<Fixed>,
    arcsines: InverseTable,
    arccosines: InverseTable,
    low_arctangents: InverseTable,
    high_arctangents: InverseTable,
}

impl TrigTable {
    /// Entries in the sine table: a turn and a quarter.
    pub const SINE_ENTRIES: usize = TURN + QUARTER_TURN;

    /// Entries in each of the four inverse tables.
    pub const INVERSE_ENTRIES: usize = 128;

    /// The ratio an arcsine, arccosine or low arctangent entry stands for is its index over
    /// this.
    pub const INVERSE_SCALE: usize = Self::INVERSE_ENTRIES - 1;

    /// The size of the pack item: 21,504 bytes.
    pub const BYTES: usize = Self::SINE_ENTRIES * Self::SINE_BYTES
        + Self::INVERSE_TABLES * Self::INVERSE_ENTRIES * Self::ANGLE_BYTES;

    const SINE_BYTES: usize = 4;
    const ANGLE_BYTES: usize = 2;
    const INVERSE_TABLES: usize = 4;

    /// The sine table: entry `i` is the sine of angle `i`, in 16.16 fixed point.
    #[must_use]
    pub fn sines(&self) -> &[Fixed] {
        &self.sines
    }

    /// The sine of `angle`, taken within one turn.
    #[must_use]
    pub fn sin(&self, angle: usize) -> Fixed {
        self.sines[angle % TURN]
    }

    /// The cosine of `angle`, taken within one turn: the entry a quarter turn after its sine.
    #[must_use]
    pub fn cos(&self, angle: usize) -> Fixed {
        self.sines[angle % TURN + QUARTER_TURN]
    }

    /// The arcsines: entry `i` is the angle whose sine is `i / 127`.
    #[must_use]
    pub fn arcsines(&self) -> &InverseTable {
        &self.arcsines
    }

    /// The arccosines: entry `i` is the angle whose cosine is `i / 127`.
    #[must_use]
    pub fn arccosines(&self) -> &InverseTable {
        &self.arccosines
    }

    /// The arctangents of ratios up to 1: entry `i` is the angle whose tangent is `i / 127`. The
    /// retail table's last entry is 511, one below an eighth of a turn.
    #[must_use]
    pub fn low_arctangents(&self) -> &InverseTable {
        &self.low_arctangents
    }

    /// The arctangents of ratios from 1 to 10: entry `i` is the angle whose tangent is
    /// `1 + (i + 1) × 9 / 128`.
    #[must_use]
    pub fn high_arctangents(&self) -> &InverseTable {
        &self.high_arctangents
    }
}

impl PackItem<'_> for TrigTable {
    const CHUNK: Chunk = Chunk::Trig;
}

impl Parse<'_> for TrigTable {
    type Error = WrongSize;

    /// Reads the tables from their pack item of 21,504 bytes.
    fn parse(data: &[u8]) -> Result<Self, WrongSize> {
        let wrong = WrongSize {
            what: "trig tables",
            expected: Self::BYTES,
            actual: data.len(),
        };
        if data.len() != Self::BYTES {
            return Err(wrong);
        }
        let mut reader = Reader::new(data);
        let sines = reader
            .bytes(Self::SINE_ENTRIES * Self::SINE_BYTES)
            .map_err(|_| wrong)?;
        let (sines, _) = sines.as_chunks::<{ Self::SINE_BYTES }>();
        let sines = sines.iter().copied().map(Fixed::from_le_bytes).collect();
        let mut inverse = || -> Result<InverseTable, WrongSize> {
            let mut table = [0; Self::INVERSE_ENTRIES];
            for entry in &mut table {
                *entry = reader.u16().map_err(|_| wrong)?;
            }
            Ok(table)
        };
        Ok(Self {
            sines,
            arcsines: inverse()?,
            arccosines: inverse()?,
            low_arctangents: inverse()?,
            high_arctangents: inverse()?,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Tables whose sine entry `i` is `i` and whose inverse entries count on from 5,120, which
    /// is enough to see which entry a lookup reads.
    fn counting() -> Vec<u8> {
        let sines = (0..TrigTable::SINE_ENTRIES).flat_map(|i| i32::try_from(i).unwrap().to_le_bytes());
        let inverse = (TrigTable::SINE_ENTRIES..TrigTable::SINE_ENTRIES + 4 * TrigTable::INVERSE_ENTRIES)
            .flat_map(|i| u16::try_from(i).unwrap().to_le_bytes());
        sines.chain(inverse).collect()
    }

    #[test]
    fn lookups_wrap_at_a_turn_and_cosines_read_a_quarter_turn_on() {
        let table = TrigTable::parse(&counting()).unwrap();
        assert_eq!(table.sines().len(), TrigTable::SINE_ENTRIES);
        assert_eq!(table.sin(5), Fixed(5));
        assert_eq!(table.sin(TURN + 5), Fixed(5));
        assert_eq!(table.cos(0), Fixed(1024));
        assert_eq!(table.cos(TURN - 1), Fixed(5119));
        assert_eq!(table.cos(usize::MAX), table.cos(usize::MAX % TURN));
    }

    #[test]
    fn the_inverse_tables_follow_the_sines_in_file_order() {
        let table = TrigTable::parse(&counting()).unwrap();
        assert_eq!((table.arcsines()[0], table.arcsines()[127]), (5120, 5247));
        assert_eq!((table.arccosines()[0], table.arccosines()[127]), (5248, 5375));
        assert_eq!(
            (table.low_arctangents()[0], table.low_arctangents()[127]),
            (5376, 5503)
        );
        assert_eq!(
            (table.high_arctangents()[0], table.high_arctangents()[127]),
            (5504, 5631)
        );
    }

    #[test]
    fn any_other_size_is_an_error() {
        let wrong = |actual| WrongSize {
            what: "trig tables",
            expected: 21_504,
            actual,
        };
        let bytes = counting();
        assert_eq!(TrigTable::parse(&bytes[..bytes.len() - 1]), Err(wrong(21_503)));
        assert_eq!(TrigTable::parse(&bytes[..bytes.len() - 4]), Err(wrong(21_500)));
        assert_eq!(TrigTable::parse(&[]), Err(wrong(0)));
        let mut longer = bytes;
        longer.extend([0; 4]);
        assert_eq!(TrigTable::parse(&longer), Err(wrong(21_508)));
    }
}
