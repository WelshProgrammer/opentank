//! The ring of a part-o-matic and the sheep that run on it: the ring's answer to a hit, a
//! sheep getting on, its step there, getting off and being thrown.

use tt_formats::Fixed;
use tt_formats::trig::TrigTable;
use tt_map::slope_angle;
use tt_maths::{Turn, TurnUnits as _, float_term, unit};

use super::handlers::Hit;
use super::{World, turned_about_y};
use crate::animation::shared;
use crate::machine::{Machine, Sheep, SheepState};
use crate::object::{Flags, Kind, ObjectNumber, Pose};
use crate::sound::{Impact, ImpactRoutine, Sample};

/// How far a sheep on the ring falls back each step, and what the running costs it.
const FALLS_BACK: i16 = 54;
const TIRES: i16 = 6;

/// The speed, along the ground and up, of a sheep thrown in a frenzy: 1.2 map points a
/// step.
const FRENZY_THROW: i32 = 78_643;

/// The speed of a throw by the machine's speed: a twentieth of a map point a step for each
/// step of the machine's speed plus 3 less the sheep's distance from the middle in whole
/// map points, on top of 0.3 of a map point.
const THROW_STEP: i32 = 3_276;
const LEAST_THROW: i32 = 19_660;

/// The frame of its animation a sheep on the ring cries on.
const CRIES_ON: u8 = 8;

/// What an object the ring pushes away gains in y velocity: a quarter of a map point a step.
const PUSHED_UP: i32 = 16_384;

/// The sheep counts under which getting on raises the machine's speed and getting off
/// lowers it.
const RAISES_UNDER: u8 = 7;
const LOWERS_UNDER: u8 = 6;

/// The angle of the vector (`x`, `z`) in 4,096ths of a turn: 0 along +z and a quarter turn
/// along +x, read from the game's arctangent table. The vector (0, 0) gives half a turn.
pub(super) fn angle_of(x: i32, z: i32, trig: &TrigTable) -> i16 {
    let (across, along) = (x.unsigned_abs(), z.unsigned_abs());
    let entry = |rise: u32, run: u32| {
        if run == 0 {
            return i16::HALF_TURN;
        }
        let fixed = |value: u32| Fixed(i32::try_from(value).unwrap_or(i32::MAX));
        slope_angle(trig, fixed(rise), fixed(run))
    };
    let within = if across <= along {
        entry(across, along)
    } else {
        i16::QUARTER_TURN - entry(along, across)
    };
    let angle = match (x < 0, z < 0) {
        (true, true) => within + i16::HALF_TURN,
        (true, false) => -within,
        (false, true) => i16::HALF_TURN - within,
        (false, false) => within,
    };
    angle & i16::ANGLE_MASK
}

/// The sum of the squares of `a` and `b` in map units, each rounded through a
/// single-precision float as the original does.
fn squares(a: i32, b: i32) -> i32 {
    float_term(a, a).wrapping_add(float_term(b, b))
}

impl World {
    pub(super) fn sheep_at(&self, index: usize) -> Option<Sheep> {
        match self.sim.objects[index].kind {
            Kind::Sheep(sheep) => Some(sheep),
            _ => None,
        }
    }

    pub(super) fn change_sheep(&mut self, index: usize, change: impl FnOnce(&mut Sheep)) {
        if let Kind::Sheep(sheep) = &mut self.sim.objects[index].kind {
            change(sheep);
        }
    }

    /// The part-o-matic the ring at `ring` belongs to: its parent, when that is alive.
    fn machine_of(&self, ring: usize) -> Option<(usize, Machine)> {
        let holder = self.sim.objects[ring].parent?.index();
        let record = self
            .machine_at(holder)
            .filter(|_| !self.sim.objects[holder].gone)?;
        Some((holder, record))
    }

    /// The differences in world x and z from the ring at `ring` to the object at `index`.
    fn offset_from(&self, index: usize, ring: usize) -> (i32, i32) {
        let [x, _, z] = self.sim.objects[index].world.translation();
        let [ring_x, _, ring_z] = self.sim.objects[ring].world.translation();
        (x.wrapping_sub(ring_x), z.wrapping_sub(ring_z))
    }

