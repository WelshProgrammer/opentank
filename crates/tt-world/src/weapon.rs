//! A weapon part's working state, and the angle rules of its aim and its turn.

use tt_formats::Fixed;
use tt_maths::{TurnUnits as _, float_term, whole_degrees};

use crate::object::ObjectNumber;

bitflags::bitflags! {
    /// The state of a weapon.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, serde::Serialize, serde::Deserialize)]
    pub struct WeaponBits: u32 {
        /// A burst is playing.
        const FIRING = 1 << 0;
        /// The target is in range, within the arc and not too steep.
        const READY_TO_FIRE = 1 << 1;
        /// A turn waits in [`WeaponState::turn`].
        const TURNING = 1 << 2;
        /// [`WeaponState::target`] is in use.
        const HAS_TARGET = 1 << 3;
        /// A new target waits in [`WeaponState::new_target`].
        const NEW_TARGET = 1 << 4;
        /// The weapon is to turn to the heading in [`WeaponState::aim`].
        const AIM_SET = 1 << 5;
        const _ = !0;
    }
}

/// What a weapon aims at.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum Target {
    /// A place in the world (sort 0).
    Place([Fixed; 3]),
    /// An object, by its number (sort 1).
    Object(ObjectNumber),
    /// A terrain sprite, by its number (sort 2).
    Sprite(u16),
}

impl Default for Target {
    /// A record of zeros: the place (0, 0, 0).
    fn default() -> Self {
        Self::Place([Fixed::ZERO; 3])
    }
}

/// What a weapon part keeps besides what every part has. Its speed and its weapon number are
/// kept with the part.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, serde::Serialize, serde::Deserialize)]
pub struct WeaponState {
    /// The envelope's clock, which gains the part's speed each step.
    pub clock: i32,
    /// Which of the three barrels of the
    /// [`Weapon::RippleRocket`](tt_formats::objects::Weapon::RippleRocket) fires next, 0 to
    /// 2. The start of a burst sets it to 0.
    pub barrel: u8,
    /// The weapon's state.
    pub bits: WeaponBits,
    /// A new target, taken when [`WeaponBits::NEW_TARGET`] is set.
    pub new_target: Target,
    /// The target.
    pub target: Target,
    /// The envelope's current step.
    pub step: u8,
    /// The time left in that step.
    pub time_left: u8,
    /// The turn still to make.
    pub turn: u16,
    /// The heading to aim at.
    pub aim: u16,
}

const DEGREES: i32 = 360;
const HALF_TURN_DEGREES: i32 = 180;

/// A turn in whole degrees, −179 to 180: [`whole_degrees`], less 360 when that is above
/// 180.
#[must_use]
pub fn degrees(angle: u16) -> i32 {
    let whole = whole_degrees(angle);
    if whole > HALF_TURN_DEGREES {
        whole - DEGREES
    } else {
        whole
    }
}

/// The turn a weapon has to make: the aim less the weapon's own y angle and its tank's, kept
/// within a turn.
#[must_use]
pub fn turn_to(aim: u16, own_y: i16, tank_y: i16) -> u16 {
    aim.wrapping_sub(own_y.cast_unsigned())
        .wrapping_sub(tank_y.cast_unsigned())
        & u16::ANGLE_MASK
}

/// What a weapon's y angle gains in one step of turning with `turn` still to make, a turning
/// rate of `rate` and the part's speed `speed`.
///
/// With u the turn in degrees and L the rate in degrees times the speed: while |L| is
/// below |u| the angle gains the rate when u is above 0 and loses it when u is below 0;
/// otherwise, when u is not 0, it gains the whole turn. So a weapon turns the shorter way
/// by at most its rate a step, and slower in mud.
#[must_use]
pub fn turned_by(turn: u16, rate: u16, speed: Fixed) -> u16 {
    let wanted = degrees(turn);
    let limit = float_term(speed.0, whole_degrees(rate) * Fixed::ONE.0) / Fixed::ONE.0;
    if limit.abs() < wanted.abs() {
        if wanted > 0 { rate } else { rate.wrapping_neg() }
    } else if wanted != 0 {
        turn
    } else {
        0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_angle_in_degrees_folds_about_a_half_turn() {
        assert_eq!(degrees(0), 0);
        assert_eq!(degrees(1_024), 90);
        assert_eq!(degrees(2_048), 180);
        assert_eq!(degrees(2_060), -179);
        assert_eq!(degrees(4_095), -1);
        assert_eq!(degrees(4_096 + 1_024), 90, "only the low 12 bits count");
        assert_eq!(degrees(10), 0);
        assert_eq!(degrees(11), 1, "the 180 rounds by under a 20th of a degree");
    }

    #[test]
    fn a_turn_is_the_aim_less_both_y_angles() {
        assert_eq!(turn_to(1_024, 24, 1_000), 0);
        assert_eq!(turn_to(0, 100, 0), 3_996);
        assert_eq!(turn_to(100, -100, 0), 200);
    }

    #[test]
    fn a_weapon_turns_by_its_rate_the_shorter_way_and_ends_on_the_aim() {
        let rate = 114;
        assert_eq!(whole_degrees(rate), 10);
        assert_eq!(whole_degrees(3_000), 263, "a rate or an arc is not folded");
        assert_eq!(turned_by(1_024, rate, Fixed::ONE), rate);
        assert_eq!(turned_by(4_096 - 1_024, rate, Fixed::ONE), rate.wrapping_neg());
        assert_eq!(
            turned_by(100, rate, Fixed::ONE),
            100,
            "8 degrees: the whole of it"
        );
        assert_eq!(
            turned_by(4_000, rate, Fixed::ONE),
            4_000,
            "9 degrees back: the whole of it"
        );
        assert_eq!(turned_by(3, rate, Fixed::ONE), 0, "no whole degree to turn");
        assert_eq!(
            turned_by(100, rate, Fixed(Fixed::ONE.0 / 2)),
            rate,
            "5 degrees a step in mud"
        );
    }
}
