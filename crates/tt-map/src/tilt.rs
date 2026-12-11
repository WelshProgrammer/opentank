//! How a box rests on the ground, as the original works it out: an angle about x and one about z
//! from the heights of the ground at the ends of the box, and the y that stands the box on the
//! ground under its centre.

#[cfg(test)]
mod tests;

use tt_formats::Fixed;
use tt_formats::trig::TrigTable;
use tt_maths::rounded;

use crate::map::Map;

/// The last entry of the arctangent table of 0 to 1 that a slope reads: the entry of a slope of
/// 1 in 1.
///
/// The original has no limit: a steeper slope reads on into the arcsine, arctangent of 1 to 10
/// and arccosine tables that follow in memory, and beyond about 4 in 1 past all of them.
pub const STEEPEST_ENTRY: usize = TrigTable::INVERSE_ENTRIES - 1;

/// The box an object rests on the ground with, in 16.16 map points.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct GroundBox {
    /// One end of the box along x.
    pub x0: Fixed,
    /// The other end along x.
    pub x1: Fixed,
    /// The lowest y of the box.
    pub y0: Fixed,
    /// One end of the box along z.
    pub z0: Fixed,
    /// The other end along z.
    pub z1: Fixed,
}

/// How a box rests on the ground. The angles count 4,096 to the turn.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Tilt {
    /// The angle about x: negative where the ground rises with z.
    pub x_angle: i16,
    /// The angle about z: positive where the ground rises with x.
    pub z_angle: i16,
    /// The y position: the height of the ground under the centre less the lowest y of the box.
    pub y: Fixed,
}

/// The slope of `rise` over `run` in 16.16: `rise ÷ run × 65,536`, [`rounded`]. A slope too
/// steep for 32 bits, or a `run` of 0, gives −2,147,483,648.
#[must_use]
pub fn slope(rise: Fixed, run: Fixed) -> i32 {
    rounded(f64::from(rise.0) / f64::from(run.0) * f64::from(Fixed::ONE.0))
}

/// The entry of the arctangent table for a slope in 16.16: its size × 127 / 65,536, rounded
/// down and held at [`STEEPEST_ENTRY`].
///
/// The original rounds the product to a single-precision float first, which changes nothing
/// here: every product up to the last entry is below 8,388,608, which a float holds exactly.
fn entry(slope: i32) -> usize {
    let size = usize::try_from(slope.unsigned_abs()).unwrap_or(usize::MAX);
    (size.saturating_mul(TrigTable::INVERSE_SCALE) >> Fixed::FRACTION_BITS).min(STEEPEST_ENTRY)
}

/// The angle of a slope of `rise` over `run`, in units of 4,096 to the turn, as the original
/// reads it from the arctangent table of 0 to 1.
///
/// The entry is [`slope`]'s size × 127 / 65,536, rounded down, and the angle is the entry as
/// 16 bits, negated for a negative slope. A slope too steep for 32 bits reads the last entry
/// negated, and one steeper than 1 in 1 reads [`STEEPEST_ENTRY`]. A `run` of 0 gives 0: the
/// original skips the lookup for a box with no length along the axis.
#[must_use]
pub fn slope_angle(trig: &TrigTable, rise: Fixed, run: Fixed) -> i16 {
    if run == Fixed::ZERO {
        return 0;
    }
    let slope = slope(rise, run);
    let angle = trig.low_arctangents()[entry(slope)].cast_signed();
    if slope < 0 { angle.wrapping_neg() } else { angle }
}

impl Map {
    /// How a box rests on the map with its centre over (`x`, `z`), as the original works it out.
    ///
    /// With G the height [`Map::ground_at`] gives:
    ///
    /// - the x angle is the angle of a slope of G(`x`, `z1`) − G(`x`, `z0`) over `z0` − `z1`;
    /// - the z angle is the angle of a slope of G(`x1`, `z`) − G(`x0`, `z`) over `x1` − `x0`;
    /// - y is G(`x`, `z`) − `y0`.
    ///
    /// The angles are [`slope_angle`]'s, so each is 0 for a box with no length along its axis.
    /// The differences wrap at 32 bits as the original's do.
    #[must_use]
    pub fn tilt(&self, trig: &TrigTable, x: Fixed, z: Fixed, ground_box: GroundBox) -> Tilt {
        let height = |x, z| self.ground_at(x, z).height;
        let less = |a: Fixed, b: Fixed| Fixed(a.0.wrapping_sub(b.0));
        Tilt {
            x_angle: slope_angle(
                trig,
                less(height(x, ground_box.z1), height(x, ground_box.z0)),
                less(ground_box.z0, ground_box.z1),
            ),
            z_angle: slope_angle(
                trig,
                less(height(ground_box.x1, z), height(ground_box.x0, z)),
                less(ground_box.x1, ground_box.x0),
            ),
            y: less(height(x, z), ground_box.y0),
        }
    }
}
