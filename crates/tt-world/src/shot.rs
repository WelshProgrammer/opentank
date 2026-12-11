//! A shot: its record, what its projectile number sets on it, and the two ways one is
//! thrown, the lob and the straight shot.

use tt_formats::Fixed;
use tt_formats::objects::{Projectile, ProjectileNumber};
use tt_formats::player::Player;
use tt_maths::{Matrix, float_ratio, float_term, unit};

use crate::effect::EffectNumber;
use crate::object::{Bounds, ObjectNumber};
use crate::weapon::Target;

mod facts;

pub use facts::{Facts, Landing, Make, Scorch, Setup};

/// A pattern of the 19 projectiles that keep their numbers for names: no object type and
/// nothing that makes them.
macro_rules! numbered {
    () => {
        tt_formats::objects::Projectile::Projectile0
            | tt_formats::objects::Projectile::Projectile5
            | tt_formats::objects::Projectile::Projectile6
            | tt_formats::objects::Projectile::Projectile10
            | tt_formats::objects::Projectile::Projectile12
            | tt_formats::objects::Projectile::Projectile18
            | tt_formats::objects::Projectile::Projectile19
            | tt_formats::objects::Projectile::Projectile20
            | tt_formats::objects::Projectile::Projectile21
            | tt_formats::objects::Projectile::Projectile24
            | tt_formats::objects::Projectile::Projectile26
            | tt_formats::objects::Projectile::Projectile32
            | tt_formats::objects::Projectile::Projectile35
            | tt_formats::objects::Projectile::Projectile39
            | tt_formats::objects::Projectile::Projectile42
            | tt_formats::objects::Projectile::Projectile43
            | tt_formats::objects::Projectile::Projectile44
            | tt_formats::objects::Projectile::Projectile48
            | tt_formats::objects::Projectile::Projectile54
    };
}
pub(crate) use numbered;

/// The record of a shot.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub struct Shot {
    /// The projectile number.
    pub number: ProjectileNumber,
    /// What its damage is multiplied by, in 16.16.
    pub multiplier: i32,
    /// The object that threw it.
    pub thrower: Option<ObjectNumber>,
    /// The steps left to live, counted down while [`Shot::timed`] is set.
    pub steps_left: u16,
    /// [`Shot::steps_left`] counts down.
    pub timed: bool,
    /// A byte each projectile reads its own way: [`Shot::hits_left`], [`Shot::splits`] and
    /// [`Shot::owner`].
    pub extra: u8,
    /// The target of a [`Projectile::HomingRocks`], [`Projectile::HunterKiller`] or
    /// [`Projectile::Roton`] shot, from the weapon that fired it. In the original it shares
    /// its first byte with [`Shot::extra`].
    pub target: Target,
    /// A [`Projectile::HiddenMine`] or [`Projectile::Bomb`] has hung from a crane's carrier,
    /// and ends on the next thing it meets.
    pub hung: bool,
    /// What a [`Projectile::HunterKiller`] keeps.
    pub hunter_killer: HunterKiller,
    /// The part a [`Projectile::RubberDartGun`] shot stuck to, with the part's box as it was
    /// then.
    pub stuck: Option<(ObjectNumber, Bounds)>,
    /// The two effects that follow a [`Projectile::Bomb`].
    pub followers: [Option<EffectNumber>; 2],
}

impl Shot {
    /// [`Projectile::Projectile10`]: the hits it takes before its life count starts.
    #[must_use]
    pub fn hits_left(&self) -> u8 {
        self.extra
    }

    /// [`Projectile::IncendiaryCannon`]: whether it breaks into eight
    /// [`Projectile::IncendiaryFragment`] shots at its end. The weapon puts 8 there.
    #[must_use]
    pub fn splits(&self) -> bool {
        self.extra != 0
    }

    /// [`Projectile::HiddenMine`] and [`Projectile::VortexCannon`]: the owner, whose tanks
    /// are spared. The Vortex Cannon's shot never has one written, so it is 0.
    #[must_use]
    pub fn owner(&self) -> Player {
        Player::new(self.extra)
    }

    /// A new shot of projectile `number` with no thrower: zeros, but for a multiplier of 1.
    #[must_use]
    pub fn new(number: ProjectileNumber) -> Self {
        Self {
            number,
            multiplier: Fixed::ONE.0,
            thrower: None,
            steps_left: 0,
            timed: false,
            extra: 0,
            target: Target::default(),
            hung: false,
            hunter_killer: HunterKiller::default(),
            stuck: None,
            followers: [None; 2],
        }
    }

    /// The projectile the record's number names.
    #[must_use]
    pub fn projectile(&self) -> Projectile {
        self.number.into()
    }
}

