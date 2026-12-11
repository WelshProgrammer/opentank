//! What the ground does to a velocity: the push down a slope and the bounce of a landing.

use tt_formats::Fixed;
use tt_formats::trig::{TURN, TrigTable};
use tt_map::Slope;
use tt_maths::{float_term, float_term_by_single};

use super::{angle_of, cross, unit};

/// What the push down a slope is scaled by: an eighth of a map point a step.
const PUSH: i32 = 8_192;

/// The share of a landing's speed that surface 6 gives back, 0.45, which a landing uses in
/// place of the surface table's value.
pub const SURFACE_6_GIVE_BACK: i32 = 29_491;

/// The unit vector down a slope. A slope along both axes falls 16 degrees along each, and one
/// along a single axis 16 degrees along that one.
#[must_use]
pub const fn downhill(slope: Slope) -> [i32; 3] {
    const BOTH: i32 = 43_240;
    const BOTH_DOWN: i32 = -23_830;
    const SINGLE: i32 = 63_310;
    const SINGLE_DOWN: i32 = -17_446;
    match slope {
        Slope::Flat => [0; 3],
        Slope::FallsXFallsZ => [BOTH, BOTH_DOWN, BOTH],
        Slope::FallsXRisesZ => [BOTH, BOTH_DOWN, -BOTH],
        Slope::RisesXRisesZ => [-BOTH, BOTH_DOWN, -BOTH],
        Slope::RisesXFallsZ => [-BOTH, BOTH_DOWN, BOTH],
        Slope::FallsX => [SINGLE, SINGLE_DOWN, 0],
        Slope::RisesZ => [0, SINGLE_DOWN, -SINGLE],
        Slope::RisesX => [-SINGLE, SINGLE_DOWN, 0],
        Slope::FallsZ => [0, SINGLE_DOWN, SINGLE],
    }
}

/// The ground's normal on a slope.
#[must_use]
pub const fn normal(slope: Slope) -> [i32; 3] {
    const BOTH: i32 = 16_840;
    const BOTH_UP: i32 = 61_117;
    const SINGLE: i32 = 17_467;
    const SINGLE_UP: i32 = 63_387;
    match slope {
        Slope::Flat => [0, Fixed::ONE.0, 0],
        Slope::FallsXFallsZ => [BOTH, BOTH_UP, BOTH],
        Slope::FallsXRisesZ => [BOTH, BOTH_UP, -BOTH],
        Slope::RisesXRisesZ => [-BOTH, BOTH_UP, -BOTH],
        Slope::RisesXFallsZ => [-BOTH, BOTH_UP, BOTH],
        Slope::FallsX => [SINGLE, SINGLE_UP, 0],
        Slope::RisesZ => [0, SINGLE_UP, -SINGLE],
        Slope::RisesX => [-SINGLE, SINGLE_UP, 0],
        Slope::FallsZ => [0, SINGLE_UP, SINGLE],
    }
}

/// What a slope adds to the velocity of an object on it each step: an eighth of the unit
/// vector down the slope. Flat ground adds nothing.
#[must_use]
pub fn push(slope: Slope) -> [i32; 3] {
    downhill(slope).map(|part| float_term(part, PUSH))
}

/// The velocity an object leaves the ground with when it lands on a `slope` that gives back
/// `give_back` of its speed, in 16.16.
///
/// On flat ground the y velocity is turned round and scaled by the share. On a slope the
/// velocity is split by the ground's normal: the part into the ground comes back out along
/// the normal at the share of its speed, and the part across the normal is added to it.
#[must_use]
pub fn landed(velocity: [i32; 3], slope: Slope, give_back: i32, trig: &TrigTable) -> [i32; 3] {
    if slope == Slope::Flat {
        let [x, y, z] = velocity;
        return [x, float_term(y, give_back).wrapping_neg(), z];
    }
    let normal = normal(slope);
    let (back, speed) = unit(velocity.map(i32::wrapping_neg));
    let across = cross(cross(back, normal), normal);
    let angle = angle_of(normal, back, trig);
    let (into, along) = if angle == 0 {
        (speed.wrapping_neg(), 0)
    } else {
        let entry = usize::from(angle) % TURN;
        (
            float_term(trig.cos(entry).0, speed).wrapping_neg(),
            float_term(trig.sin(entry).0, speed),
        )
    };
    let out = float_term_by_single(into, give_back.wrapping_neg());
    [0, 1, 2].map(|axis| float_term(normal[axis], out).wrapping_add(float_term(across[axis], along)))
}

#[cfg(test)]
mod tests {
    use tt_formats::Parse as _;
    use tt_formats::testutil::trig_item;

    use super::*;

    #[test]
    fn a_slope_pushes_an_eighth_of_its_way_down() {
        assert_eq!(push(Slope::Flat), [0; 3]);
        assert_eq!(push(Slope::FallsXFallsZ), [5_405, -2_979, 5_405]);
        assert_eq!(push(Slope::RisesXFallsZ), [-5_405, -2_979, 5_405]);
        assert_eq!(push(Slope::FallsX), [7_914, -2_181, 0]);
        assert_eq!(push(Slope::RisesZ), [0, -2_181, -7_914]);
    }

    #[test]
    fn each_slopes_push_runs_along_the_ground_and_downwards() {
        for slope in Slope::ALL {
            let (down, up) = (downhill(slope), normal(slope));
            let dot: i64 = down
                .iter()
                .zip(up)
                .map(|(a, b)| i64::from(*a) * i64::from(b))
                .sum();
            assert!(
                dot.abs() < i64::from(Fixed::ONE.0) * 4,
                "{slope:?} is square to its normal"
            );
            let (x_rise, z_rise) = slope.rise();
            assert_eq!([down[0].signum(), down[2].signum()], [-x_rise, -z_rise]);
            assert_eq!([up[0].signum(), up[2].signum()], [-x_rise, -z_rise]);
        }
    }

    #[test]
    fn a_landing_on_flat_ground_turns_the_fall_round() {
        let trig = TrigTable::parse(&trig_item()).unwrap();
        let half = Fixed::ONE.0 / 2;
        assert_eq!(
            landed([300, -10_000, -700], Slope::Flat, half, &trig),
            [300, 5_000, -700]
        );
        assert_eq!(
            landed([0, 4_000, 0], Slope::Flat, Fixed::ONE.0, &trig),
            [0, -4_000, 0]
        );
        assert_eq!(landed([5, -4_000, 5], Slope::Flat, 0, &trig), [5, 0, 5]);
    }
}
