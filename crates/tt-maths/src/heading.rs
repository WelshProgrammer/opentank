//! The heading of a pair from the inverse trig tables, three ways: by the shorter part's
//! share of the pair's length, by the second part's share alone, and by the cosine.

use tt_formats::Fixed;
use tt_formats::trig::TrigTable;

use crate::angle::TurnUnits as _;
use crate::float::{UNIT, rounded};

/// The heading [`heading`] gives the pair (0, 0).
pub const NO_HEADING: u16 = u16::TURN;

/// The arccosine table's entry for a cosine of 0 to 65,536: entry 127 × cosine / 65,536, the
/// product rounded to a single-precision float first.
#[must_use]
pub fn arccosine(cosine: u32, trig: &TrigTable) -> i32 {
    let index = rounded(f64::from(cosine) * 127.0).cast_unsigned() >> 16;
    let last = TrigTable::INVERSE_ENTRIES - 1;
    let entry = usize::try_from(index).map_or(last, |index| index.min(last));
    i32::from(trig.arccosines()[entry])
}

/// The table index made of a component: its size over the length, times 127, or `None`
/// when it falls before the tables. The original reads past the tables' 128 entries when the
/// size is above the length; the index is held at 127 here. A length of 0 makes the share
/// −2,147,483,648 ([`rounded`]) and the index −32,768.
fn index(component: i32, length: i32) -> Option<usize> {
    const LAST: usize = TrigTable::INVERSE_ENTRIES - 1;
    let share = rounded(f64::from(component.unsigned_abs()) / f64::from(length) * UNIT);
    let scaled = rounded(f64::from(share) * 127.0);
    usize::try_from(scaled.div_euclid(Fixed::ONE.0))
        .ok()
        .map(|index| index.min(LAST))
}

/// What [`heading`] reads in place of a table entry when its index falls before the tables. In
/// the original these are whatever 16-bit values lie 65,536 bytes before each table.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BeforeTables {
    /// The value read in place of an arcsine.
    pub arcsines: u16,
    /// The value read in place of an arccosine.
    pub arccosines: u16,
}

/// The heading of the pair (`a`, `b`), `length` long: 0 along +a, a quarter turn along +b, a
/// negative 16-bit value below the a axis, and [`NO_HEADING`] for (0, 0). The crane steers by
/// it. The arcsine of `b`'s share is used when `a` is the longer part, and the arccosine of
/// `a`'s share otherwise.
///
/// A length of 0 puts the index before the tables, and the matching value in `before` stands in
/// for the entry, put in its quarter as an entry would be.
#[must_use]
pub fn heading(a: i32, b: i32, length: i32, trig: &TrigTable, before: BeforeTables) -> u16 {
    if a == 0 && b == 0 {
        return NO_HEADING;
    }
    let angle = if a.unsigned_abs() >= b.unsigned_abs() {
        index(b, length).map_or(before.arcsines, |index| trig.arcsines()[index])
    } else {
        index(a, length).map_or(before.arccosines, |index| trig.arccosines()[index])
    };
    match (a < 0, b < 0) {
        (false, false) => angle,
        (true, false) => u16::HALF_TURN.wrapping_sub(angle),
        (true, true) => u16::HALF_TURN.wrapping_add(angle),
        (false, true) => angle.wrapping_neg(),
    }
}

/// The heading of the pair (`a`, `b`) of `length` from the arcsine table by `b`'s share of
/// the length alone: 0 along +a and a quarter turn along +b, always within 12 bits. A tank
/// following its route heads this way. A length of 0 is not reached in play; the first
/// entry is read for it.
#[must_use]
pub fn arcsine_heading(a: i32, b: i32, length: i32, trig: &TrigTable) -> u16 {
    let angle = trig.arcsines()[index(b, length).unwrap_or(0)];
    let heading = match (a, b) {
        (1.., 0..) => angle,
        (..=0, 0..) => u16::HALF_TURN.wrapping_sub(angle),
        (0.., ..0) if angle == 0 => 0,
        (0.., ..0) => u16::TURN.wrapping_sub(angle),
        (..0, ..0) => u16::HALF_TURN.wrapping_add(angle),
    };
    heading % u16::TURN
}

/// The heading of the pair (`a`, `b`) from the arccosine table, `n` being the pair's length:
/// the entry for `a` over `n`, put in its quarter by the signs of the two, from 0 to 4,095.
/// With `n` at 0 the signs alone give a quarter turn's multiple; that length is not reached in
/// play.
#[must_use]
pub fn cosine_heading(a: i32, b: i32, n: i32, trig: &TrigTable) -> u16 {
    let heading = if n == 0 {
        match (b.signum(), a.signum()) {
            (1, 0 | 1) => i32::QUARTER_TURN,
            (_, 1) => 0,
            (-1, _) => i32::HALF_TURN + i32::QUARTER_TURN,
            _ => i32::HALF_TURN,
        }
    } else {
        let cosine = rounded(f64::from(a) / f64::from(n) * UNIT);
        let found = arccosine(cosine.unsigned_abs(), trig);
        let mirrored = if cosine == 0 {
            found
        } else {
            i32::HALF_TURN - found
        };
        match (b.signum(), a.signum()) {
            (1, 0 | 1) => found,
            (1, _) | (0, -1 | 0) => mirrored,
            (_, 1) => i32::TURN - found,
            _ if cosine == 0 => i32::TURN - found,
            _ => i32::HALF_TURN + found,
        }
    };
    u16::try_from(heading & i32::ANGLE_MASK).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use tt_formats::Parse as _;
    use tt_formats::testutil::trig_item;

    use super::*;

    #[test]
    fn a_pair_of_no_length_takes_its_heading_from_the_signs() {
        let trig = TrigTable::parse(&trig_item()).unwrap();
        let headings = [
            (0, 1),
            (5, 1),
            (-5, 1),
            (5, 0),
            (5, -1),
            (0, -1),
            (-5, -1),
            (0, 0),
            (-5, 0),
        ]
        .map(|(a, b)| cosine_heading(a, b, 0, &trig));
        assert_eq!(headings, [1_024, 1_024, 2_048, 0, 0, 3_072, 3_072, 2_048, 2_048]);
    }

    #[test]
    fn a_length_of_0_reads_before_the_tables() {
        let trig = TrigTable::parse(&trig_item()).unwrap();
        let before = BeforeTables {
            arcsines: 65_535,
            arccosines: 7,
        };
        let headings = [(3, 1), (-3, 1), (-3, -1), (3, -1)].map(|(a, b)| heading(a, b, 0, &trig, before));
        assert_eq!(headings, [65_535, 2_049, 2_047, 1]);
        assert_eq!(heading(1, 3, 0, &trig, before), 7);
        assert_eq!(heading(0, 0, 0, &trig, before), NO_HEADING);
    }
}
