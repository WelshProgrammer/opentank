//! What the common mover does to an object's velocity before it moves it.

use tt_formats::Fixed;
use tt_map::Slope;
use tt_maths::{float_ratio, float_term, float_term_by_single, length, root};

use crate::hit::ground;
use crate::object::Flags;

/// What an object off the ground, or a part off the one under it, loses from its y velocity
/// each step.
pub(super) const GRAVITY: i32 = 8_192;

/// The share of its velocity the air takes from an object off the ground each step.
const AIR_DRAG: i32 = 1_638;

/// The drag of an object in no liquid, which is the air's.
pub(super) const NO_LIQUID_DRAG: i32 = AIR_DRAG;

/// The shift that takes a quarter of how far a floating object has sunk.
const FLOAT_SHIFT: u32 = 2;

/// The fastest a [`Flags::STOPS_WHEN_SLOW`] object can go and still be stopped: a tenth of
/// a map point a step.
const SLOW: i32 = 6_553;

/// What the common mover reads of an object besides its velocity.
#[derive(Debug, Clone, Copy)]
pub(super) struct Settling {
    pub(super) flags: Flags,
    /// Whether the object is off the ground.
    pub(super) aloft: bool,
    /// The slope of the ground at the object's x and z.
    pub(super) slope: Slope,
    /// The share of a velocity the surface at the object's x and z takes.
    pub(super) ground_drag: i32,
    /// The reach a [`Flags::LIMITED`] object's speed is held to.
    pub(super) reach: i32,
    /// For an object in a liquid, the share of a velocity that liquid takes.
    pub(super) liquid_drag: Option<i32>,
    /// How far the bottom of an object that floats is below the level of the liquid it is
    /// in.
    pub(super) sunk: Option<i32>,
}

impl Settling {
    /// The drag the settling of a velocity picks: the liquid's for an object in one, unless
    /// it is on the ground and [`Flags::NO_SLOPE_PUSH`], and otherwise the air's off the
    /// ground and the surface's on it.
    fn drag(&self) -> i32 {
        let on_ground_only = !self.aloft && self.flags.contains(Flags::NO_SLOPE_PUSH);
        match self.liquid_drag {
            Some(liquid) if !on_ground_only => liquid,
            _ if self.aloft => AIR_DRAG,
            _ => self.ground_drag,
        }
    }
}

/// The velocity an object goes on with.
///
/// Unless it is [`Flags::NO_GRAVITY`], an object off the ground falls and one on it is
/// pushed down the slope, if it is not [`Flags::NO_SLOPE_PUSH`]. A [`Flags::DRAGGED`]
/// object is dragged by the air off the ground and by the surface on it, the drag growing
/// with the square root of the speed unless it is `NO_SLOPE_PUSH`. In a liquid the drag is
/// the liquid's, and an object that floats gains a quarter of how far it has sunk on its y
/// velocity. A [`Flags::LIMITED`] object's speed is held to its reach, and a
/// [`Flags::STOPS_WHEN_SLOW`] object stops at a speed of [`SLOW`] or less. Tumbling is not
/// here.
pub(super) fn settled(velocity: [i32; 3], object: &Settling) -> [i32; 3] {
    let Settling { flags, aloft, .. } = *object;
    let mut velocity = velocity;
    if !flags.contains(Flags::NO_GRAVITY) {
        if aloft {
            velocity[1] = velocity[1].wrapping_sub(GRAVITY);
        } else if !flags.contains(Flags::NO_SLOPE_PUSH) {
            let push = ground::push(object.slope);
            velocity = [0, 1, 2].map(|axis| velocity[axis].wrapping_add(push[axis]));
        }
    }
    if flags.contains(Flags::DRAGGED) {
        let mut drag = object.drag();
        if !flags.contains(Flags::NO_SLOPE_PUSH) {
            drag = float_term(drag, root(i64::from(length(velocity))));
        }
        velocity = velocity.map(|part| float_term_by_single(part, Fixed::ONE.0.wrapping_sub(drag)));
    }
    if let Some(sunk) = object.sunk {
        velocity[1] = velocity[1].wrapping_add(sunk >> FLOAT_SHIFT);
    }
    let speed = length(velocity);
    if flags.contains(Flags::LIMITED) && speed > object.reach {
        let share = float_ratio(object.reach, speed);
        velocity = velocity.map(|part| float_term_by_single(part, share));
    }
    if flags.contains(Flags::STOPS_WHEN_SLOW) && (1..=SLOW).contains(&speed) {
        velocity = [0; 3];
    }
    velocity
}

