//! Synthetic trig items: a triangle wave with exact quarter turns, the same with arcsines and
//! arccosines of a test's own, and a true circle.

use super::put;
use crate::trig::{QUARTER_TURN, TURN, TrigTable};

/// The bytes of an angle of an inverse table.
const ANGLE_BYTES: usize = size_of::<u16>();

/// The bytes of the sine table, where the arcsines start.
const ARCSINES: usize = TrigTable::SINE_ENTRIES * size_of::<i32>();

/// Where the arccosines start.
const ARCCOSINES: usize = ARCSINES + TrigTable::INVERSE_ENTRIES * ANGLE_BYTES;

/// A trig item whose sine is a triangle wave, 64 for each angle unit up to a quarter turn, so
/// the quarter turns are exact, and whose arctangent of 0 to 1 holds its own index at each
/// entry, so an angle read from it names the entry. The other inverse tables are zeros.
///
/// # Panics
///
/// When an angle does not fit 32 bits or an index 16 bits, which none does.
#[must_use]
pub fn trig_item() -> Vec<u8> {
    const RISE: i32 = 64;
    let whole = |angle: usize| i32::try_from(angle).expect("an angle fits 32 bits");
    let (quarter, turn) = (whole(QUARTER_TURN), whole(TURN));
    let sine = |angle: i32| match angle % turn {
        angle if angle <= quarter => angle * RISE,
        angle if angle <= 3 * quarter => (2 * quarter - angle) * RISE,
        angle => (angle - turn) * RISE,
    };
    let mut item: Vec<u8> = (0..turn + quarter)
        .flat_map(|angle| sine(angle).to_le_bytes())
        .collect();
    item.resize(TrigTable::BYTES, 0);
    let table_bytes = TrigTable::INVERSE_ENTRIES * ANGLE_BYTES;
    let low_arctangents = TrigTable::BYTES - 2 * table_bytes;
    for index in 0..TrigTable::INVERSE_ENTRIES {
        let entry = u16::try_from(index).expect("an index of 128 entries fits 16 bits");
        put(
            &mut item,
            low_arctangents + index * ANGLE_BYTES,
            &entry.to_le_bytes(),
        );
    }
    item
}

/// [`trig_item`] with `arcsine(entry)` and `arccosine(entry)` in place of its zeros at each of
/// the 128 entries of the arcsine and arccosine tables.
///
/// # Panics
///
/// When an index does not fit 16 bits, which none does.
#[must_use]
pub fn trig_item_with(arcsine: impl Fn(u16) -> u16, arccosine: impl Fn(u16) -> u16) -> Vec<u8> {
    let mut item = trig_item();
    for index in 0..TrigTable::INVERSE_ENTRIES {
        let entry = u16::try_from(index).expect("an index of 128 entries fits 16 bits");
        let at = index * ANGLE_BYTES;
        put(&mut item, ARCSINES + at, &arcsine(entry).to_le_bytes());
        put(&mut item, ARCCOSINES + at, &arccosine(entry).to_le_bytes());
    }
    item
}

/// A trig item of a true circle: the sine of each angle, and the arcsine, arccosine and low
/// arctangent of each 127th, each rounded to the nearest. The high arctangents are zeros. The
/// values come from the platform's `f64` maths.
///
/// # Panics
///
/// When the sizes of the tables do not fit 16 bits, which none does.
#[must_use]
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "each value is a rounded whole number its type has room for"
)]
#[expect(
    clippy::disallowed_methods,
    reason = "a true circle's tables come from the float trig functions"
)]
pub fn circle_trig_item() -> Vec<u8> {
    use std::f64::consts::TAU;

    let one = f64::from(crate::Fixed::ONE.0);
    let turn = f64::from(u16::try_from(TURN).expect("a turn fits 16 bits"));
    let last = u8::try_from(TrigTable::INVERSE_SCALE).expect("the scale fits 8 bits");
    let angle = |radians: f64| (radians / TAU * turn).round() as u16;
    let mut item: Vec<u8> = (0..u16::try_from(TrigTable::SINE_ENTRIES).expect("the sines fit 16 bits"))
        .map(|entry| (f64::from(entry) / turn * TAU).sin())
        .flat_map(|sine| ((sine * one).round() as i32).to_le_bytes())
        .collect();
    let inverse: [fn(f64) -> f64; 3] = [f64::asin, f64::acos, f64::atan];
    for of in inverse {
        for entry in 0..=last {
            let part = f64::from(entry) / f64::from(last);
            item.extend(angle(of(part)).to_le_bytes());
        }
    }
    item.resize(TrigTable::BYTES, 0);
    item
}
