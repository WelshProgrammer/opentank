//! Destroying an object by its kind: a part, a boulder and a part-o-matic, with a sheep's
//! dying, the points for what is destroyed and the sounds that go with them.

use tt_formats::Fixed;
use tt_formats::liquid::Liquid;
use tt_formats::trig::TrigTable;
use tt_maths::{Matrix, Turn, TurnOrder, TurnUnits as _};

use super::{CAMPAIGN_PLAYER, LOCAL_PLAYER, World, turned_about_y};
use crate::animation::{self, shared};
use crate::effect::{EffectFlags, EffectNumber, Explosion, Growth, Model, Routine, Sort, model, picture};
use crate::local::panel::PanelCall;
use crate::local::speech::Message;
use crate::machine::Sheep;
use crate::object::{Boulder, Flags, Kind, ObjectNumber};
use crate::sound::Sample;

/// What the parts below a destroyed part lose of their y velocity and those above gain.
const PUSHED_APART: i32 = Fixed::ONE.0 / 2;

/// The strength of the shake of a boulder that breaks, and the y angle the boulder is
/// left with.
const BOULDER_SHAKE: u16 = 16;
const BROKEN_Y_ANGLE: i16 = 284;

/// A boulder breaks into at least this many pieces, and into as many more as a random
/// number below [`MORE_PIECES`] says.
const FEWEST_PIECES: u16 = 2;
const MORE_PIECES: u16 = 4;

/// The strength of the shake of a part-o-matic that blows up.
const MACHINE_SHAKE: u16 = 32;

/// The explosions a part-o-matic blows up in, each one of the 11 by a random number.
const MACHINE_EXPLOSIONS: usize = 16;

/// The pieces thrown from a part-o-matic's ring, and what the ring's y angle gains for
/// each that is made.
const RING_PIECES: usize = 24;
const RING_TURNS: i16 = 170;

/// The models of what a part-o-matic of eras 0 to 3 leaves: over its funnel, from its hopper
/// and from its ring.
const FUNNEL_MODELS: [u16; 4] = [128, 277, 416, 553];
const HOPPER_MODELS: [u16; 4] = [127, 276, 415, 552];
const RING_MODELS: [u16; 4] = [133, 282, 421, 558];

/// The model a destroyed sheep leaves for 10 steps.
const DEAD_SHEEP_LIFE: u16 = 10;

/// The flags of a piece that flies off and ends where it comes down, falling and dragged.
const FLYING_PIECE: EffectFlags = EffectFlags::UNUSED_0
    .union(EffectFlags::GROUND_TEST)
    .union(EffectFlags::UNUSED_3)
    .union(EffectFlags::ENDS_ON_LANDING)
    .union(EffectFlags::KEPT_OUT_OF_VIEW);

/// An angle of `degrees` whole degrees as a wreck's spin takes it, in 4,096ths of a turn
/// toward 0 and not kept to 12 bits, so its negative is a turn the other way.
fn spin_turns(degrees: u16) -> i16 {
    i16::try_from(u32::from(degrees) * u32::TURN / 360).unwrap_or(0)
}

impl World {
    /// Destroys the object at `index`. One that is destroyed already is left
    /// alone.
    ///
    /// It becomes [`Flags::DESTROYED`], and then a part, a boulder numbered 0 or 1, a
    /// sheep, a piece of a part-o-matic and a piece of a receiver go on to their own
    /// routines, and a turret's top piece is let go and kept. The total the routine is
    /// handed is read by nothing that is built.
    pub(super) fn wreck(&mut self, index: usize, trig: &TrigTable) {
        if self.sim.objects[index].flags.contains(Flags::DESTROYED) {
            return;
        }
        self.destroy(index);
        match self.sim.objects[index].kind {
            Kind::Part(_) => self.wreck_part(index, trig),
            Kind::Boulder(Boulder { number: 0 | 1, .. }) => self.break_boulder(index),
            Kind::Sheep(_) => {
                let world = self.sim.objects[index].world;
                if let Some(left) = self.make_model(model::DEAD_SHEEP, DEAD_SHEEP_LIFE, None) {
                    self.change_effect(left, |effect| {
                        effect.matrix = world;
                        effect.show_picture(picture::DEAD_SHEEP);
                    });
                }
            }
            Kind::Hopper | Kind::Ring | Kind::Funnel => self.blow_up(index, trig),
            Kind::ReceiverPiece(_) => self.blow_up_receiver(index, trig),
            Kind::TurretTop(_) => self.let_top_go(index, trig),
            _ => {}
        }
    }

