//! How a tank moves: its speed, its turn, the limit on its thrust, the movers of the three
//! kinds of wheels and the motion of a tank with no part under it.

#[cfg(test)]
mod tests;

use tt_formats::Fixed;
use tt_formats::objects::WheelFlags;
use tt_formats::trig::TrigTable;
use tt_map::Slope;
use tt_maths::{
    NO_ANGLE, TurnUnits as _, angle_between, float_term, float_term_by_single, length_2d, root, rounded,
    whole_degrees,
};

use crate::hit::ground;

/// What gravity adds to the y velocity of a tank off the ground each step, and what a slope
/// pulls a tank back by at its steepest.
const GRAVITY: i32 = -8_192;

/// The drag on a tank off the ground.
const AIR_DRAG: i32 = 1_638;

/// The sine table's entry for the steepest slope a tank's thrust can hold, about 20
/// degrees.
const STEEPEST: usize = 227;

/// How far above the surface the bottom of a hovering tank's box makes for: three quarters
/// of a map point.
const HOVER_HEIGHT: i32 = 49_152;

/// The most thrust a tank of `weight` can make: none when its power is below
/// the load of its weapons, and otherwise what holds it on a slope of about 20 degrees.
#[must_use]
pub fn limit(power: u8, load: u8, weight: i32, trig: &TrigTable) -> i32 {
    if power < load {
        return 0;
    }
    let pull = float_term(GRAVITY, trig.sin(STEEPEST).0);
    float_term(float_term(pull, pull), weight) / 2
}

/// How far a tank at `y_angle` has to turn to the heading `wanted`, in whole degrees from
/// −360 to 360 (the first step of [`turned`]), before it is taken the short way round.
/// More than 5 either way may throw up dust.
#[must_use]
pub fn turn_to_go(wanted: u16, y_angle: i16) -> i32 {
    whole_degrees(wanted) - whole_degrees(y_angle.cast_unsigned())
}

/// The y angle a tank at `y_angle` has after one step of turning towards the heading
/// `wanted`: at most 30 degrees nearer, the short way round. A turn towards a lower angle
/// adds 4,096 less the step, less 1, so it goes one unit further than a turn the other way.
#[must_use]
pub fn turned(wanted: u16, y_angle: i16) -> i16 {
    const MOST: i32 = 30;
    let mut by = turn_to_go(wanted, y_angle);
    if by > 180 {
        by -= 360;
    } else if by < -180 {
        by += 360;
    }
    let by = by.clamp(-MOST, MOST);
    let step = (by * i32::TURN / 360).rem_euclid(i32::TURN) - i32::from(by < 0);
    #[expect(clippy::cast_possible_truncation, reason = "the step is under 4,096")]
    y_angle.wrapping_add(step as i16)
}

/// The weight of an engine by its number, which a tank's speed is slowed by. `None` past
/// engine 13.
#[must_use]
pub fn engine_weight(engine: u8) -> Option<i32> {
    const BY_SPEED: [i32; 3] = [57_344, 99_322, 114_688];
    const LATE: i32 = 88_997;
    match engine {
        0..=11 => Some(BY_SPEED[usize::from(engine % 3)]),
        12 | 13 => Some(LATE),
        _ => None,
    }
}

/// What a tank's speed is worked out from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Build {
    /// The wheels' speed.
    pub wheel_speed: i32,
    /// The first part's [`PartMarks::factor`](crate::PartMarks::factor).
    pub wheel_factor: i32,
    /// The wheels' multiplier for the band under the first part.
    pub band_multiplier: i32,
    /// The weights of the tank's engines, summed.
    pub engine_weight: i32,
    /// The number of the tank's weapons.
    pub weapons: u8,
    /// The tank's power.
    pub power: u8,
}

tt_formats::raw_enum! {
    /// A tank's speed setting: the share of its full speed it drives at.
    pub enum Throttle(u8) as "speed setting" {
        /// None.
        Stop = 0,
        /// A quarter.
        Quarter = 1,
        /// 0.4.
        TwoFifths = 2,
        /// A half.
        Half = 3,
        /// Three quarters.
        ThreeQuarters = 4,
        /// Full.
        Full = 5,
    }
}

/// A tank's speed at `setting`, the raw value of a [`Throttle`]. A setting past 5 gives 0.
#[must_use]
pub fn speed(setting: u8, build: Build) -> i32 {
    const SETTINGS: [i32; 6] = [0, 16_384, 26_214, 32_768, 49_152, 65_536];
    const POWER_UNIT: i64 = 1 << 17;
    let Some(setting) = SETTINGS.get(usize::from(setting)) else {
        return 0;
    };
    let on_wheels = float_term(float_term(build.wheel_speed, *setting), build.wheel_factor);
    let on_band = float_term(build.band_multiplier, on_wheels);
    let load = i64::from(build.engine_weight) + (i64::from(build.weapons) + 2) * i64::from(Fixed::ONE.0);
    let power = i64::from(build.power) * POWER_UNIT;
    #[expect(clippy::cast_precision_loss, reason = "the quotient goes through a float")]
    let share = rounded(power as f64 / load as f64 * f64::from(Fixed::ONE.0));
    float_term(root(i64::from(share)), on_band)
}

/// Where a tank is: in the air or not, and in a liquid or not.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Footing {
    /// The tank is off the ground.
    pub aloft: bool,
    /// The drag of the liquid the tank is in, when it is in one.
    pub drag: Option<i32>,
}

