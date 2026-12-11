//! The Hunter Killer: for 160 steps it circles its target and shoots at it, then flies back
//! to its thrower, turning and banking into its flight.

use tt_formats::Fixed;
use tt_formats::objects::Projectile;
use tt_formats::trig::TrigTable;
use tt_maths::{angle_between, arcsine_heading, cosine_heading, float_term, length, root, unit};

use super::steps::{difference, square_apart, sum};
use crate::drawing::GLOW_LIT;
use crate::effect::Smoke;
use crate::object::{Flags, Pose};
use crate::shade::ShadeTable;
use crate::shot::Shot;
use crate::sound::Sample;
use crate::world::{Tables, World, lean, turned_about_y};

/// How far from its target it flies, 5 map points, and how far round the circle it leads
/// its place each step.
const CIRCLE: i32 = 327_680;
const LEAD: i16 = 113;

/// The distance within which it shoots, 6 map points, and the steps it then waits.
const RANGE: i32 = 393_216;
const PAUSE: u8 = 10;

/// What it shoots, lasting 11 steps and shaded green.
const THROWN: Projectile = Projectile::HunterKillerShot;
const THROWN_COUNT: u16 = 11;
const THROWN_ROW: ShadeTable = ShadeTable::Green;

/// How near its thrower it ends, a map point, and how far short of the thrower it aims,
/// half a map point.
const HOME: i32 = 65_536;
const SHORT_OF_HOME: i32 = 32_768;

/// Degrees brought within −180 to 180, from no further than one turn out.
fn folded(degrees: i32) -> i32 {
    match degrees {
        ..-180 => degrees + 360,
        181.. => degrees - 360,
        _ => degrees,
    }
}

/// The length of a pair across the ground.
fn across(x: i32, z: i32) -> i32 {
    root(i64::from(float_term(x, x)) + i64::from(float_term(z, z)))
}

impl World {
    /// The step of the Hunter Killer at `index`.
    ///
    /// While its flight lasts it attacks with shots left and flies home without, and then
    /// banks. Once the flight is over it falls, leaving slow smoke on half its steps at
    /// random.
    pub(super) fn step_hunter_killer(&mut self, index: usize, shot: Shot, tables: &Tables<'_>) {
        if shot.hunter_killer.flight == 0 {
            self.sim.objects[index].flags.remove(Flags::NO_GRAVITY);
            if self.sim.random.draw() & 1 == 1
                && let Some(smoke) = self.make_smoke(Smoke::Slow)
            {
                let at = self.sim.objects[index].world.translation();
                self.change_effect(smoke, |effect| effect.place(at));
            }
            return;
        }
        self.change_shot(index, |shot| shot.hunter_killer.flight -= 1);
        if shot.hunter_killer.shots_left == 0 {
            self.fly_home(index, shot, tables);
        } else {
            self.circle(index, shot, tables);
        }
        self.bank(index, tables.trig);
    }

    /// The attack. One whose target cannot be found gives up its shots. Otherwise it flies
    /// at its top speed towards a point on a circle 5 map points round the target, a
    /// little ahead of its own place. Within 6 map points, and 10 steps after its last
    /// shot, it shoots at the target with [`Sample::HUNTER_KILLER_SHOOTS`]: a glowing green
    /// shot with no thrower. The shot is counted whether or not it can be made. It starts
    /// from the Hunter Killer's position within its parent, aimed from its world position.
    fn circle(&mut self, index: usize, shot: Shot, tables: &Tables<'_>) {
        let Some(target) = self.target_place(shot.target) else {
            self.change_shot(index, |shot| shot.hunter_killer.shots_left = 0);
            return;
        };
        let speed = tables.projectiles.get(shot.number).step_limit.0;
        let at = self.sim.objects[index].world.translation();
        let apart = root(i64::from(square_apart(target, at)));
        let (away, _) = unit(difference(at, target));
        let [x, y, z] = away.map(|part| float_term(part, CIRCLE));
        let (x, z) = turned_about_y((x, z), LEAD, tables.trig);
        let (toward, _) = unit(difference(sum(target, [x, y, z]), at));
        self.sim.objects[index].velocity = toward.map(|part| Fixed(float_term(part, speed)));
        if shot.hunter_killer.pause != 0 {
            self.change_shot(index, |shot| shot.hunter_killer.pause -= 1);
            return;
        }
        if apart >= RANGE {
            return;
        }
        self.change_shot(index, |shot| {
            shot.hunter_killer.shots_left -= 1;
            shot.hunter_killer.pause = PAUSE;
        });
        let number = THROWN.number();
        let Some(thrown) = self.make_shot_of(None, number, tables) else {
            return;
        };
        let pose = Pose {
            position: self.sim.objects[index].pose.position,
            ..self.sim.objects[thrown].pose
        };
        self.place(thrown, pose, tables.trig);
        let speed = tables.projectiles.get(number).step_limit.0;
        let (toward, _) = unit(difference(target, at));
        let object = &mut self.sim.objects[thrown];
        object.velocity = toward.map(|part| Fixed(float_term(part, speed)));
        object.shade_row = Some(THROWN_ROW.number());
        object.drawing = GLOW_LIT;
        self.play(Sample::HUNTER_KILLER_SHOOTS, index);
        self.change_shot(thrown, |shot| {
            shot.timed = true;
            shot.steps_left = THROWN_COUNT;
        });
    }

