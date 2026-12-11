//! What a tank loads onto its back and puts down again.

use tt_formats::Fixed;
use tt_formats::objects::ObjectClass;
use tt_formats::trig::TrigTable;
use tt_maths::Turn;

use super::{CAMPAIGN_PLAYER, World};
use crate::object::{Flags, ObjectNumber, Pose};
use crate::shade::ShadeTable;
use crate::sound::Sample;

/// The room a tank has for loads: the sizes of what it carries stay under this.
const ROOM: usize = 4;

/// The size of a transmitter as a load, where anything else is 1.
const TRANSMITTER_SIZE: usize = 3;

/// How far behind the tank's first part an object is loaded: half a map point.
const BEHIND: i32 = 32_768;

/// How far behind a crate, a barrel or a canister is loaded: a fifth of a map point.
const BEHIND_FOR_A_CRATE: i32 = 13_107;

impl World {
    /// Whether the tank at `tank` carries a transmitter.
    fn carries_a_transmitter(&self, tank: usize) -> bool {
        let loads = self.sim.objects[tank].cargo().iter();
        loads
            .into_iter()
            .any(|load| self.kind_of(load.index()) == ObjectClass::Transmitter)
    }

    /// Whether the tank at `tank` has room for the object at `object`. A tank holds three
    /// ordinary loads, or one transmitter.
    fn has_room_for(&self, tank: usize, object: usize) -> bool {
        let size = if self.kind_of(object) == ObjectClass::Transmitter {
            TRANSMITTER_SIZE
        } else {
            1
        };
        self.sim.objects[tank].cargo().len() + size < ROOM
    }

    /// Loads the object at `object` onto the tank at `tank`, and says whether
    /// it did.
    ///
    /// A transmitter that touches a tank with no transmitter on it first makes the tank put
    /// down everything it carries. Only the campaign player's tanks load, and only a
    /// [`Flags::LOADED_BY_TANKS`] object when there is room and no transmitter aboard. The
    /// load can no longer be hit and sits behind the tank's first part, level with its
    /// bottom and squared up. It goes first in the tank's list of loads, the others are
    /// stacked on it in order, and [`Sample::LOADED`] plays.
    pub(super) fn load_cargo(&mut self, object: usize, tank: usize, trig: &TrigTable) -> bool {
        if !self.carries_a_transmitter(tank) && self.kind_of(object) == ObjectClass::Transmitter {
            self.unload_all(tank, trig);
        }
        let (carried, onto) = (&self.sim.objects[object], &self.sim.objects[tank]);
        let wanted = onto.owner == Some(CAMPAIGN_PLAYER) && carried.flags.contains(Flags::LOADED_BY_TANKS);
        let room = !self.carries_a_transmitter(tank) && self.has_room_for(tank, object);
        let (Some(first), true) = (onto.parts().first(), wanted && room) else {
            return false;
        };
        let (Some(number), Some(parent)) = (ObjectNumber::new(object), ObjectNumber::new(tank)) else {
            return false;
        };
        let first = &self.sim.objects[first.index()];
        let behind = if self.kind_of(object) == ObjectClass::Crate {
            BEHIND_FOR_A_CRATE
        } else {
            BEHIND
        };
        let y = first.bounds.lowest[1].0.wrapping_sub(carried.bounds.lowest[1].0);
        let z = first.bounds.lowest[2].0.wrapping_sub(carried.bounds.highest[2].0);
        let within = Pose {
            position: [Fixed::ZERO, Fixed(y), Fixed(z.wrapping_sub(behind))],
            turn: Turn {
                x: 0,
                y: 0,
                z: 0,
                ..carried.pose.turn
            },
        };
        self.sim.objects[object].flags.remove(Flags::HITS);
        self.attach(number, parent);
        self.sim.objects[tank].count_as_cargo();
        self.place(object, within, trig);
        self.stack_cargo(tank, trig);
        self.play(Sample::LOADED, object);
        true
    }

    /// Stacks each object a tank has loaded, after the first, on top of the one before it.
    fn stack_cargo(&mut self, tank: usize, trig: &TrigTable) {
        let listed = self.sim.objects[tank].cargo().to_vec();
        for pair in listed.windows(2) {
            let (before, later) = (
                &self.sim.objects[pair[0].index()],
                &self.sim.objects[pair[1].index()],
            );
            let top = before.pose.position[1].0.wrapping_add(before.bounds.highest[1].0);
            let mut pose = later.pose;
            pose.position[1] = Fixed(top.wrapping_sub(later.bounds.lowest[1].0));
            self.place(pair[1].index(), pose, trig);
        }
    }

    /// Puts down the last load in the list of the tank at `tank`, the one loaded first.
    ///
    /// It stays where it is in the world, squared up, can be hit again, and counts as
    /// unchanged since the step began. It and everything under it lose their shading and
    /// its glow.
    pub(super) fn unload(&mut self, tank: usize, trig: &TrigTable) {
        let onto = &mut self.sim.objects[tank];
        let Some(load) = onto.cargo().last().copied() else {
            return;
        };
        onto.lose_child(load);
        let index = load.index();
        let object = &mut self.sim.objects[index];
        object.parent = None;
        object.flags.insert(Flags::HITS);
        let pose = Pose {
            position: object.world.translation().map(Fixed),
            turn: Turn {
                x: 0,
                y: 0,
                z: 0,
                ..object.pose.turn
            },
        };
        self.place(index, pose, trig);
        self.sim.objects[index].copy = pose;
        self.shade(index, ShadeTable::Plain);
        self.sim.objects[index].glow.light = 0;
    }

    /// Puts down everything the tank at `tank` carries.
    pub(super) fn unload_all(&mut self, tank: usize, trig: &TrigTable) {
        while !self.sim.objects[tank].cargo().is_empty() {
            self.unload(tank, trig);
        }
    }
}