/// What a mover reads of a tank.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Moving {
    /// The velocity.
    pub velocity: [i32; 3],
    /// The tank's forward axis: the third column of its world matrix.
    pub forward: [i32; 3],
    /// The tank's weight.
    pub weight: i32,
    /// Where the tank is.
    pub footing: Footing,
    /// The tank is [`DriveFlags::HALTED`](super::DriveFlags::HALTED) and is to stand still.
    pub stopped: bool,
    /// The thrust of the step before.
    pub thrust: i32,
    /// The speed wanted.
    pub wanted: i32,
    /// The most thrust the tank can make.
    pub limit: i32,
}

/// Which mover a tank with wheels under it has.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Mover {
    /// For wheels that run on the ground.
    Usual,
    /// For amphibious wheels: a tank off the ground still gains speed while it is in a
    /// liquid.
    Amphibious,
    /// For the hover bases, wheels 14, 20 and 24.
    Hover,
}

impl Mover {
    /// The mover for a tank by the flags of its wheels.
    #[must_use]
    pub fn of(wheels: WheelFlags) -> Self {
        match (
            wheels.contains(WheelFlags::GROUNDED),
            wheels.contains(WheelFlags::AMPHIBIOUS),
        ) {
            (false, _) => Self::Hover,
            (true, false) => Self::Usual,
            (true, true) => Self::Amphibious,
        }
    }

    /// One step of the mover. Gives the new velocity, the thrust, and the speed the tank was
    /// found at along its forward axis (0 for a stopped tank), which turns the wheels while
    /// it is above 0.
    ///
    /// The thrust is half the weight times the square of the speed still wanted, held to the
    /// limit and negative for a tank faster than wanted. A slope pulls a nose-up tank back.
    /// The new velocity lies along the forward axis in x and z, with gravity added off the
    /// ground. [`Mover::Hover`] takes no pull from a slope, gains speed off the ground as on
    /// it and always has gravity added; [`hover`] then sets its y velocity.
    #[must_use]
    pub fn step_from(self, tank: Moving, trig: &TrigTable) -> ([i32; 3], i32, i32) {
        let footing = tank.footing;
        let hovers = self == Self::Hover;
        let (gravity, drag) = match (footing.aloft, footing.drag) {
            (true, drag) => (GRAVITY, drag.unwrap_or(AIR_DRAG)),
            (false, drag) => (if hovers { GRAVITY } else { 0 }, drag.unwrap_or(0)),
        };
        let mut velocity = tank.velocity;
        if drag != 0 {
            velocity = velocity.map(|part| float_term_by_single(part, Fixed::ONE.0.wrapping_sub(drag)));
        }
        let mut thrust = tank.thrust;
        if tank.stopped {
            thrust = 0;
            velocity = [0; 3];
        }
        let [m02, m12, m22] = tank.forward;
        let [vx, _, vz] = velocity;
        let speed = length_2d(vx, vz);
        let now = match angle_between([m02, 0, m22], [vx, 0, vz], trig) {
            NO_ANGLE => 0,
            0 => speed,
            angle => float_term(speed, trig.cos(usize::from(angle)).0),
        };
        let pull = if footing.aloft || hovers {
            0
        } else {
            let slope = angle_between(tank.forward, [m02, 0, m22], trig);
            let pull = float_term(GRAVITY, trig.sin(usize::from(slope)).0);
            if m12 > 0 { pull } else { -pull }
        };
        if !tank.stopped {
            let short = tank.wanted.wrapping_sub(now);
            let made = |short: i32| (float_term(float_term(short, short), tank.weight) / 2).min(tank.limit);
            match short {
                1.. => thrust = made(short),
                ..0 => thrust = -made(short.wrapping_neg()),
                0 => {}
            }
        }
        let no_gain = match self {
            Self::Usual => footing.aloft,
            Self::Amphibious => footing.aloft && footing.drag.is_none(),
            Self::Hover => false,
        };
        let worth = |thrust: i32| {
            root(i64::from(rounded(
                f64::from(thrust) / f64::from(tank.weight / 2) * f64::from(Fixed::ONE.0),
            )))
        };
        let gain = match thrust {
            _ if no_gain => 0,
            0 => 0,
            1.. => worth(thrust),
            ..0 => -worth(thrust.wrapping_neg()),
        };
        let along = pull.wrapping_add(now).wrapping_add(gain);
        let mut velocity = [
            float_term_by_single(m02, along),
            velocity[1].wrapping_add(gravity),
            float_term_by_single(m22, along),
        ];
        if tank.stopped && !footing.aloft && !hovers {
            velocity = [0; 3];
        }
        (velocity, thrust, now)
    }
}

/// The y velocity of a hovering tank whose engines are started: half the gap, rounded down,
/// between the bottom of its box (`least` below its world `y`) and three quarters of a map
/// point above the surface at height `surface`.
#[must_use]
pub fn hover(surface: i32, y: i32, least: i32) -> i32 {
    surface
        .wrapping_sub(y)
        .wrapping_sub(least)
        .wrapping_add(HOVER_HEIGHT)
        .div_euclid(2)
}

/// The velocity left to a tank with no part under it. The air's drag applies off the
/// ground, or `ground_drag` of the surface under the tank on it. Off the ground the tank
/// then falls, and on it the slope pushes it downhill.
#[must_use]
pub fn bare(velocity: [i32; 3], aloft: bool, ground_drag: i32, slope: Slope) -> [i32; 3] {
    let drag = if aloft { AIR_DRAG } else { ground_drag };
    let [x, y, z] = match drag {
        0 => velocity,
        drag => velocity.map(|part| float_term_by_single(part, Fixed::ONE.0.wrapping_sub(drag))),
    };
    if aloft {
        return [x, y.wrapping_add(GRAVITY), z];
    }
    let push = ground::push(slope);
    [
        x.wrapping_add(push[0]),
        y.wrapping_add(push[1]),
        z.wrapping_add(push[2]),
    ]
}
