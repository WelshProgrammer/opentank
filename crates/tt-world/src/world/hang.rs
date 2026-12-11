//! Hanging from the carrier: what a touch of the magnet catches, how the object is hung and
//! letting go.

use tt_formats::Fixed;
use tt_formats::objects::ObjectClass;
use tt_formats::player::Player;
use tt_formats::trig::TrigTable;

use super::handlers::Hit;
use super::{LOCAL_PLAYER, World};
use crate::local::panel::PanelCall;
use crate::magnet;
use crate::object::{Bounds, Kind, ObjectNumber, Pose, Reaches, Shadow};
use crate::seen;

/// What letting go takes off the y of the object's world position: a quarter of a map
/// point.
const LET_GO_DROP: i32 = 16_384;

/// Half of a reach, as the original halves one: shifted right a bit, the sign kept.
pub(super) fn half(reach: Fixed) -> i32 {
    reach.0 >> 1
}

impl World {
    /// The object that hangs from the carrier of `player`'s crane.
    #[must_use]
    pub fn held(&self, player: Player) -> Option<ObjectNumber> {
        self.crane(player).and_then(|crane| crane.held)
    }

    /// The carrier's answer to a hit, with the carrier first in `hit`, by these tests in
    /// turn:
    ///
    /// 1. A gate's holder answers with its own handler.
    /// 2. A bubble's holder bounces off.
    /// 3. A tank part that touched the magnet may be caught ([`World::catch_part`]).
    /// 4. Anything else that touched the magnet may be caught ([`World::catch`]).
    ///
    /// Anything not caught, or touching the carrier anywhere but the magnet, bounces.
    pub(super) fn carrier_hit(&mut self, hit: Hit, trig: &TrigTable) {
        let Hit { a, b, part_a, part_b } = hit;
        if self.kind_of(b) == ObjectClass::GateHolder {
            self.gate_holder_hit(hit.swapped(), trig);
            return;
        }
        if self.kind_of(part_b) == ObjectClass::BubbleHolder {
            self.bounce(hit.swapped(), trig);
            return;
        }
        let crane = self
            .sim
            .cranes
            .iter()
            .position(|crane| crane.carrier.index() == a && crane.magnet.index() == part_a);
        let caught = crane.is_some_and(|crane| {
            if self.kind_of(part_b) == ObjectClass::TankPart {
                self.catch_part(crane, part_b, trig)
            } else {
                self.catch(crane, b, trig)
            }
        });
        if !caught {
            self.bounce(hit, trig);
        }
    }

    /// Whether the magnet of crane `crane` is on and its carrier holds nothing.
    fn can_hold(&self, crane: usize) -> bool {
        let crane = &self.sim.cranes[crane];
        crane.switch.is_on() && crane.held.is_none()
    }

    /// Whether `part` lies wholly under the magnet, going by half the reach of each along
    /// its y axis.
    fn below_magnet(&self, crane: usize, part: usize, trig: &TrigTable) -> bool {
        let magnet = self.sim.cranes[crane].magnet.index();
        let [_, y, _] = self.seen(part, Some(magnet), trig).translation();
        let (part, magnet) = (&self.sim.objects[part], &self.sim.objects[magnet]);
        y.wrapping_add(half(part.reaches.along)) < half(magnet.reaches.along).wrapping_neg()
    }

    /// The catch of a part, for a magnet that is on, with nothing held and the
    /// part wholly under it. A part with no parent is hung. The top part of a tank is taken
    /// off the tank and then hung. Any other part is not hung.
    fn catch_part(&mut self, crane: usize, part: usize, trig: &TrigTable) -> bool {
        if !self.can_hold(crane) || !self.below_magnet(crane, part, trig) {
            return false;
        }
        let Some(parent) = self.sim.objects[part].parent.map(ObjectNumber::index) else {
            return self.catch(crane, part, trig);
        };
        let tank = &self.sim.objects[parent];
        let on_top = tank.parts().last().map(|top| top.index()) == Some(part);
        if tank.kind != Kind::Tank || !on_top {
            return false;
        }
        self.take_off(parent, part, trig);
        self.catch(crane, part, trig)
    }

    /// The catch: an object of the magnet's side or anyone's is hung from the carrier when
    /// the magnet is on and nothing is held. Says whether it was.
    pub(super) fn catch(&mut self, crane: usize, object: usize, trig: &TrigTable) -> bool {
        let caught = self.can_hold(crane) && self.takes(crane, self.sim.objects[object].side);
        if caught {
            self.hang(crane, object, trig);
        }
        caught
    }