#[cfg(test)]
mod tests {
    use super::*;

    fn object(flags: Flags, aloft: bool) -> Settling {
        Settling {
            flags,
            aloft,
            slope: Slope::Flat,
            ground_drag: 0,
            reach: Fixed::ONE.0,
            liquid_drag: None,
            sunk: None,
        }
    }

    #[test]
    fn an_object_in_the_air_falls_unless_bit_21_is_set() {
        let going = [Fixed::ONE.0, 0, -2 * Fixed::ONE.0];
        assert_eq!(settled(going, &object(Flags::empty(), false)), going);
        assert_eq!(
            settled(going, &object(Flags::empty(), true)),
            [Fixed::ONE.0, -GRAVITY, -2 * Fixed::ONE.0]
        );
        assert_eq!(settled(going, &object(Flags::NO_GRAVITY, true)), going);
    }

    #[test]
    fn an_object_on_a_slope_is_pushed_down_it_unless_bit_8_or_21_is_set() {
        let on_slope = |flags: Flags, aloft: bool| Settling {
            slope: Slope::FallsX,
            ..object(flags, aloft)
        };
        assert_eq!(
            settled([100, 0, 0], &on_slope(Flags::empty(), false)),
            [8_014, -2_181, 0]
        );
        assert_eq!(
            settled([100, 0, 0], &on_slope(Flags::NO_SLOPE_PUSH, false)),
            [100, 0, 0]
        );
        assert_eq!(
            settled([100, 0, 0], &on_slope(Flags::NO_GRAVITY, false)),
            [100, 0, 0]
        );
        assert_eq!(
            settled([100, 0, 0], &on_slope(Flags::empty(), true)),
            [100, -GRAVITY, 0],
            "in the air it falls and takes no push"
        );
    }

    #[test]
    fn the_drag_is_the_airs_or_the_grounds_and_grows_with_the_root_of_the_speed() {
        let dragged = |flags: Flags, aloft: bool| Settling {
            ground_drag: Fixed::ONE.0 / 4,
            ..object(flags | Flags::DRAGGED | Flags::NO_GRAVITY, aloft)
        };
        let going = [4 * Fixed::ONE.0, 0, 0];
        assert_eq!(
            settled(going, &dragged(Flags::NO_SLOPE_PUSH, true)),
            [4 * (Fixed::ONE.0 - AIR_DRAG), 0, 0]
        );
        assert_eq!(
            settled(going, &dragged(Flags::NO_SLOPE_PUSH, false)),
            [3 * Fixed::ONE.0, 0, 0]
        );
        assert_eq!(
            settled(going, &dragged(Flags::empty(), false)),
            [2 * Fixed::ONE.0, 0, 0],
            "the root of a speed of 4 doubles a drag of a quarter"
        );
        assert_eq!(
            settled([Fixed::ONE.0 / 4, 0, 0], &dragged(Flags::empty(), false)),
            [Fixed::ONE.0 / 4 - Fixed::ONE.0 / 32, 0, 0],
            "and the root of a quarter halves it"
        );
        assert_eq!(
            settled(going, &object(Flags::NO_GRAVITY, false)),
            going,
            "without bit 15 nothing drags"
        );
    }

    #[test]
    fn bit_6_holds_the_speed_to_the_reach() {
        let held = object(Flags::LIMITED, false);
        assert_eq!(settled([0, 0, 4 * Fixed::ONE.0], &held), [0, 0, Fixed::ONE.0]);
        assert_eq!(
            settled([0, 0, -Fixed::ONE.0 / 2], &held),
            [0, 0, -Fixed::ONE.0 / 2]
        );
        assert_eq!(
            settled([0, 0, 4 * Fixed::ONE.0], &object(Flags::empty(), false)),
            [0, 0, 4 * Fixed::ONE.0]
        );
    }