    /// The ring's answer to a hit, with its part-o-matic first in `hit`.
    ///
    /// A sheep is lifted to the height of the sheep already running, if any. One that
    /// touches a running sheep is thrown off, and any other tries to get on. Anything else
    /// is pushed away from the ring's middle at half a map point a step, and up, while the
    /// ring's part-o-matic is live.
    pub(super) fn ring_hit(&mut self, hit: Hit, trig: &TrigTable) {
        let (ring, other) = (hit.part_a, hit.b);
        if self.sim.objects[other].kind.is_sheep() {
            let riders = self.sim.objects[ring].children.clone();
            if let Some(first) = riders.first() {
                let [_, y, _] = self.sim.objects[first.index()].world.translation();
                let object = &mut self.sim.objects[other];
                let [x, _, z] = object.world.translation();
                object.world = object.world.with_translation([x, y, z]);
            }
            let touches = |rider: &ObjectNumber| self.touch(other, rider.index(), trig).is_some();
            if riders.iter().any(touches) {
                self.throw_by_speed(other, ring, trig);
            } else {
                self.get_on(other, ring, trig);
            }
        } else if self.machine_of(ring).is_some() {
            let to = self.sim.objects[other].world.translation();
            let from = self.sim.objects[ring].world.translation();
            let apart = [0, 1, 2].map(|axis| to[axis].wrapping_sub(from[axis]));
            let (unit, length) = unit(apart);
            let away = if length == 0 { apart } else { unit };
            let [x, y, z] = away.map(|part| part / 2);
            self.sim.objects[other].velocity = [x, y.wrapping_add(PUSHED_UP), z].map(Fixed);
        }
    }

    /// Where a sheep at `angle` and `radius` on the ring at `ring` is placed within it:
    /// on top of the ring, `radius` from its middle, facing a quarter turn back from the
    /// angle.
    fn pose_on_ring(&self, sheep: usize, ring: usize, angle: i16, radius: Fixed, trig: &TrigTable) -> Pose {
        let top = self.sim.objects[ring].bounds.highest[1].0;
        let y = top.wrapping_sub(self.sim.objects[sheep].bounds.lowest[1].0);
        let (x, z) = turned_about_y((0, radius.0), angle, trig);
        Pose {
            position: [x, y, z].map(Fixed),
            turn: Turn {
                x: 0,
                y: angle.wrapping_sub(i16::QUARTER_TURN),
                z: 0,
                ..self.sim.objects[sheep].pose.turn
            },
        }
    }

    /// Tries to put the sheep at `sheep` on the ring at `ring`. A sheep with
    /// a parent is left alone.
    ///
    /// A sheep that lies wholly within the ring, has energy and is not
    /// [`SheepState::Infected`] gets on where it is and starts running
    /// ([`shared::SHEEP_RUNS`]). The machine counts one more sheep, and speeds up while it
    /// has fewer than 7. Any other sheep is thrown: hard in a frenzy, and otherwise by the
    /// machine's speed as from the ring's edge.
    pub(super) fn get_on(&mut self, sheep: usize, ring: usize, trig: &TrigTable) {
        let (Some(record), Some((holder, machine))) = (self.sheep_at(sheep), self.machine_of(ring)) else {
            return;
        };
        if self.sim.objects[sheep].parent.is_some() {
            return;
        }
        let (dx, dz) = self.offset_from(sheep, ring);
        let distance = squares(dx, dz);
        let reach = self.sim.objects[ring].reaches.sphere.0;
        let reach = reach.wrapping_sub(self.sim.objects[sheep].reaches.sphere.0);
        if distance < float_term(reach, reach) && record.state != SheepState::Infected && record.energy != 0 {
            let root = u32::try_from(distance).unwrap_or(0).isqrt();
            let radius = Fixed(i32::try_from(root).unwrap_or(i32::MAX).wrapping_mul(256));
            let ring_angle = self.sim.objects[ring].pose.turn.y;
            let holder_angle = self.sim.objects[holder].pose.turn.y;
            let angle = (angle_of(dx, dz, trig).wrapping_sub(ring_angle) & i16::ANGLE_MASK)
                .wrapping_sub(holder_angle);
            let angle = angle & i16::ANGLE_MASK;
            self.sim.objects[sheep].flags.remove(Flags::TOUCHED);
            self.change_sheep(sheep, |record| {
                *record = Sheep {
                    state: SheepState::OnRing,
                    ring: ObjectNumber::new(ring),
                    radius,
                    angle,
                    ..*record
                };
            });
            self.animate(sheep, shared::SHEEP_RUNS);
            if let (Some(child), Some(parent)) = (ObjectNumber::new(sheep), ObjectNumber::new(ring)) {
                self.attach(child, parent);
            }
            let pose = self.pose_on_ring(sheep, ring, angle, radius, trig);
            self.place(sheep, pose, trig);
            self.change_machine(holder, |machine| {
                machine.sheep = machine.sheep.wrapping_add(1);
                if machine.sheep < RAISES_UNDER {
                    machine.speed = machine.speed.wrapping_add(1);
                }
            });
        } else if machine.in_frenzy() {
            self.throw(sheep, ring, (FRENZY_THROW, FRENZY_THROW), trig);
        } else {
            let edge = self.sim.objects[ring].bounds.highest[0];
            self.change_sheep(sheep, |record| record.radius = edge);
            self.throw_by_speed(sheep, ring, trig);
        }
    }

