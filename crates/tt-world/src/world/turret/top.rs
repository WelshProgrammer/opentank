//! A turret's top piece once it is its own: let go when it is destroyed,
//! it flies to the keyboard player's part-o-matic.

use tt_formats::Fixed;
use tt_formats::trig::TrigTable;
use tt_maths::{float_term, unit};

use crate::animation::shared;
use crate::drawing;
use crate::effect::{Explosion, Smoke, picture};
use crate::material::MaterialNumber;
use crate::object::{Flags, Kind, Object, ObjectNumber, Pose, TopBits, TurretHolder, TurretTop};
use crate::script::Camera;
use crate::shade::ShadeTable;
use crate::sound::Sample;
use crate::world::{CAMPAIGN_PLAYER, World};

/// The height the top piece is sent to, 128 map points, and how far below it the piece
/// stops flying level, 96.
const GOAL_HEIGHT: i32 = 128 * Fixed::ONE.0;
const LEVEL_BELOW: i32 = 96 * Fixed::ONE.0;

/// How near its goal in x and in z the piece has arrived.
const ARRIVED: u32 = 19_660;

/// Its velocity up and across the ground.
const CLIMB: i32 = 26_214;
const ACROSS: i32 = 22_937;

/// What its y angle gains a step: 57 less a turn, and 23 less a turn once it is let fall.
const SPIN: i16 = 4_039;
const SLOW_SPIN: i16 = 4_073;

/// The sum of squares at 10 map points from the goal.
const NEAR: i32 = 6_553_600;

const SPARKS: usize = 16;
const PUFFS: usize = 4;

/// A random velocity runs up to a tenth of a map point a step either way across and
/// downward, and smoke rises by up to 0.3 of a map point a step.
const SPREAD: u16 = 13_107;
const HALF_SPREAD: i32 = 6_553;
const FALL: u16 = 6_553;
const RISE: u16 = 19_660;

impl World {
    /// The top piece [`DropTurretTop`] and [`TurretTopArrived`] work on, the one the maker
    /// keeps a pointer to: the last one made.
    ///
    /// [`DropTurretTop`]: tt_formats::level::TriggerAction::DropTurretTop
    /// [`TurretTopArrived`]: tt_formats::level::TriggerCondition::TurretTopArrived
    pub(in crate::world) fn turret_top(&self) -> Option<usize> {
        let top = |object: &Object| !object.gone && matches!(object.kind, Kind::TurretTop(_));
        self.sim.objects.iter().rposition(top)
    }

    fn change_top(&mut self, top: usize, change: impl FnOnce(&mut TurretTop)) {
        if let Kind::TurretTop(state) = &mut self.sim.objects[top].kind {
            change(state);
        }
    }

    /// [`TriggerAction::DropTurretTop`](tt_formats::level::TriggerAction::DropTurretTop): a
    /// top piece with no parent is [`TopBits::LET_FALL`] and loses [`Flags::NO_GRAVITY`],
    /// so it falls.
    pub(in crate::world) fn drop_turret_top(&mut self) {
        let Some(top) = self.turret_top() else {
            return;
        };
        if self.sim.objects[top].parent.is_some() {
            return;
        }
        self.change_top(top, |state| state.bits.insert(TopBits::LET_FALL));
        self.sim.objects[top].flags.remove(Flags::NO_GRAVITY);
    }

    /// [`TurretTopArrived`]: the top piece has come to the place it flies to
    /// ([`TopBits::ARRIVED`]).
    ///
    /// [`TurretTopArrived`]: tt_formats::level::TriggerCondition::TurretTopArrived
    pub(in crate::world) fn turret_top_arrived(&self) -> bool {
        self.turret_top().is_some_and(|top| {
            matches!(self.sim.objects[top].kind, Kind::TurretTop(state) if state.bits.contains(TopBits::ARRIVED))
        })
    }

    /// What a hit does to the top piece at `top`: its hit animation starts
    /// unless it is the one running.
    pub(in crate::world) fn hit_top(&mut self, top: usize) {
        if !self.sim.objects[top].animation.runs_number(shared::TURRET_HIT) {
            self.animate(top, shared::TURRET_HIT);
        }
    }

