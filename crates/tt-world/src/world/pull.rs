//! The magnet in play: its switch, the target it keeps for its player
//! and the pull.

use tt_formats::Fixed;
use tt_formats::player::Player;
use tt_formats::trig::TrigTable;

use super::World;
use crate::machine::SheepState;
use crate::magnet::{self, Switched};
use crate::material::MaterialNumber;
use crate::object::{Kind, Object, ObjectNumber, PartBits, Side};
use crate::sound::Sample;

/// How far a part the magnet takes off a tank rises at once: half a map point.
const TAKEN_OFF_RISE: i32 = 32_768;

/// The steer wait of a part the magnet takes off a tank.
const TAKEN_OFF_WAIT: u8 = 12;

/// The steps of the pulse of colour a magnet that is on gives itself and what it pulls.
const PULSE_STEPS: u8 = 12;

/// The stretches of the bolt from the point below a magnet to what it pulls.
const BOLT_STRETCHES: u32 = 4;

impl World {
    /// The object the magnet of `player`'s crane is pulling.
    #[must_use]
    pub fn magnet_target(&self, player: Player) -> Option<ObjectNumber> {
        self.crane(player).and_then(|crane| crane.target)
    }

    /// The step of the magnet at `index`, which does nothing while its crane is frozen.
    ///
    /// A magnet asked to switch changes over, forgets its target and plays
    /// [`Sample::MAGNET_SWITCHED`]. Going off, it first lets go of what its carrier holds,
    /// stops its glow and stops the target dead; going on starts
    /// [`MaterialNumber::PULSES`]. A magnet that is on and holds nothing pulses and looks
    /// after its target.
    pub(super) fn step_magnet(&mut self, index: usize, trig: &TrigTable) {
        let Some(number) = self
            .sim
            .cranes
            .iter()
            .position(|crane| crane.magnet.index() == index && !crane.frozen)
        else {
            return;
        };
        if let Some(switched) = self.sim.cranes[number].switch.step() {
            match switched {
                Switched::Off => {
                    self.let_go(number, trig);
                    self.sim.objects[index].material.stop();
                }
                Switched::On => self.start_material(index, MaterialNumber::PULSES),
            }
            self.forget(number, switched);
            self.play(Sample::MAGNET_SWITCHED, index);
        }
        let crane = &self.sim.cranes[number];
        if crane.switch.is_on() && crane.held.is_none() {
            self.pulse_unless_running(index, PULSE_STEPS);
            self.look_after_target(number, trig);
        }
    }

    /// Forgets the target of crane `number` as a switch does. A target the magnet let go of
    /// stops dead, and a part steers again (it loses [`PartBits::NO_STEER`]).
    fn forget(&mut self, number: usize, switched: Switched) {
        let Some(target) = self.sim.cranes[number].target.take() else {
            return;
        };
        let target = &mut self.sim.objects[target.index()];
        if switched == Switched::Off {
            target.velocity = [Fixed::ZERO; 3];
        }
        if matches!(target.kind, Kind::Part(_)) {
            target.marks.bits.remove(PartBits::NO_STEER);
        }
    }

    /// One step of the magnet's search and pull for crane `number`. With no target the
    /// nearest object the magnet can take is chosen and pulled. A target that has gained a
    /// parent, changed side or was freed in the last step is dropped, and any other is
    /// pulled.
    fn look_after_target(&mut self, number: usize, trig: &TrigTable) {
        let Some(target) = self.sim.cranes[number].target else {
            if let Some(found) = self.nearest(number) {
                self.choose(number, found, trig);
            }
            return;
        };
        let object = &self.sim.objects[target.index()];
        if object.parent.is_some() || self.was_freed(target) || !self.takes(number, object.side) {
            self.sim.cranes[number].target = None;
        } else {
            self.pull(number, target.index());
        }
    }

    /// Whether the magnet of crane `number` takes an object of `side`: its own or anyone's.
    pub(super) fn takes(&self, number: usize, side: Side) -> bool {
        side == Side::Anyone || side == self.sim.objects[self.sim.cranes[number].magnet.index()].side
    }