    /// A matrix of three angles, each from two random numbers of which the first is
    /// dropped: `least` to `least` + `spread` − 1 degrees. The x and z angles are 0
    /// unless `all` is set. The turn order is [`TurnOrder::Zxy`].
    fn spin(&mut self, (spread, least): (u16, u16), all: bool, backwards: bool, trig: &TrigTable) -> Matrix {
        let angle = |world: &mut Self| {
            world.sim.random.draw();
            let degrees = world.sim.random.draw() % spread + least;
            if backwards {
                -spin_turns(degrees)
            } else {
                spin_turns(degrees)
            }
        };
        let (x, y, z) = if all {
            (angle(self), angle(self), angle(self))
        } else {
            (0, angle(self), 0)
        };
        let turn = Turn {
            order: TurnOrder::Zxy,
            x,
            y,
            z,
        };
        turn.matrix(trig)
    }

    /// A piece of `model` that flies off from `matrix`, made to last for ever and to
    /// follow nothing, and ends where it comes down: it keeps turning by `spin` each step.
    pub(super) fn throw_off(
        &mut self,
        model: u16,
        matrix: Matrix,
        velocity: [i32; 3],
    ) -> Option<EffectNumber> {
        let made = self.make_model(model, Model::LASTS, None)?;
        self.change_effect(made, |effect| {
            effect.flags = FLYING_PIECE;
            effect.matrix = matrix;
            effect.velocity = velocity;
        });
        Some(made)
    }

    /// Gives the piece numbered `piece` the turn it makes each step: `spin` becomes its
    /// growth matrix, at the rate of 0 its maker leaves.
    pub(super) fn set_spinning(&mut self, piece: EffectNumber, spin: Matrix) {
        self.change_effect(piece, |effect| {
            if let Sort::Model(model) = &mut effect.sort {
                model.growth = Some(Growth {
                    matrix: spin,
                    rate: 0,
                });
            }
        });
    }

    /// A part destroyed.
    ///
    /// On a tank, the parts before it in the tank's list lose half a map point a step of
    /// y velocity and those after it gain as much. A tank of the player at the keyboard is
    /// marked as having lost a part; for any other the part scores, with the tank's rank
    /// plus 1 for a count. A copy of the part then flies off, up and away at a random
    /// heading, turning by 40 to 60 degrees about each axis a step. Each step it leaves
    /// explosion 2 near it, and when it is freed explosion 1 with
    /// [`Sample::EXPLODE_LOUD_1`] and a scorch mark.
    ///
    /// With or without a tank the part leaves explosion 0 where it is, with its velocity,
    /// and a sound by the map point under it: [`Sample::EXPLODE_LOUD_1`] where there is no
    /// liquid, [`Sample::GLOOP`] over quicksand and none over any other liquid. A tank
    /// of the player at the keyboard that loses a part says [`Message::PartLost`]. The
    /// panel is told.
    fn wreck_part(&mut self, part: usize, trig: &TrigTable) {
        if let Some(tank) = self.tank_of(part) {
            self.push_parts_apart(part, tank);
            let owner = self.sim.objects[tank].owner;
            let local = owner == Some(LOCAL_PLAYER);
            let rank = self.driver_at(tank).map(|driver| {
                driver.part_lost |= local;
                driver.rank.rank
            });
            if local {
                self.speak(tank, Message::PartLost);
            }
            if owner != Some(CAMPAIGN_PLAYER) {
                self.award(part, u32::from(rank.unwrap_or_default()) + 1);
            }
            let object = &self.sim.objects[part];
            let (model, world) = (object.type_number, object.world);
            if let Some(piece) = model.and_then(|model| self.throw_off(model.get(), world, [0; 3])) {
                let up = i32::from(self.sim.random.draw()) + 32_768;
                let out = i32::from(self.sim.random.draw() % 49_152) + 16_384;
                let heading = i16::try_from(self.sim.random.draw() & u16::ANGLE_MASK).unwrap_or(0);
                let (x, z) = turned_about_y((0, out), heading, trig);
                self.change_effect(piece, |effect| {
                    effect.velocity = [x, up, z];
                    effect.each_step = Some(Routine::Burn);
                    effect.when_freed = Some(Routine::BlowUp(Sample::EXPLODE_LOUD_1.number));
                });
                let spin = self.spin((21, 40), true, false, trig);
                self.set_spinning(piece, spin);
            }
        }
        let object = &self.sim.objects[part];
        let (at, velocity) = (object.world.translation(), object.velocity.map(|part| part.0));
        if let Some(explosion) = self.make_explosion(Explosion(0)) {
            self.send_effect(explosion, at, velocity);
        }
        let [x, _, z] = at.map(Fixed);
        let wet = self.sim.liquids.under(x, z);
        match wet.filter(|wet| wet.level != 0).map(|wet| wet.liquid) {
            None => self.play(Sample::EXPLODE_LOUD_1, part),
            Some(Liquid::Quicksand) => self.play(Sample::GLOOP, part),
            Some(_) => {}
        }
        self.tell_panel(PanelCall::Refresh);
    }

