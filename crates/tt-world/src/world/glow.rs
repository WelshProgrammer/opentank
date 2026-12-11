//! The light a hit or a pulse of colour adds to an object: the glow of a hit and its
//! timer, and the pulse with its timer.

use tt_formats::Fixed;
use tt_formats::trig::TrigTable;

use super::World;
use crate::object::{Flags, ObjectNumber};
use crate::shade::ShadeTable;

/// What the angle of the pulses of colour gains each step, a turn in about 25 steps.
pub(super) const PULSE_TURNS: u16 = 163;

/// How far a pulse swings to either side of its middle value, which is 0 from the start of
/// a level.
const PULSE_DEPTH: i32 = 6;
const PULSE_MIDDLE: i32 = 0;

/// The count of a pulse that lasts.
const LASTING: u8 = 128;

impl World {
    /// One step of the glow of a hit: the object is lit by the steps left, which drop by 1.
    /// When they run out the light goes, and the object is shaded blue if it is flashing and
    /// plain otherwise.
    pub(super) fn run_glow(&mut self, index: usize) {
        let object = &mut self.sim.objects[index];
        object.glow.light = object.glow.hit;
        object.glow.hit -= 1;
        if object.glow.hit == 0 {
            object.glow.light = 0;
            object.shade_row = Some(ShadeTable::blue_if(object.flags.contains(Flags::FLASHING)).number());
        }
    }

    /// Starts a pulse of colour of `steps` steps on the object at `index`, marking it
    /// [`Flags::HIGHLIGHTED`].
    pub(super) fn pulse(&mut self, index: usize, steps: u8) {
        let object = &mut self.sim.objects[index];
        object.flags.insert(Flags::HIGHLIGHTED);
        object.glow.pulse = steps;
    }

    /// Starts a pulse of `steps` steps unless one is marked as running, as the magnet does
    /// for itself and for what it pulls.
    pub(super) fn pulse_unless_running(&mut self, index: usize, steps: u8) {
        if !self.sim.objects[index].flags.contains(Flags::HIGHLIGHTED) {
            self.pulse(index, steps);
        }
    }

    /// One step of a pulse of colour. The objects of the walk ([`World::pulse_walk`]) are lit
    /// by [`PULSE_DEPTH`] times the sine of the pulse angle, towards 0. The count drops by 1
    /// unless the pulse is [`LASTING`], and when it runs out the pulse ends and the light
    /// goes from the same walk.
    pub(super) fn run_pulse(&mut self, index: usize, trig: &TrigTable) {
        let sine = trig.sin(usize::from(self.sim.pulse_angle)).0;
        let swing = i64::from(PULSE_DEPTH) * i64::from(sine) / i64::from(Fixed::ONE.0);
        let [mut light, ..] = (swing + i64::from(PULSE_MIDDLE)).to_le_bytes();
        let object = &mut self.sim.objects[index];
        if object.glow.pulse != LASTING {
            object.glow.pulse -= 1;
        }
        if object.glow.pulse == 0 {
            object.flags.remove(Flags::HIGHLIGHTED);
            light = 0;
        }
        for at in self.pulse_walk(index) {
            self.sim.objects[at].glow.light = light;
        }
    }

    /// The objects a pulse's light is written to from the object at `index`: the
    /// object and everything below it, and then, when its parent is not live, each later
    /// child of that parent with everything below it. An object with no parent has no
    /// later sibling; one whose parent has been freed keeps its place among the freed
    /// parent's children until that number is made again.
    pub(super) fn pulse_walk(&self, index: usize) -> Vec<usize> {
        let mut walk = self.tree(index);
        let freed = self.sim.objects[index]
            .parent
            .map(ObjectNumber::index)
            .filter(|parent| self.sim.objects[*parent].gone);
        if let Some(parent) = freed {
            let siblings = &self.sim.objects[parent].children;
            let later = siblings.iter().skip_while(|child| child.index() != index).skip(1);
            for sibling in later {
                walk.extend(self.tree(sibling.index()));
            }
        }
        walk
    }
}