    /// The top piece at `top` is destroyed: it is let go and kept.
    ///
    /// Its holder forgets it. It leaves the tree where it is in the world, in the air,
    /// no longer destroyed and never ground tested, [`Flags::LIMITED`],
    /// [`Flags::INVULNERABLE`] and [`Flags::NO_GRAVITY`], and neither
    /// [`TopBits::ARRIVED`] nor [`TopBits::LET_FALL`]. When the keyboard player has a
    /// part-o-matic, that machine's holder, ring, hopper and funnel can no longer be
    /// harmed, the piece is sent to a point 128 map points up over the holder, the camera
    /// is asked to follow the piece, the keyboard player's crane takes no more orders and
    /// its carrier can no longer hit or be hit.
    pub(in crate::world) fn let_top_go(&mut self, top: usize, trig: &TrigTable) {
        if let Some(holder) = self.sim.objects[top].parent.map(ObjectNumber::index)
            && let Kind::TurretHolder(record) = self.sim.objects[holder].kind
        {
            self.sim.objects[holder].kind = Kind::TurretHolder(TurretHolder { top: None, ..record });
        }
        let position = self.sim.objects[top].world.translation().map(Fixed);
        self.unlink(top);
        let pose = Pose {
            position,
            ..self.sim.objects[top].pose
        };
        self.place(top, pose, trig);
        let object = &mut self.sim.objects[top];
        object.aloft = true;
        object.flags.remove(Flags::HITS | Flags::DESTROYED);
        object
            .flags
            .insert(Flags::LIMITED | Flags::INVULNERABLE | Flags::NO_GRAVITY);
        self.change_top(top, |state| {
            state.bits.remove(TopBits::ARRIVED | TopBits::LET_FALL);
        });
        let Some(machine) = self.part_o_matic(CAMPAIGN_PLAYER).map(ObjectNumber::index) else {
            return;
        };
        let pieces = self
            .machine_at(machine)
            .map_or([None; 3], |record| [record.ring, record.hopper, record.funnel]);
        for piece in pieces
            .into_iter()
            .flatten()
            .map(ObjectNumber::index)
            .chain([machine])
        {
            if !self.sim.objects[piece].gone {
                self.sim.objects[piece].flags.insert(Flags::INVULNERABLE);
            }
        }
        let [x, _, z] = self.sim.objects[machine].world.translation();
        self.change_top(top, |state| state.goal = [x, GOAL_HEIGHT, z]);
        self.sim.script.camera = u16::try_from(top).ok().map(Camera::Object);
        if let Some(crane) = self
            .sim
            .cranes
            .iter_mut()
            .find(|crane| crane.player == CAMPAIGN_PLAYER)
        {
            crane.frozen = true;
            let carrier = crane.carrier.index();
            self.sim.objects[carrier].flags.remove(Flags::HITS);
        }
    }

    /// The step of the top piece at `top`, which does nothing while the
    /// piece has a parent.
    ///
    /// One that has arrived only spins: by 57 a step with its x and z angles at 0, and
    /// once it has been let fall by 23 a step with its z angle at 0. Within 0.3 of a map
    /// point of its goal in x and in z it arrives: it stops, can be touched, and
    /// [`Sample::TURRET_TOP_ARRIVES`] plays. Until then it climbs at 0.4 of a map point a
    /// step and, while it is less than 96 map points below its goal's height, flies at
    /// 0.35 a step towards the goal, spinning. Ten map points or more away it throws 16
    /// sparks a step. Nearer, [`Sample::TURRET_TOP_COMES_NEAR`] plays the first time, it
    /// shakes ([`MaterialNumber::SHAKES`]) unless a material animation runs, and it smokes
    /// and burns ([`World::smoke_and_burn`]).
    pub(in crate::world) fn step_top(&mut self, top: usize, trig: &TrigTable) {
        let object = &self.sim.objects[top];
        let (Kind::TurretTop(state), None) = (object.kind, object.parent) else {
            return;
        };
        if state.bits.contains(TopBits::ARRIVED) {
            let turn = &mut self.sim.objects[top].pose.turn;
            if state.bits.contains(TopBits::LET_FALL) {
                (turn.y, turn.z) = (turn.y.wrapping_add(SLOW_SPIN), 0);
            } else {
                (turn.x, turn.y, turn.z) = (0, turn.y.wrapping_add(SPIN), 0);
            }
            let turn = *turn;
            self.turn(top, turn, trig);
            return;
        }
        let [x, y, z] = object.world.translation();
        let (dx, dz) = (state.goal[0].wrapping_sub(x), state.goal[2].wrapping_sub(z));
        if dx.unsigned_abs() < ARRIVED && dz.unsigned_abs() < ARRIVED {
            let object = &mut self.sim.objects[top];
            object.velocity = [Fixed::ZERO; 3];
            object.flags.insert(Flags::HITS);
            self.change_top(top, |state| state.bits.insert(TopBits::ARRIVED));
            self.play(Sample::TURRET_TOP_ARRIVES, top);
            return;
        }
        let across = if state.goal[1].wrapping_sub(y) < LEVEL_BELOW {
            let (unit, _) = unit([dx, 0, dz]);
            [unit[0], unit[2]].map(|part| float_term(part, ACROSS))
        } else {
            [0; 2]
        };
        let object = &mut self.sim.objects[top];
        object.velocity = [across[0], CLIMB, across[1]].map(Fixed);
        let turn = &mut object.pose.turn;
        (turn.x, turn.y, turn.z) = (0, turn.y.wrapping_add(SPIN), 0);
        let turn = *turn;
        self.turn(top, turn, trig);
        let apart = float_term(dx, dx).wrapping_add(float_term(dz, dz));
        if apart >= NEAR {
            self.throw_sparks(top);
        } else {
            if !state.bits.contains(TopBits::NEAR) {
                self.change_top(top, |state| state.bits.insert(TopBits::NEAR));
                self.play(Sample::TURRET_TOP_COMES_NEAR, top);
            }
            if !self.sim.objects[top].material.runs() {
                self.start_material(top, MaterialNumber::SHAKES);
            }
            self.smoke_and_burn(top);
        }
    }