/// What a [`Projectile::HunterKiller`] keeps besides its target. It circles the target and
/// shoots at it, then flies back to its thrower.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, serde::Serialize, serde::Deserialize)]
pub struct HunterKiller {
    /// The shots it has left, 10 from its maker.
    pub shots_left: u8,
    /// The steps before it may shoot again.
    pub pause: u8,
    /// It came within a map point of its thrower, and ends with nothing to show.
    pub came_home: bool,
    /// The steps of flight it has left, 160 from the weapon.
    pub flight: u16,
}

/// The three points one strip of a bolt is drawn along.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Stretch(pub [[i32; 3]; 3]);

/// The weight every projectile number gives: 655, about a hundredth.
pub const WEIGHT: Fixed = Fixed(655);

/// How many projectiles there can be at once.
pub const MOST: usize = 256;

/// Where a throw leaves a projectile.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Thrown {
    /// Its position.
    pub position: [i32; 3],
    /// Its velocity.
    pub velocity: [i32; 3],
    /// The steps it lives.
    pub flight: u16,
}

/// What a lobbed projectile's y speed loses each step, as the lob reckons it.
const HALF_FALL: i32 = 4_096;

/// What the lob and the straight shot add to the steps of a flight before they cut the
/// fraction off: 3.5 and 1.5.
const LOB_MARGIN: i32 = 229_376;
const STRAIGHT_MARGIN: i32 = 98_304;

/// The range the straight shot takes for a thrower that is no tank part: 16 map points.
pub const OTHER_RANGE: Fixed = Fixed(16 * Fixed::ONE.0);

/// The steps of a flight of `k` steps in 16.16 with `margin` added, cut to a whole number.
fn steps(k: i32, margin: i32) -> u16 {
    let whole = k.wrapping_add(margin) / Fixed::ONE.0;
    u16::try_from(whole.rem_euclid(Fixed::ONE.0)).unwrap_or_default()
}

/// Where a throw starts: `offset`, a point in the thrower's own frame, in world space. With
/// no offset it is `reach` along the thrower's forward axis.
#[must_use]
pub fn start(world: &Matrix, offset: Option<[i32; 3]>, reach: i32) -> [i32; 3] {
    let offset = offset.unwrap_or([0, 0, reach]);
    world.rows().map(|[a, b, c, at]| {
        let turned = [a, b, c].into_iter().zip(offset).map(|(m, o)| float_term(m, o));
        turned.fold(at, i32::wrapping_add)
    })
}

/// The lob from `start` at `target` for a shot that moves at most `step_limit` a step.
///
/// The projectile flies along the ground at the smaller of the distance and the limit, and
/// its y speed is the one that brings it to the target's height when the flight ends if
/// it loses 8,192 a step. It lives for the flight's steps plus 3.5, cut to a whole number,
/// and for 1 step when it does not move.
#[must_use]
pub fn lob(start: [i32; 3], target: [i32; 3], step_limit: Fixed) -> Thrown {
    let across = [
        target[0].wrapping_sub(start[0]),
        0,
        target[2].wrapping_sub(start[2]),
    ];
    let rise = target[1].wrapping_sub(start[1]);
    let (unit, distance) = unit(across);
    let speed = distance.min(step_limit.0);
    if speed == 0 {
        return Thrown {
            position: start,
            velocity: [0; 3],
            flight: 1,
        };
    }
    let k = float_ratio(distance, speed);
    let fall = float_term(HALF_FALL, float_term(k, k));
    let climb = float_ratio(float_term(fall.wrapping_add(rise), speed), distance);
    let [x, _, z] = unit.map(|part| float_term(part, speed));
    Thrown {
        position: start,
        velocity: [x, climb, z],
        flight: steps(k, LOB_MARGIN),
    }
}

/// The straight shot from `start` at `target` for a shot that moves at most `step_limit` a
/// step, thrown by something whose longest range is `range`, with `lowest_z` the lowest z
/// of the shot's box.
///
/// The projectile starts behind `start` by the lowest z of its box along the line to the
/// target, less one step of its velocity, so that its first move brings it there. It lives
/// for the steps the range takes plus 1.5, cut to a whole number, and for 1 step when it
/// does not move.
#[must_use]
pub fn straight(start: [i32; 3], target: [i32; 3], step_limit: Fixed, range: Fixed, lowest_z: i32) -> Thrown {
    let line = [0, 1, 2].map(|axis| target[axis].wrapping_sub(start[axis]));
    let (unit, distance) = unit(line);
    let speed = distance.min(step_limit.0);
    let behind = [0, 1, 2].map(|axis| start[axis].wrapping_sub(float_term(lowest_z, unit[axis])));
    let flight = if speed == 0 {
        1
    } else {
        steps(float_ratio(range.0, speed), STRAIGHT_MARGIN)
    };
    let velocity = if distance == 0 {
        [0; 3]
    } else {
        let scale = float_ratio(speed, distance);
        line.map(|part| float_term(part, scale))
    };
    Thrown {
        position: [0, 1, 2].map(|axis| behind[axis].wrapping_sub(velocity[axis])),
        velocity,
        flight,
    }
}

#[cfg(test)]
mod tests;