    /// One step of a sheep on the ring: it falls back [`FALLS_BACK`] and loses [`TIRES`]
    /// energy. In a frenzy it is thrown off hard. Otherwise a sheep out of energy is thrown
    /// off by the machine's speed, and any other cries on frame [`CRIES_ON`] of its
    /// animation.
    pub(super) fn run_on_ring(&mut self, sheep: usize, ring: usize, trig: &TrigTable) {
        self.change_sheep(sheep, |record| {
            record.angle = record.angle.wrapping_sub(FALLS_BACK);
            record.energy = record.energy.wrapping_sub(TIRES);
        });
        let Some(record) = self.sheep_at(sheep) else {
            return;
        };
        let pose = self.pose_on_ring(sheep, ring, record.angle, record.radius, trig);
        self.place(sheep, pose, trig);
        let frenzy = self
            .machine_of(ring)
            .is_some_and(|(_, machine)| machine.in_frenzy());
        if frenzy {
            self.get_off(sheep, ring, trig);
            self.throw(sheep, ring, (FRENZY_THROW, FRENZY_THROW), trig);
            self.forget_ring(sheep);
        } else if record.energy < 1 {
            self.change_sheep(sheep, |record| record.energy = 0);
            self.tire_out(sheep, ring, trig);
        } else if self.sim.objects[sheep].animation.frame() == CRIES_ON {
            let [x, _, z] = self.sim.objects[sheep].world.translation();
            let impact = Impact {
                routine: ImpactRoutine::Cry,
                strength: Fixed::ZERO,
            };
            self.sound_at(Sample::SHEEP_BOING, (Fixed(x), Fixed(z)), Some(impact));
        }
    }

    /// The sheep at `sheep` tires: it gets off the ring and is thrown by the machine's speed.
    pub(super) fn tire_out(&mut self, sheep: usize, ring: usize, trig: &TrigTable) {
        self.get_off(sheep, ring, trig);
        self.throw_by_speed(sheep, ring, trig);
        self.forget_ring(sheep);
    }

    /// Clears a sheep's ring and its distance from the ring's middle.
    fn forget_ring(&mut self, sheep: usize) {
        self.change_sheep(sheep, |record| {
            record.ring = None;
            record.radius = Fixed::ZERO;
        });
    }

    /// Takes the sheep at `sheep` off the ring at `ring`, leaving it where it is in the
    /// world. The machine counts one sheep fewer, and slows down when that leaves fewer
    /// than 6.
    pub(super) fn get_off(&mut self, sheep: usize, ring: usize, trig: &TrigTable) {
        if let Some(rider) = ObjectNumber::new(sheep) {
            self.sim.objects[ring].lose_child(rider);
        }
        let object = &mut self.sim.objects[sheep];
        object.parent = None;
        let pose = Pose {
            position: object.world.translation().map(Fixed),
            turn: object.pose.turn,
        };
        self.place(sheep, pose, trig);
        if let Some((holder, _)) = self.machine_of(ring) {
            self.change_machine(holder, |machine| {
                machine.sheep = machine.sheep.wrapping_sub(1);
                if machine.sheep < LOWERS_UNDER {
                    machine.speed = machine.speed.wrapping_sub(1);
                }
            });
        }
    }

    /// Throws the sheep at `sheep` off the ring at `ring` by the machine's speed
    /// ([`THROW_STEP`]): faster for a fast machine and slower the further out it ran.
    fn throw_by_speed(&mut self, sheep: usize, ring: usize, trig: &TrigTable) {
        let speed = self
            .machine_of(ring)
            .map_or(0, |(_, machine)| i32::from(machine.speed));
        let radius = self
            .sheep_at(sheep)
            .map_or(0, |record| record.radius.0 / Fixed::ONE.0);
        let by = (speed - radius + 3)
            .wrapping_mul(THROW_STEP)
            .wrapping_add(LEAST_THROW);
        self.throw(sheep, ring, (by, by), trig);
    }

    /// Throws the object at `index` straight out from the middle of the ring at `ring`, at
    /// `along` across the ground and `up`. A sheep is [`SheepState::Thrown`].
    fn throw(&mut self, index: usize, ring: usize, (along, up): (i32, i32), trig: &TrigTable) {
        let (dx, dz) = self.offset_from(index, ring);
        let (x, z) = turned_about_y((0, along), angle_of(dx, dz, trig), trig);
        let object = &mut self.sim.objects[index];
        object.aloft = true;
        object.velocity = [x, up, z].map(Fixed);
        self.change_sheep(index, |record| record.state = SheepState::Thrown);
    }

    /// Throws every sheep off the ring at `ring` as hard as a frenzy does.
    pub(super) fn throw_all(&mut self, ring: usize, trig: &TrigTable) {
        while let Some(sheep) = self.sim.objects[ring].children.first().map(|sheep| sheep.index()) {
            self.get_off(sheep, ring, trig);
            self.throw(sheep, ring, (FRENZY_THROW, FRENZY_THROW), trig);
            self.forget_ring(sheep);
        }
    }
}