    /// The magnet's search: the nearest loose object below it and within its reach that it
    /// takes by side, the lower number winning a tie. A sheep on a part-o-matic's ring
    /// counts as loose.
    fn nearest(&self, number: usize) -> Option<usize> {
        let magnet = self.sim.cranes[number].magnet.index();
        let at = self.sim.objects[magnet].world.translation();
        let near = |(index, object): (usize, &Object)| {
            let on_ring = |parent: ObjectNumber| {
                object.kind.is_sheep() && self.sim.objects[parent.index()].kind == Kind::Ring
            };
            let free = index != magnet && !object.gone && object.parent.is_none_or(on_ring);
            let free = free && self.takes(number, object.side);
            let distance = magnet::distance(at, object.world.translation()).filter(|_| free)?;
            (distance < magnet::FARTHEST).then_some((distance, index))
        };
        let found = self.sim.objects.iter().enumerate().filter_map(near);
        found
            .min_by_key(|(distance, _)| *distance)
            .map(|(_, index)| index)
    }

    /// What the magnet does with the object its search has found, by the object's kind,
    /// each case ending with the pull and the target's number in the table.
    ///
    /// A loose part loses any steer wait. A tank loses its top part, which rises half a map
    /// point, waits [`TAKEN_OFF_WAIT`] steps before it may steer, and becomes the target; a
    /// tank with no parts is left alone. After the pull a part is [`PartBits::NO_STEER`]
    /// and a pickup is armed. A sheep gets off the ring it is on and is
    /// [`SheepState::Thrown`] unless it is [`SheepState::Infected`].
    fn choose(&mut self, number: usize, found: usize, trig: &TrigTable) {
        let target = match self.sim.objects[found].kind {
            Kind::Part(_) => {
                let marks = &mut self.sim.objects[found].marks;
                marks.bits.remove(PartBits::STEER_WAIT);
                marks.steer_wait = 0;
                found
            }
            Kind::Tank => {
                let Some(part) = self.take_off_top_part(found, trig) else {
                    return;
                };
                let marks = &mut self.sim.objects[part].marks;
                marks.bits.insert(PartBits::STEER_WAIT);
                marks.steer_wait = TAKEN_OFF_WAIT;
                part
            }
            _ => found,
        };
        self.pull(number, target);
        if matches!(self.sim.objects[target].kind, Kind::Part(_)) {
            self.sim.objects[target].marks.bits.insert(PartBits::NO_STEER);
        }
        self.arm(target);
        if self.sim.objects[target].kind.is_sheep() {
            let parent = self.sim.objects[target].parent.map(ObjectNumber::index);
            if let Some(ring) = parent.filter(|parent| self.sim.objects[*parent].kind == Kind::Ring) {
                self.get_off(target, ring, trig);
            }
            self.change_sheep(target, |sheep| {
                if sheep.state != SheepState::Infected {
                    sheep.state = SheepState::Thrown;
                }
            });
        }
        self.sim.cranes[number].target = ObjectNumber::new(target);
    }

    /// Takes the last part off the tank at `tank`, raises it half a map point
    /// and places it there. `None` for a tank with no parts.
    fn take_off_top_part(&mut self, tank: usize, trig: &TrigTable) -> Option<usize> {
        let part = self.sim.objects[tank].parts().last()?.index();
        self.take_off(tank, part, trig);
        let mut pose = self.sim.objects[part].pose;
        pose.position[1].0 = pose.position[1].0.wrapping_add(TAKEN_OFF_RISE);
        self.place(part, pose, trig);
        Some(part)
    }

    /// The magnet's pull on the object at `target`: it is put in the air, and its velocity
    /// becomes half the way to the point below the magnet. A bolt is drawn from that point
    /// to the target, which pulses.
    fn pull(&mut self, number: usize, target: usize) {
        let magnet = &self.sim.objects[self.sim.cranes[number].magnet.index()];
        let y_axis = magnet.world.rows().map(|row| row[1]);
        let point = magnet::pull_point(magnet.world.translation(), y_axis, magnet.reaches.sphere.0);
        let index = target;
        let target = &mut self.sim.objects[index];
        target.lift();
        let pulled = target.world.translation();
        target.velocity = magnet::pull(point, pulled).map(Fixed);
        self.bolt(point, pulled, BOLT_STRETCHES);
        self.pulse_unless_running(index, PULSE_STEPS);
    }
}