    /// A random velocity for what the top piece throws off, as [`SPREAD`] gives it.
    fn thrown_off(&mut self) -> [i32; 3] {
        let across = |world: &mut Self| i32::from(world.sim.random.draw() % SPREAD) - HALF_SPREAD;
        let (x, z) = (across(self), across(self));
        [x, -i32::from(self.sim.random.draw() % FALL), z]
    }

    /// The middle of the top piece: its world position, raised by half the lowest y of
    /// its model's box.
    fn middle_of(&self, top: usize) -> [i32; 3] {
        let object = &self.sim.objects[top];
        let [x, y, z] = object.world.translation();
        [x, y.wrapping_add(object.model_bounds.lowest[1].0 >> 1), z]
    }

    /// Sixteen sparks of 5 to 11 steps from the middle of the piece, red or yellow at
    /// random and thrown off at random. A spark that cannot be made still draws its life.
    fn throw_sparks(&mut self, top: usize) {
        for _ in 0..SPARKS {
            let life = u8::try_from(self.sim.random.draw() % 7 + 5).unwrap_or(5);
            let Some(spark) = self.make_fading(-1, life) else {
                continue;
            };
            let row = if self.sim.random.draw() & 1 == 1 {
                ShadeTable::Red
            } else {
                ShadeTable::Yellow
            };
            let velocity = self.thrown_off();
            self.send_effect(spark, self.middle_of(top), velocity);
            self.change_effect(spark, |effect| {
                effect.show_picture(picture::SPARK);
                effect.shade_row = row.number();
                effect.no_shadow = true;
            });
        }
    }

    /// Four random numbers, each making smoke when odd and an explosion when even.
    ///
    /// The smoke is drawn [`GLOW`](drawing::GLOW), at a random place over the piece within
    /// its model's box, drifting and rising at random ([`SPREAD`]). The explosion starts at
    /// the middle of the piece and is thrown as a spark is.
    fn smoke_and_burn(&mut self, top: usize) {
        for _ in 0..PUFFS {
            if self.sim.random.draw() & 1 == 1 {
                let Some(smoke) = self.make_smoke(Smoke::Quick) else {
                    continue;
                };
                let bounds = self.sim.objects[top].model_bounds;
                let [x, y, z] = self.sim.objects[top].world.translation();
                let within = |world: &mut Self, half: i32| {
                    let drawn = i32::from(world.sim.random.draw());
                    drawn.checked_rem(half.wrapping_mul(2)).unwrap_or(0) - half
                };
                let at_x = x.wrapping_add(within(self, bounds.highest[0].0));
                let at_z = z.wrapping_add(within(self, bounds.highest[2].0));
                let at = [at_x, y.wrapping_add(bounds.highest[1].0), at_z];
                let across = |world: &mut Self| i32::from(world.sim.random.draw() % SPREAD) - HALF_SPREAD;
                let (drift_x, drift_z) = (across(self), across(self));
                let rise = i32::from(self.sim.random.draw() % RISE);
                self.send_effect(smoke, at, [drift_x, rise, drift_z]);
                self.change_effect(smoke, |effect| effect.drawing = drawing::GLOW);
            } else if let Some(burst) = self.make_explosion(Explosion(2)) {
                let velocity = self.thrown_off();
                self.send_effect(burst, self.middle_of(top), velocity);
            }
        }
    }
}
