//! Angles, 4,096 to the turn: the units of a turn, the angle between two vectors as the
//! arccosine table gives it, and an angle in whole degrees.

use tt_formats::Fixed;
use tt_formats::trig::TrigTable;

use crate::float::{UNIT, float_term, rounded};
use crate::vector::{dot, length};

/// The units of a turn in each integer type the game keeps an angle in.
pub trait TurnUnits: Sized {
    /// A full turn: 4,096.
    const TURN: Self;
    /// Half a turn.
    const HALF_TURN: Self;
    /// A quarter turn.
    const QUARTER_TURN: Self;
    /// The low 12 bits, which hold an angle within one turn.
    const ANGLE_MASK: Self;
}

macro_rules! turn_units {
    ($($type:ty),*) => {$(
        impl TurnUnits for $type {
            const TURN: Self = 4_096;
            const HALF_TURN: Self = Self::TURN / 2;
            const QUARTER_TURN: Self = Self::TURN / 4;
            const ANGLE_MASK: Self = Self::TURN - 1;
        }
    )*};
}

turn_units!(i16, u16, i32, u32, usize);

const _: () = assert!(<usize as TurnUnits>::TURN == tt_formats::trig::TURN);

/// The angle [`angle_between`] gives when one of the vectors has no length.
pub const NO_ANGLE: u16 = u16::TURN;

/// An angle in whole degrees, 0 to 360: ((`angle` & 4,095) × 360 + 180) / 4,096. A tank's turn,
/// a weapon's arc and turning rate and a flyer's lean are read this way.
#[must_use]
pub fn whole_degrees(angle: u16) -> i32 {
    const DEGREES: i32 = 360;
    (i32::from(angle & u16::ANGLE_MASK) * DEGREES + DEGREES / 2) / i32::TURN
}

/// The angle between two vectors, from 0 to 2,048 with no sign, or [`NO_ANGLE`] when the
/// [`float_term`] of their lengths comes to 0. The dot product over that is the cosine,
/// rounded as [`rounded`] rounds.
#[must_use]
pub fn angle_between(a: [i32; 3], b: [i32; 3], trig: &TrigTable) -> u16 {
    let lengths = float_term(length(a), length(b));
    if lengths == 0 {
        return NO_ANGLE;
    }
    #[expect(clippy::cast_precision_loss, reason = "the quotient goes through a float")]
    let cosine = rounded(dot(a, b) as f64 / f64::from(lengths) * UNIT);
    angle_of_cosine(cosine, trig)
}

/// The angle whose cosine is `cosine`, held to 65,536 either way, as [`angle_between`]
/// looks it up: the arccosine table's entry for 127 times a cosine of 0 or more,
/// and half a turn less the entry for a cosine below 0.
#[must_use]
pub fn angle_of_cosine(cosine: i32, trig: &TrigTable) -> u16 {
    let cosine = cosine.clamp(-Fixed::ONE.0, Fixed::ONE.0);
    let entry = |cosine: i32| {
        let index = rounded(f64::from(cosine) * 127.0).div_euclid(Fixed::ONE.0);
        let last = TrigTable::INVERSE_ENTRIES - 1;
        trig.arccosines()[usize::try_from(index).map_or(0, |index| index.min(last))]
    };
    if cosine >= 0 {
        entry(cosine)
    } else {
        u16::HALF_TURN.wrapping_sub(entry(-cosine))
    }
}

/// The angle between two unit vectors: the angle of their dot product, with no
/// division by their lengths.
#[must_use]
pub fn angle_of(a: [i32; 3], b: [i32; 3], trig: &TrigTable) -> u16 {
    let one = i64::from(Fixed::ONE.0);
    let dot = dot(a, b).clamp(-one, one);
    angle_of_cosine(i32::try_from(dot).unwrap_or(Fixed::ONE.0), trig)
}