    #[test]
    fn a_slow_object_with_bit_30_set_is_stopped() {
        let stops = object(Flags::STOPS_WHEN_SLOW, false);
        let goes = object(Flags::empty(), false);
        assert_eq!(settled([0, 0, 6_400], &stops), [0; 3]);
        assert_eq!(settled([0, 0, 6_400], &goes), [0, 0, 6_400]);
        assert_eq!(settled([0, 0, 6_656], &stops), [0, 0, 6_656]);
    }

    /// A part as its maker leaves it, at rest on a slope whose surface takes `drag`.
    fn part_at_rest(slope: Slope, drag: i32) -> Settling {
        Settling {
            slope,
            ground_drag: drag,
            ..object(Flags::DRAGGED | Flags::STOPS_WHEN_SLOW, false)
        }
    }

    #[test]
    fn a_part_at_rest_on_a_slope_slides_unless_the_surface_drags_it_under_a_tenth() {
        let two_fifths = 2 * Fixed::ONE.0 / 5;
        let nine_tenths = 9 * Fixed::ONE.0 / 10;
        assert_eq!(
            settled([0; 3], &part_at_rest(Slope::FallsX, two_fifths)),
            [6_801, -1_874, 0]
        );
        assert_eq!(
            settled([0; 3], &part_at_rest(Slope::FallsXFallsZ, two_fifths)),
            [4_645, -2_560, 4_645]
        );
        assert_eq!(settled([0; 3], &part_at_rest(Slope::FallsX, nine_tenths)), [0; 3]);
        assert_eq!(
            settled([0; 3], &part_at_rest(Slope::FallsXFallsZ, nine_tenths)),
            [0; 3]
        );
    }

    #[test]
    fn a_slide_keeps_the_y_part_of_the_push_on_the_slope_and_past_its_foot() {
        let slides = |drag: i32, ground: [Slope; 5]| {
            ground.iter().fold([0; 3], |velocity, &slope| {
                settled(velocity, &part_at_rest(slope, drag))
            })
        };
        assert_eq!(
            slides(3 * Fixed::ONE.0 / 10, [Slope::FallsX; 5]),
            [22_676, -6_249, 0],
            "five steps down one slope"
        );
        let [down, flat] = [Slope::FallsX, Slope::Flat];
        assert_eq!(
            slides(2 * Fixed::ONE.0 / 5, [down, down, down, flat, flat]),
            [10_201, -2_810, 0],
            "three steps take it 34,106 from a square's centre, onto the flat square below"
        );
    }

    #[test]
    fn a_liquid_drags_in_place_of_the_air_and_of_the_ground_unless_bit_8_is_set() {
        let wet = |flags: Flags, aloft: bool| Settling {
            ground_drag: Fixed::ONE.0 / 4,
            liquid_drag: Some(Fixed::ONE.0 / 2),
            ..object(
                flags | Flags::DRAGGED | Flags::NO_GRAVITY | Flags::NO_SLOPE_PUSH,
                aloft,
            )
        };
        let going = [4 * Fixed::ONE.0, 0, 0];
        assert_eq!(
            settled(going, &wet(Flags::empty(), true)),
            [2 * Fixed::ONE.0, 0, 0]
        );
        assert_eq!(
            settled(going, &wet(Flags::empty(), false)),
            [3 * Fixed::ONE.0, 0, 0],
            "on the ground with bit 8 set the surface drags"
        );
        let without_bit_8 = Settling {
            flags: Flags::DRAGGED | Flags::NO_GRAVITY,
            ..wet(Flags::empty(), false)
        };
        assert_eq!(
            settled([Fixed::ONE.0, 0, 0], &without_bit_8),
            [Fixed::ONE.0 / 2, 0, 0],
            "and with it clear the liquid does"
        );
    }

    #[test]
    fn a_floating_object_gains_a_quarter_of_how_far_it_has_sunk() {
        let floating = Settling {
            sunk: Some(1_001),
            ..object(Flags::empty(), true)
        };
        assert_eq!(settled([0; 3], &floating), [0, 250 - GRAVITY, 0]);
        let held = Settling {
            reach: 100,
            sunk: Some(4 * Fixed::ONE.0),
            ..object(Flags::LIMITED | Flags::NO_GRAVITY, false)
        };
        assert_eq!(
            settled([0; 3], &held),
            [0, 100, 0],
            "the lift comes before the speed limit"
        );
    }
}