    /// The flight home. One whose thrower is gone or was freed in the last step is
    /// destroyed. Within a map point of the thrower it is destroyed and marked as home.
    /// Otherwise it flies at a point half a map point short of the thrower.
    fn fly_home(&mut self, index: usize, shot: Shot, tables: &Tables<'_>) {
        let thrower = shot
            .thrower
            .filter(|number| !self.sim.freed.contains(number))
            .and_then(|number| self.sim.objects.get(number.index()))
            .filter(|object| !object.gone);
        let Some(home) = thrower.map(|object| object.world.translation()) else {
            self.destroy(index);
            return;
        };
        let at = self.sim.objects[index].world.translation();
        if root(i64::from(square_apart(home, at))) < HOME {
            self.destroy(index);
            self.change_shot(index, |shot| shot.hunter_killer.came_home = true);
            return;
        }
        let speed = tables.projectiles.get(shot.number).step_limit.0;
        let (out, _) = unit(difference(at, home));
        let goal = sum(home, out.map(|part| float_term(part, SHORT_OF_HOME)));
        let (toward, _) = unit(difference(goal, at));
        self.sim.objects[index].velocity = toward.map(|part| Fixed(float_term(part, speed)));
    }

    /// The turning, for one that is moving.
    ///
    /// It pitches along its velocity. In whole degrees, it turns an eighth of the way from
    /// where its nose heads to where it is flying, and rolls an eighth of the way into the
    /// turn that is left. A nose pointing straight up or down counts as heading 0 and does
    /// not turn. With more than 90 degrees still to turn it whines
    /// ([`Sample::HUNTER_KILLER_WHINES`]) 9 times in 100.
    fn bank(&mut self, index: usize, trig: &TrigTable) {
        const UP: [i32; 3] = [0, Fixed::ONE.0, 0];
        let object = &self.sim.objects[index];
        let velocity = object.velocity.map(|part| part.0);
        if length(velocity) == 0 {
            return;
        }
        let mut turn = object.pose.turn;
        turn.x = angle_between(velocity, UP, trig)
            .cast_signed()
            .wrapping_sub(1_024);
        let [x, _, z] = velocity;
        let flown = match across(x, z) {
            0 => 0,
            length => folded(lean::degrees(cosine_heading(z, x, length, trig).cast_signed())),
        };
        let rows = object.world.rows();
        let (nose_x, nose_z) = (rows[0][2], rows[2][2]);
        let length = across(nose_x, nose_z);
        let nose = if length == 0 {
            0
        } else {
            let nose = folded(lean::degrees(
                arcsine_heading(nose_z, nose_x, length, trig).cast_signed(),
            ));
            let left = folded(flown - nose);
            if left.abs() > 90 && self.sim.random.draw() % 100 > 90 {
                self.play(Sample::HUNTER_KILLER_WHINES, index);
            }
            turn.y = lean::angle_of(nose + (left >> 3));
            nose
        };
        let roll = folded(lean::degrees(turn.z));
        let more = folded(folded(nose - flown) - roll) >> 3;
        turn.z = lean::angle_of(roll + more);
        self.turn(index, turn, trig);
    }
}