    /// Each part before the one at `part` in the list of the tank at `tank` loses half a
    /// map point a step of y velocity, and each after it gains as much.
    fn push_parts_apart(&mut self, part: usize, tank: usize) {
        let listed = self.sim.objects[tank].parts().to_vec();
        let Some(at) = listed.iter().position(|listed| listed.index() == part) else {
            return;
        };
        for (place, other) in listed.iter().enumerate().filter(|(place, _)| *place != at) {
            let push = if place < at { -PUSHED_APART } else { PUSHED_APART };
            let [_, y, _] = &mut self.sim.objects[other.index()].velocity;
            y.0 = y.0.wrapping_add(push);
        }
    }

    /// A boulder numbered 0 or 1 destroyed.
    ///
    /// A shake of 16 is queued about its map point and one random number is drawn and
    /// dropped. The boulder then breaks into pieces, copies of itself at a
    /// fifth to a little under half its size that live 6 to 17 steps: after each try the
    /// loop goes on while the tries so far are fewer than 2 plus a random number below 4.
    /// A piece that is made falls and bounces, starts within the boulder's reach of it,
    /// and plays [`Sample::ROCK_CRASH`] at the boulder. The boulder is left turned to
    /// [`BROKEN_Y_ANGLE`] about y alone. A boulder with no reach would divide by 0 in the
    /// original; its pieces start where it is.
    fn break_boulder(&mut self, index: usize) {
        let [x, _, z] = self.sim.objects[index].world.translation();
        let point = |along: i32| along / Fixed::ONE.0;
        self.sim.shakes.queue(BOULDER_SHAKE, point(x), point(z));
        self.sim.random.draw();
        let mut tries = 0;
        loop {
            self.boulder_piece(index);
            tries += 1;
            if tries >= self.sim.random.draw() % MORE_PIECES + FEWEST_PIECES {
                break;
            }
        }
        self.sim.objects[index].pose.turn = Turn {
            order: TurnOrder::Zxy,
            x: 0,
            y: BROKEN_Y_ANGLE,
            z: 0,
        };
    }