    /// Hangs the object at `index` from the carrier of crane `crane`.
    ///
    /// The object hangs still under the carrier, turned as it was, with the top of its box
    /// against the bottom of the carrier's. The carrier takes the two's weight-shared
    /// velocity and their total weight, and its boxes grow to take the object in. The object
    /// casts its shadow again. For the keyboard player's carrier the panel is told first,
    /// with the object's strength.
    fn hang(&mut self, crane: usize, index: usize, trig: &TrigTable) {
        let carrier = self.sim.cranes[crane].carrier;
        if self.sim.cranes[crane].player == LOCAL_PLAYER {
            self.tell_panel(PanelCall::Carrier(Some(self.sim.objects[index].strength)));
        }
        let seen = self.seen(index, Some(carrier.index()), trig);
        let (object, onto) = (&self.sim.objects[index], &self.sim.objects[carrier.index()]);
        let turn = seen::angles(&seen, trig);
        let [_, bottom, _] = onto.model_bounds.lowest;
        let [_, top, _] = object.model_bounds.highest;
        let velocity = magnet::shared_velocity(
            (onto.weight.0, onto.velocity.map(|part| part.0)),
            (object.weight.0, object.velocity.map(|part| part.0)),
        );
        let (weight, bounds, model_bounds) = (object.weight, object.bounds, object.model_bounds);
        if let Some(number) = ObjectNumber::new(index) {
            self.attach(number, carrier);
            self.sim.cranes[crane].held = Some(number);
        }
        let position = [Fixed::ZERO, Fixed(bottom.0.wrapping_sub(top.0)), Fixed::ZERO];
        self.place(index, Pose { position, turn }, trig);
        self.sim.objects[index].velocity = [Fixed::ZERO; 3];

        let onto = &mut self.sim.objects[carrier.index()];
        onto.velocity = velocity.map(Fixed);
        onto.weight = Fixed(onto.weight.0.wrapping_add(weight.0));
        let height = model_bounds.highest[1].0.wrapping_sub(model_bounds.lowest[1].0);
        onto.model_bounds = widened(onto.model_bounds, model_bounds);
        onto.model_bounds.lowest[1].0 = onto.model_bounds.lowest[1].0.wrapping_sub(height);
        onto.bounds = widened(onto.bounds, bounds);
        onto.reaches = Reaches::of(&onto.bounds);
        self.sim.objects[index].shadow = Shadow::Cast;
    }

    /// Lets go of what the carrier of crane `crane` holds.
    ///
    /// The carrier loses the object's weight and takes its magnet's box again. The object
    /// is cut loose a quarter of a map point below where it hung, turned as it was, with
    /// the carrier's velocity. For the keyboard player's carrier the panel is told
    /// first that it holds nothing.
    pub(super) fn let_go(&mut self, crane: usize, trig: &TrigTable) {
        let Some(held) = self.sim.cranes[crane].held.take() else {
            return;
        };
        if self.sim.cranes[crane].player == LOCAL_PLAYER {
            self.tell_panel(PanelCall::Carrier(None));
        }
        let (carrier, magnet) = (self.sim.cranes[crane].carrier, self.sim.cranes[crane].magnet);
        let (index, weight) = (held.index(), self.sim.objects[held.index()].weight);
        let boxed = self.sim.objects[magnet.index()].model_bounds;
        let onto = &mut self.sim.objects[carrier.index()];
        onto.weight = Fixed(onto.weight.0.wrapping_sub(weight.0));
        onto.bounds = boxed;
        onto.model_bounds = boxed;
        onto.reaches = Reaches::of(&boxed);
        onto.lose_child(held);
        let velocity = onto.velocity;

        let world = self.sim.objects[index].world;
        let [x, y, z] = world.translation();
        let pose = Pose {
            position: [x, y.wrapping_sub(LET_GO_DROP), z].map(Fixed),
            turn: seen::angles(&world, trig),
        };
        self.sim.objects[index].parent = None;
        self.sim.objects[index].velocity = velocity;
        self.place(index, pose, trig);
        self.sim.objects[index].copy = pose;
    }
}

/// `own` with its x and z taking in those of `other`. The y values are left alone.
fn widened(own: Bounds, other: Bounds) -> Bounds {
    let mut wide = own;
    for axis in [0, 2] {
        wide.lowest[axis] = own.lowest[axis].min(other.lowest[axis]);
        wide.highest[axis] = own.highest[axis].max(other.highest[axis]);
    }
    wide
}
