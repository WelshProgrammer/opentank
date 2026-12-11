//! Hits between objects: whether two shapes touch, what a hit does to two velocities, and
//! the push apart.

pub mod grid;
pub mod ground;
pub mod rules;
#[cfg(test)]
mod tests;

use tt_formats::Fixed;
use tt_formats::trig::TrigTable;
use tt_maths::TurnUnits as _;
use tt_maths::{
    NO_ANGLE, angle_between, angle_of, cross, float_term, float_term_by_single, length, root, rounded, unit,
};
use tt_random::Random;

/// How much of its speed a bounce gives back: 0.81.
pub const BOUNCE: i32 = 53_083;

/// What the push apart adds to a velocity: a tenth of a map point a step, up and away.
const PUSH: i32 = 6_553;

/// How many values the push of two objects on one spot is drawn from, on each axis.
const PUSH_SPREAD: u32 = 13_107;

/// What the shape tests read of an object.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct HitShape {
    /// The world position.
    pub position: [i32; 3],
    /// The y axis of the world matrix.
    pub y_axis: [i32; 3],
    /// The reach of the sphere.
    pub reach: i32,
    /// R1, the reach across the y axis.
    pub across: i32,
    /// R2, the reach along the y axis.
    pub along: i32,
}

/// The difference of two vectors, part by part.
fn difference(to: [i32; 3], from: [i32; 3]) -> [i32; 3] {
    [0, 1, 2].map(|axis| to[axis].wrapping_sub(from[axis]))
}

/// Whether the spheres of two shapes touch: the squared distance between them, worked out
/// in 16.16 a part at a time, is no more than the square of the two reaches together.
#[must_use]
pub fn spheres_touch(a: &HitShape, b: &HitShape) -> bool {
    let apart: i64 = difference(b.position, a.position)
        .iter()
        .map(|part| i64::from(float_term(*part, *part)))
        .sum();
    let reach = a.reach.wrapping_add(b.reach);
    apart <= i64::from(float_term(reach, reach))
}

/// How far a shape reaches towards the unit vector `towards`: the radius of the ellipse with
/// R1 across the shape's y axis and R2 along it, R1 R2 / √(R1² cos² θ + R2² sin² θ), in 16.16.
/// 0 when the angle cannot be found ([`NO_ANGLE`]) or the sum under the root is 0.
#[must_use]
pub fn ellipse_reach(shape: &HitShape, towards: [i32; 3], trig: &TrigTable) -> i32 {
    let angle = angle_of(shape.y_axis, towards, trig);
    if angle == NO_ANGLE {
        return 0;
    }
    let sine = trig.sin(usize::from(angle) % tt_formats::trig::TURN).0;
    let across = float_term(shape.across, shape.across);
    let along = float_term(shape.along, shape.along);
    let sine_squared = float_term(sine, sine);
    let cosine_squared = Fixed::ONE.0.wrapping_sub(sine_squared);
    let over = float_term(across, along);
    let under = float_term(across, cosine_squared).wrapping_add(float_term(along, sine_squared));
    if under == 0 {
        return 0;
    }
    let squared = rounded(f64::from(over) / f64::from(under) * f64::from(Fixed::ONE.0));
    root(i64::from(squared))
}

/// Whether the ellipses of two shapes touch: the distance from `a` to `b` is
/// within `a`'s reach towards `b`, or within that and `b`'s reach back.
#[must_use]
pub fn ellipses_touch(a: &HitShape, b: &HitShape, trig: &TrigTable) -> bool {
    let (towards, apart) = unit(difference(b.position, a.position));
    let first = ellipse_reach(a, towards, trig);
    if apart <= first {
        return true;
    }
    let back = towards.map(i32::wrapping_neg);
    apart <= first.wrapping_add(ellipse_reach(b, back, trig))
}

/// Whether two boxes overlap on every axis, touching counting as overlap.
#[must_use]
pub fn boxes_overlap(a: ([i32; 3], [i32; 3]), b: ([i32; 3], [i32; 3])) -> bool {
    (0..3).all(|axis| a.0[axis] <= b.1[axis] && a.1[axis] >= b.0[axis])
}

/// A collision in one dimension: what the speeds of two weights, each given as (weight,
/// speed), become when `bounce` of 65,536 is given back.
///
/// With V the speed of the two weights' common centre, each speed becomes
/// (`bounce` + 1) × V less `bounce` times itself, with `bounce` in 16.16. Two weights of 0
/// share nothing.
#[must_use]
pub fn collide(first: (i32, i32), second: (i32, i32), bounce: i32) -> (i32, i32) {
    let moving = i64::from(float_term(first.0, first.1)) + i64::from(float_term(second.0, second.1));
    let weight = i64::from(first.0) + i64::from(second.0);
    #[expect(clippy::cast_precision_loss, reason = "the quotient goes through a float")]
    let shared = if weight == 0 {
        0
    } else {
        rounded(moving as f64 / weight as f64 * f64::from(Fixed::ONE.0))
    };
    let both = float_term(bounce.wrapping_add(Fixed::ONE.0), shared);
    let after = |speed: i32| both.wrapping_sub(float_term_by_single(speed, bounce));
    (after(first.1), after(second.1))
}