    /// One try at a piece of the boulder at `index`: two random numbers for its life and
    /// size, and seven more when it is made.
    fn boulder_piece(&mut self, index: usize) {
        let life = self.sim.random.draw() % 12 + 6;
        let size = i32::from(self.sim.random.draw() & 16_383) + 13_107;
        let object = &self.sim.objects[index];
        let (model, at) = (object.type_number, object.world.translation());
        let reach = u32::try_from(object.reaches.sphere.0).unwrap_or(0);
        let Some(piece) = model.and_then(|model| self.make_growing(model.get(), size, Fixed::ONE.0, life, 0))
        else {
            return;
        };
        self.sim.random.draw();
        let position = at.map(|part| {
            let off = u32::from(self.sim.random.draw()).checked_rem(reach).unwrap_or(0);
            part.wrapping_add(i32::try_from(off).unwrap_or(0))
                .wrapping_sub(i32::try_from(reach >> 1).unwrap_or(0))
        });
        let mut push = |less: i32| self.sim.random.scaled(2, less);
        let velocity = [push(32_768), push(19_661), push(32_768)];
        self.change_effect(piece, |effect| {
            effect.flags.remove(EffectFlags::NO_GRAVITY);
            effect.flags.insert(EffectFlags::GROUND_TEST);
            effect.no_shadow = true;
            let size = effect.matrix;
            effect.matrix = size.with_translation(position);
            effect.velocity = velocity;
        });
        self.play(Sample::ROCK_CRASH, index);
    }

    /// The holder of the part-o-matic that the piece at `piece` belongs to: the top
    /// ancestor of a hopper or a ring, and for a funnel the live holder whose record names
    /// it.
    pub(super) fn holder_of(&self, piece: usize) -> Option<usize> {
        if self.sim.objects[piece].kind == Kind::Funnel {
            let number = ObjectNumber::new(piece);
            return (0..self.sim.objects.len()).find(|holder| {
                let record = self
                    .machine_at(*holder)
                    .filter(|_| !self.sim.objects[*holder].gone);
                record.is_some_and(|record| record.funnel == number)
            });
        }
        let mut top = piece;
        while let Some(parent) = self.sim.objects[top].parent {
            top = parent.index();
        }
        (top != piece).then_some(top)
    }

    /// A part-o-matic blows up when its hopper, its ring or its funnel is destroyed.
    ///
    /// A shake of 32 is queued about the holder's map point. Then come sixteen explosions
    /// about the holder, a model over the funnel that trails explosions for 10 steps, a
    /// scorch mark under the funnel, a piece thrown up from the hopper and 24 thrown out from
    /// the ring, whose y angle gains 170 for each that is made, and a scorch mark under the
    /// ring. [`Sample::EXPLODE_LOUD_2`] then plays at the holder. A machine of an era above
    /// 3 has none of the three models. The funnel's model starts the animation
    /// [`animation::funnel_wreck`] gives its era, and the two scorch marks take their size
    /// from the boxes of the funnel and the ring: the size the original hands its scorch
    /// maker there has not been read. The original's routine that makes a turret's top
    /// piece [`Flags::INVULNERABLE`] has nothing to set it on.
    fn blow_up(&mut self, piece: usize, trig: &TrigTable) {
        let Some(holder) = self.holder_of(piece) else {
            return;
        };
        let Some(record) = self.machine_at(holder) else {
            return;
        };
        let centre = self.sim.objects[holder].world.translation();
        let point = |along: i32| along / Fixed::ONE.0;
        self.sim
            .shakes
            .queue(MACHINE_SHAKE, point(centre[0]), point(centre[2]));
        for _ in 0..MACHINE_EXPLOSIONS {
            let n = u8::try_from(self.sim.random.draw() % u16::from(Explosion::COUNT)).unwrap_or(0);
            if let Some(explosion) = self.make_explosion(Explosion(n)) {
                let at = centre.map(|part| part.wrapping_add(i32::from(self.sim.random.draw()) - 32_768));
                self.send_effect(explosion, at, [0; 3]);
            }
        }
        let era = record.era.index();
        let over_funnel = animation::funnel_wreck(record.era);
        let [funnel, hopper, ring] =
            [record.funnel, record.hopper, record.ring].map(|piece| piece.map(ObjectNumber::index));
        if let Some(funnel) = funnel {
            let world = self.sim.objects[funnel].world;
            let model = FUNNEL_MODELS.get(era).copied();
            if let Some(left) = model.and_then(|model| self.make_model(model, 10, None)) {
                self.change_effect(left, |effect| {
                    effect.flags.insert(EffectFlags::KEPT_OUT_OF_VIEW);
                    effect.matrix = world;
                    effect.each_step = Some(Routine::Trail);
                    if let Some(number) = over_funnel {
                        effect.animate(number);
                    }
                });
            }
            let life = self.sim.random.draw() % 60 + 60;
            self.scorch_under(funnel, (life, 0), trig);
        } else {
            self.sim.random.draw();
        }
        if let Some(hopper) = hopper {
            let object = &self.sim.objects[hopper];
            let (world, heading) = (object.world, object.pose.turn.y);
            let model = HOPPER_MODELS.get(era).copied();
            if let Some(thrown) = model.and_then(|model| self.throw_off(model, world, [0; 3])) {
                let up = i32::from(self.sim.random.draw() % 5) * 16_384 + 131_072;
                let spin = self.spin((21, 40), true, false, trig);
                self.set_spinning(thrown, spin);
                let (x, z) = turned_about_y((0, 0), heading, trig);
                self.change_effect(thrown, |effect| {
                    effect.velocity = [x, up, z];
                    effect.each_step = Some(Routine::Trail);
                    effect.when_freed = Some(Routine::Burst);
                });
            }
        }
        if let Some(ring) = ring {
            for _ in 0..RING_PIECES {
                self.ring_piece(ring, era, trig);
            }
            let life = self.sim.random.draw() % 120 + 60;
            self.scorch_under(ring, (life, 0), trig);
        } else {
            self.sim.random.draw();
        }
        self.play(Sample::EXPLODE_LOUD_2, holder);
    }

