//! How a crane's flyer leans into its flight, by the era of its player, and
//! how a tank leans in the air.

use tt_formats::era::EraSet;
use tt_formats::objects::PartKind;
use tt_formats::player::Player;
use tt_formats::trig::TrigTable;
use tt_maths::{Turn, TurnUnits as _, cosine_heading, float_term, length, whole_degrees};

use super::World;
use crate::drive::mover::Mover;
use crate::object::{Kind, Object};

/// 4,096 over 360 in 16.16, cut to a whole number.
const PER_DEGREE: i32 = 745_654;

/// What the future flyer's y angle gains each step, and what the counter of its rocking
/// gains each step of the world.
const SPIN: i16 = 170;
pub(super) const ROCK_STEP: u16 = 341;

/// The speeds from which the stone age and the medieval flyer flap twice and three times
/// a step.
const STONE_AGE_FLAPS: [i32; 2] = [26_214, 45_875];
const MEDIEVAL_FLAPS: [i32; 2] = [19_660, 32_768];

/// An angle in whole degrees, 0 to 360 ([`whole_degrees`] of its 16 bits).
pub(super) fn degrees(angle: i16) -> i32 {
    whole_degrees(angle.cast_unsigned())
}

/// A difference of degrees brought within half a turn either way: 360 is added to one
/// below 0 and then taken from one of 180 or more, once each.
pub(super) fn wrapped(difference: i32) -> i32 {
    let raised = if difference < 0 {
        difference + 360
    } else {
        difference
    };
    if raised >= 180 { raised - 360 } else { raised }
}

/// Whole degrees as an angle of 12 bits, less 1 for a count below 0.
pub(super) fn angle_of(degrees: i32) -> i16 {
    let angle = (degrees.wrapping_mul(i32::TURN) / 360) & i32::ANGLE_MASK;
    narrow(if degrees < 0 { angle - 1 } else { angle })
}

/// Degrees in 16.16 as an angle of 12 bits, through a product of floats.
pub(super) fn fine_angle_of(degrees: i32) -> i16 {
    let turned = float_term(PER_DEGREE, degrees);
    narrow(if degrees >= 0 {
        (turned >> 16) & i32::ANGLE_MASK
    } else {
        ((turned.wrapping_neg() >> 16).wrapping_neg() & i32::ANGLE_MASK) - 1
    })
}

/// One angle of a hovering tank in the air, moved half the way to `lean` degrees, in whole
/// degrees. The halving rounds down and a negative result loses 1 more, so a still tank
/// that leaned the negative way can come to rest at 4,084 rather than 0.
pub(super) fn halfway(angle: i16, lean: i32) -> i16 {
    let now = degrees(angle);
    let now = if now > 180 { now - 360 } else { now };
    angle_of(now.wrapping_add(lean) >> 1)
}

/// The lean a tank in the air aims for from a velocity of `velocity`: 16 degrees for each map
/// point a step, taken toward 0.
fn lean_of(velocity: i32) -> i32 {
    velocity.wrapping_mul(16) / 65_536
}

fn narrow(angle: i32) -> i16 {
    i16::try_from(angle).unwrap_or_default()
}

impl World {
    /// Leans the flyer at `index` from its velocity, by the era of player `player`.
    ///
    /// Each era has a routine of its own. The stone age, medieval and modern flyers lean,
    /// and the first two then flap once, twice or three times a step by their speed. The
    /// future flyer spins by [`SPIN`] a step and pitches by the sine of the world's rocking
    /// counter times 8 times the sum of the sizes of its x and z velocity.
    pub(super) fn lean_flyer(&mut self, index: usize, player: Player, trig: &TrigTable) {
        let Some(era) = self.player_era(player) else {
            return;
        };
        if era == EraSet::Future {
            let rock = trig.sin(usize::from(self.sim.rock) & usize::ANGLE_MASK).0;
            let object = &mut self.sim.objects[index];
            let [x, _, z] = object.velocity.map(|part| part.0);
            let sum = x.wrapping_abs().wrapping_add(z.wrapping_abs()).wrapping_mul(8);
            object.pose.turn.y = object.pose.turn.y.wrapping_add(SPIN);
            object.pose.turn.x = fine_angle_of(float_term(rock, sum));
            return;
        }
        let speed = self.lean(index, trig);
        let flaps = match era {
            EraSet::StoneAge => STONE_AGE_FLAPS,
            EraSet::Medieval => MEDIEVAL_FLAPS,
            _ => return,
        };
        let runs = 1 + u8::from(speed >= flaps[0]) + u8::from(speed >= flaps[1]);
        self.sim.objects[index].animation.set_runs(runs);
    }

    /// The lean of a tank in the air, by the wheels it stands on. A hover base leans half
    /// the way to 16 degrees for each map point a step it moves, pitching against its z
    /// velocity and rolling with its x velocity. Amphibious wheels level out in a liquid.
    /// Any other object, and a tank on other wheels, keeps `turn`.
    pub(super) fn lean_in_air(&self, object: &Object, turn: &mut Turn) {
        let first = match object.kind {
            Kind::Tank => object.parts().first().map(|part| &self.sim.objects[part.index()]),
            _ => None,
        };
        let Some(Kind::Part(part)) = first.map(|first| first.kind) else {
            return;
        };
        let wheels = (part.kind() == PartKind::Wheels)
            .then(|| self.sim.driving.wheels_record(part.number()))
            .flatten();
        match wheels.map(|wheels| Mover::of(wheels.flags)) {
            Some(Mover::Hover) => {
                let [x, _, z] = object.velocity.map(|part| part.0);
                turn.x = halfway(turn.x, lean_of(z).wrapping_neg());
                turn.z = halfway(turn.z, lean_of(x));
            }
            Some(Mover::Amphibious) if object.soak.in_liquid => {
                turn.x = 0;
                turn.z = 0;
            }
            _ => {}
        }
    }

    /// The lean, which gives the flyer's speed.
    ///
    /// The heading is that of the velocity across the ground, or the y angle the flyer
    /// has when it is still. In whole degrees, the y angle goes a quarter of the way to
    /// the heading, the z angle a quarter of the way to minus half the turn that was
    /// left, and the x angle to 16 times the speed, read as degrees in 16.16.
    fn lean(&mut self, index: usize, trig: &TrigTable) -> i32 {
        let object = &mut self.sim.objects[index];
        let [x, y, z] = object.velocity.map(|part| part.0);
        let speed = length([x, y, z]);
        let turn = &mut object.pose.turn;
        let heading = if speed == 0 {
            i32::from(turn.y)
        } else {
            i32::from(cosine_heading(z, x, speed, trig))
        };
        if heading == i32::TURN {
            return speed;
        }
        let (was_x, was_y, was_z) = (degrees(turn.x), degrees(turn.y), degrees(turn.z));
        let to_heading = wrapped(degrees(narrow(heading)) - was_y);
        let to_pitch = wrapped(speed.wrapping_mul(64).wrapping_sub(was_x));
        let to_bank = wrapped((to_heading.wrapping_neg() >> 1) - was_z);
        turn.x = fine_angle_of((to_pitch >> 2).wrapping_add(was_x));
        turn.z = angle_of((to_bank >> 2) + was_z);
        turn.y = angle_of((to_heading >> 2) + was_y);
        speed
    }
}