/// What `velocity` becomes for an object of `weight` stopped against the map's edge,
/// whose wall has `normal` along each axis: 1 where the low side was crossed,
/// −1 where the high side was, 0 otherwise.
///
/// The velocity is split along the wall's normal and across it. The part along the normal
/// collides ([`collide()`]) with a weight of 1,000 at rest and nothing given back, and the
/// part across is kept. With the normal on more than
/// one axis, it is made a unit vector first. A velocity against no wall is kept.
#[must_use]
pub fn against_wall(velocity: [i32; 3], normal: [i32; 3], weight: i32, trig: &TrigTable) -> [i32; 3] {
    const WALL_WEIGHT: i32 = 65_536_000;
    let axes = normal.iter().filter(|part| **part != 0).count();
    if axes == 0 {
        return velocity;
    }
    let normal = normal.map(|part| part.wrapping_mul(Fixed::ONE.0));
    let normal = if axes > 1 { unit(normal).0 } else { normal };
    let back = velocity.map(i32::wrapping_neg);
    let across = cross(cross(back, normal), normal);
    let angle = usize::from(angle_between(normal, back, trig) & u16::ANGLE_MASK);
    #[expect(
        clippy::cast_precision_loss,
        reason = "the length is rounded to single precision"
    )]
    let length = f64::from(length(back) as f32);
    let speed = |table: i32| rounded(f64::from(table) * length / f64::from(Fixed::ONE.0));
    let along = speed(trig.cos(angle).0).wrapping_neg();
    let sideways = speed(trig.sin(angle).0);
    let (along, _) = collide((weight, along), (WALL_WEIGHT, 0), 0);
    let tangent = unit(across).0;
    [0, 1, 2].map(|axis| float_term(normal[axis], along).wrapping_add(float_term(tangent[axis], sideways)))
}

/// What the bounce reads of an object.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Body {
    /// The world position.
    pub position: [i32; 3],
    /// The velocity.
    pub velocity: [i32; 3],
    /// The weight.
    pub weight: i32,
    /// Whether the object is [`Flags::ANCHORED`](crate::Flags::ANCHORED). Against an object
    /// that is not, this one weighs 256 times the other.
    pub heavy: bool,
}

/// What a bounce leaves.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Bounced {
    /// The new velocities of the two objects.
    pub velocities: [[i32; 3]; 2],
    /// How hard they met: the two speeds along the line between them, added, with no sign.
    pub impact: i32,
}

/// A velocity as its speed along `towards`, its speed across it and the direction across.
fn split(velocity: [i32; 3], towards: [i32; 3], trig: &TrigTable) -> (i32, i32, [i32; 3]) {
    let (heading, speed) = unit(velocity);
    let angle = if speed == 0 {
        0
    } else {
        angle_of(towards, heading, trig)
    };
    if angle == 0 {
        return (speed, 0, [0; 3]);
    }
    let entry = usize::from(angle) % tt_formats::trig::TURN;
    let side = cross(towards, cross(heading, towards));
    (
        float_term(trig.cos(entry).0, speed),
        float_term(trig.sin(entry).0, speed),
        side,
    )
}

/// The bounce of two objects that have hit.
///
/// Each velocity is split along the line from `a` to `b` and across it. The parts along
/// the line collide in one dimension with 0.81 given back, and each velocity is put
/// together again from its new part along the line and its old part across.
#[must_use]
pub fn bounce(a: Body, b: Body, trig: &TrigTable) -> Bounced {
    const HEAVY_SHIFT: u32 = 8;
    let (towards, _) = unit(difference(b.position, a.position));
    let (along_a, across_a, side_a) = split(a.velocity, towards, trig);
    let (along_b, across_b, side_b) = split(b.velocity, towards, trig);
    let (weight_a, weight_b) = match (a.heavy, b.heavy) {
        (true, false) => (b.weight.wrapping_shl(HEAVY_SHIFT), b.weight),
        (false, true) => (a.weight, a.weight.wrapping_shl(HEAVY_SHIFT)),
        _ => (a.weight, b.weight),
    };
    let impact = along_a.wrapping_add(along_b).wrapping_abs();
    let (along_a, along_b) = collide((weight_a, along_a), (weight_b, along_b), BOUNCE);
    let rebuilt = |along: i32, across: i32, side: [i32; 3]| {
        [0, 1, 2].map(|axis| float_term(towards[axis], along).wrapping_add(float_term(side[axis], across)))
    };
    Bounced {
        velocities: [
            rebuilt(along_a, across_a, side_a),
            rebuilt(along_b, across_b, side_b),
        ],
        impact,
    }
}

/// The velocity of an object at `position` after it is pushed apart from one at `from`: a
/// tenth of a map point a step more upwards, and as much again away from the other in x and
/// z. Two objects on one spot are pushed a random amount from −6,553 to 6,553 in each of x
/// and z, drawn x first.
#[must_use]
pub fn push_apart(velocity: [i32; 3], position: [i32; 3], from: [i32; 3], random: &mut Random) -> [i32; 3] {
    let [x, y, z] = velocity;
    let flat = [
        position[0].wrapping_sub(from[0]),
        0,
        position[2].wrapping_sub(from[2]),
    ];
    let (away, apart) = unit(flat);
    let mut drawn = || i32::try_from(random.below(PUSH_SPREAD)).unwrap_or(0) - PUSH;
    let (push_x, push_z) = if apart == 0 {
        let x = drawn();
        (x, drawn())
    } else {
        (float_term(away[0], PUSH), float_term(away[2], PUSH))
    };
    [
        x.wrapping_add(push_x),
        y.wrapping_add(PUSH),
        z.wrapping_add(push_z),
    ]
}