    /// One of the 24 pieces a part-o-matic's ring throws out as it blows up: up by one
    /// to two map points a step and out by half a point along the ring's heading, which
    /// then moves on by 170. It turns about y by 30 to 40 degrees a step, floats on most
    /// of what gravity takes off it while it trails explosions, and ends in an explosion
    /// and a scorch mark.
    fn ring_piece(&mut self, ring: usize, era: usize, trig: &TrigTable) {
        let object = &self.sim.objects[ring];
        let (world, mut turn) = (object.world, object.pose.turn);
        let model = RING_MODELS.get(era).copied();
        let Some(thrown) = model.and_then(|model| self.throw_off(model, world, [0; 3])) else {
            return;
        };
        let up = i32::from(self.sim.random.draw() % 5) * 8_192 + 65_536;
        let (x, z) = turned_about_y((0, 32_768), turn.y, trig);
        turn.y = turn.y.wrapping_add(RING_TURNS);
        self.turn(ring, turn, trig);
        let spin = self.spin((11, 30), false, false, trig);
        self.set_spinning(thrown, spin);
        self.change_effect(thrown, |effect| {
            effect.velocity = [x, up, z];
            effect.each_step = Some(Routine::TrailAndFloat);
            effect.when_freed = Some(Routine::BlowUp(Sample::EXPLODE_LOUD_1.number));
        });
    }

    /// A sheep whose strength a hit has taken below 0 starts dying for
    /// [`Sheep::DYING_STEPS`], and [`shared::SHEEP_DIES`] starts.
    pub(super) fn start_dying(&mut self, sheep: usize) {
        self.animate(sheep, shared::SHEEP_DIES);
        self.change_sheep(sheep, |record| {
            record.dying = true;
            record.count = Sheep::DYING_STEPS;
        });
    }

    /// The step of a dying sheep: while its count is not 0 it loses 1, and a step that
    /// finds it at 0 ends the dying and destroys the sheep.
    pub(super) fn die(&mut self, sheep: usize, trig: &TrigTable) {
        let mut waits = false;
        self.change_sheep(sheep, |record| {
            waits = record.count != 0;
            if waits {
                record.count -= 1;
            } else {
                record.dying = false;
            }
        });
        if !waits {
            self.wreck(sheep, trig);
        }
    }
}
