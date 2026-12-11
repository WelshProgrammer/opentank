//! Destroying an object and freeing what has been destroyed when a step ends.

use tt_formats::Fixed;
use tt_formats::trig::TrigTable;
use tt_maths::{Turn, TurnOrder};

use super::{LOCAL_PLAYER, Tables, World};
use crate::local::speech::Message;
use crate::object::{Bounds, Flags, Kind, Object, ObjectNumber, Pose, Reaches, TurretHolder};

impl World {
    /// Destroys the object at `index`: it is marked [`Flags::DESTROYED`] and nothing else,
    /// so it stays as it is until the sweep at the end of the step frees it.
    pub(super) fn destroy(&mut self, index: usize) {
        self.sim.objects[index].flags.insert(Flags::DESTROYED);
    }

    /// Takes the number at the head of the free list.
    pub(super) fn take_number(&mut self) -> Option<ObjectNumber> {
        let freed = self.sim.free_numbers.pop();
        let number = freed.or_else(|| ObjectNumber::new(self.sim.objects.len()));
        number.or_else(|| (!self.sim.last_numbers.is_empty()).then(|| self.sim.last_numbers.remove(0)))
    }

    /// Moves the number at the head of the free list behind number 511 without making
    /// anything, so that it is handed out only once every other number has
    /// been. A number that no object has had yet is held by an object that is gone.
    pub(crate) fn skip_number(&mut self) {
        let Some(number) = self.take_number() else {
            return;
        };
        if number.index() == self.sim.objects.len() {
            let mut vacant = Object::new(Kind::Carrier, Pose::NEW);
            vacant.gone = true;
            self.sim.objects.push(vacant);
        }
        self.sim.last_numbers.push(number);
    }

    /// Whether `object` was freed when the last step ended. Each step makes the list of
    /// freed objects afresh.
    #[must_use]
    pub(crate) fn was_freed(&self, object: ObjectNumber) -> bool {
        self.sim.freed.contains(&object)
    }

    /// The object `number` when it is a live one: it exists, is not gone and was not freed
    /// when the last step ended.
    pub(super) fn live(&self, number: ObjectNumber) -> Option<&Object> {
        let object = self
            .sim
            .objects
            .get(number.index())
            .filter(|object| !object.gone)?;
        (!self.was_freed(number)).then_some(object)
    }

    /// The sweep that ends the movers: each live [`Flags::DESTROYED`] object is freed, in
    /// number order, and the list of what was freed holds those and no others.
    pub(super) fn sweep(&mut self, tables: &Tables<'_>) {
        self.sim.freed.clear();
        for index in 0..self.sim.objects.len() {
            let object = &self.sim.objects[index];
            if object.gone || !object.flags.contains(Flags::DESTROYED) {
                continue;
            }
            self.free(index, tables);
            self.sim.freed.extend(ObjectNumber::new(index));
        }
    }

    /// Frees the object at `index`, letting go of it first if it hangs from a carrier.
    ///
    /// Most objects give back their own number alone, and what was below them stays, with
    /// the freed number for a parent. A part is first taken off its tank, which stops the
    /// tank counting as in a liquid when the part was. A projectile ends first. A hopper or
    /// a ring is not freed but destroys its part-o-matic's holder, which has the highest of
    /// the machine's numbers, so the same sweep frees the whole machine later. A funnel
    /// frees its part-o-matic at once, and stays when no machine names it. Receivers and
    /// turrets free their whole tree. A bubble's holder destroys what it holds and the
    /// bubble, for the next sweep. A crane whose flyer or carrier is freed is no longer the
    /// player's.
    pub(super) fn free(&mut self, index: usize, tables: &Tables<'_>) {
        let trig = tables.trig;
        let parent = self.sim.objects[index].parent;
        if let Some(crane) = self
            .sim
            .cranes
            .iter()
            .position(|crane| Some(crane.carrier) == parent)
        {
            self.let_go(crane, trig);
        }
        match self.sim.objects[index].kind {
            Kind::Part(_) => {
                if let Some(tank) = self.tank_of(index) {
                    if self.sim.objects[index].soak.in_liquid {
                        self.sim.objects[tank].soak.in_liquid = false;
                    }
                    self.take_off(tank, index, trig);
                }
                self.unlink(index);
                self.release(index);
            }
            Kind::Hopper | Kind::Ring => {
                if let Some(holder) = self.holder_of(index) {
                    self.destroy(holder);
                }
            }
            Kind::Funnel => {
                if let Some(holder) = self.holder_of(index) {
                    self.free_machine(holder);
                }
            }
            Kind::Machine(_) => self.free_machine(index),
            Kind::Tank => self.free_tank(index, trig),
            Kind::Flyer => {
                self.sim.cranes.retain(|crane| crane.flyer.index() != index);
                self.unlink(index);
                self.release(index);
            }
            Kind::Carrier => self.free_carrier(index, trig),
            Kind::Receiver(_) => self.free_receiver(index),
            Kind::ReceiverPiece(_) => match parent.map(ObjectNumber::index) {
                Some(holder) if !self.sim.objects[holder].gone => self.free_receiver(holder),
                _ => {
                    self.unlink(index);
                    self.release(index);
                }
            },
            Kind::TurretHolder(record) => self.free_turret(index, record),
            Kind::TurretBase | Kind::TurretMiddle => {
                let holder = parent
                    .map(ObjectNumber::index)
                    .filter(|holder| !self.sim.objects[*holder].gone);
                if let Some((holder, Kind::TurretHolder(record))) =
                    holder.map(|holder| (holder, self.sim.objects[holder].kind))
                {
                    self.free_turret(holder, record);
                }
            }
            Kind::Shot(shot) => {
                self.end_shot(index, shot, tables);
                self.unlink(index);
                self.release(index);
            }
            Kind::BubbleHolder(record) => {
                for held in [record.held, record.bubble].into_iter().flatten() {
                    if !self.sim.objects[held.index()].gone {
                        self.destroy(held.index());
                    }
                }
                self.unlink(index);
                self.release(index);
            }
            _ => {
                self.unlink(index);
                self.release(index);
            }
        }
    }

    /// Frees the part-o-matic whose holder is at `holder`: its live hopper, ring and funnel
    /// in that order, then the holder. Nothing below them is freed or unlinked, so a sheep
    /// on the ring keeps the ring's number for a parent, and whatever is made with that
    /// number next becomes its parent. For the keyboard player's machine the panel is told
    /// the hopper's strength first. The map points under the ring lose their mark.
    fn free_machine(&mut self, holder: usize) {
        let Some(record) = self.machine_at(holder) else {
            return;
        };
        if record.owner == LOCAL_PLAYER {
            self.tell_hopper();
        }
        if let Some(ring) = record.ring {
            self.mark_machine(ring.index(), 0);
        }
        let pieces = [record.hopper, record.ring, record.funnel].into_iter().flatten();
        for piece in pieces.map(ObjectNumber::index).chain([holder]) {
            if !self.sim.objects[piece].gone {
                self.unlink(piece);
                self.release(piece);
            }
        }
    }

    /// A tank freed by the sweep.
    ///
    /// It gives back the squares it holds and leaves its player's list and its chain, and a
    /// keyboard player's tank that lost a part says [`Message::TankLost`]. Its parts are
    /// then destroyed and taken off place by place, reading the list as it shrinks, as the
    /// original does: a tank of wheels, engine and gun has its wheels and gun destroyed and
    /// its engine left loose.
    fn free_tank(&mut self, tank: usize, trig: &TrigTable) {
        if let Some(number) = self.tank_number(tank) {
            self.sim.driving.held.free(number);
        }
        self.unlist_tank(tank);
        self.unfile(tank);
        let lost = self.driver_at(tank).is_some_and(|driver| driver.part_lost);
        if lost && self.sim.objects[tank].owner == Some(LOCAL_PLAYER) {
            self.speak(tank, Message::TankLost);
        }
        let listed = self.sim.objects[tank].parts().to_vec();
        let mut place = 0;
        while let Some(now) = self.sim.objects[tank].parts().get(place).copied() {
            if !self.sim.objects[now.index()].gone {
                self.destroy(now.index());
                if let Some(then) = listed.get(place) {
                    self.take_off(tank, then.index(), trig);
                }
            }
            place += 1;
        }
        self.unlink(tank);
        self.release(tank);
    }

    /// The carrier freed.
    ///
    /// It lets go of what hangs from it and drops its live magnet, which stands where it
    /// was, squared up and still, destroyed for the next sweep. The carrier's box becomes
    /// empty and it loses the magnet's weight.
    fn free_carrier(&mut self, carrier: usize, trig: &TrigTable) {
        if let Some(crane) = self
            .sim
            .cranes
            .iter()
            .position(|crane| crane.carrier.index() == carrier)
        {
            self.let_go(crane, trig);
            let magnet = self.sim.cranes.remove(crane).magnet.index();
            if !self.sim.objects[magnet].gone {
                let weight = self.sim.objects[magnet].weight;
                let onto = &mut self.sim.objects[carrier];
                onto.bounds = Bounds::default();
                onto.model_bounds = Bounds::default();
                onto.weight = Fixed(onto.weight.0.wrapping_sub(weight.0));
                onto.reaches = Reaches::of(&onto.bounds);
                let position = self.sim.objects[magnet].world.translation().map(Fixed);
                let turn = Turn {
                    order: TurnOrder::Zxy,
                    x: 0,
                    y: 0,
                    z: 0,
                };
                self.unlink(magnet);
                self.sim.objects[magnet].velocity = [Fixed::ZERO; 3];
                self.place(magnet, Pose { position, turn }, trig);
                self.destroy(magnet);
            }
        }
        self.unlink(carrier);
        self.release(carrier);
    }

    /// Frees the receiver whose holder is at `holder` and every object below it, in the
    /// order [`World::tree_order`] gives, with the holder last.
    fn free_receiver(&mut self, holder: usize) {
        let mut order = Vec::new();
        if let Some(first) = self.sim.objects[holder].children.first() {
            self.tree_order(first.index(), &mut order);
        }
        self.unlink(holder);
        for index in order.into_iter().chain([holder]) {
            self.release(index);
            let object = &mut self.sim.objects[index];
            object.parent = None;
            object.take_children();
        }
    }

    /// The order the receiver gives numbers back in from the object at
    /// `index`: its first child's tree, its next sibling's tree, and then itself.
    fn tree_order(&self, index: usize, order: &mut Vec<usize>) {
        let live = |number: &ObjectNumber| !self.sim.objects[number.index()].gone;
        if let Some(first) = self.sim.objects[index].children.first().copied().filter(live) {
            self.tree_order(first.index(), order);
        }
        let next = self.sim.objects[index].parent.and_then(|parent| {
            let listed = &self.sim.objects[parent.index()].children;
            let place = listed.iter().position(|child| child.index() == index)?;
            listed.get(place + 1).copied().filter(live)
        });
        if let Some(next) = next {
            self.tree_order(next.index(), order);
        }
        order.push(index);
    }

    /// Frees the turret whose holder is at `holder`: the bottom and middle pieces, the top
    /// piece when the holder still has one, then the holder.
    fn free_turret(&mut self, holder: usize, record: TurretHolder) {
        let top = record.top.filter(|top| !self.sim.objects[top.index()].gone);
        let pieces = [record.base, record.middle, top].into_iter().flatten();
        for piece in pieces.map(ObjectNumber::index).collect::<Vec<_>>() {
            self.unlink(piece);
            self.release(piece);
        }
        self.unlink(holder);
        self.release(holder);
    }

    /// Takes the object at `index` out of its parent's list.
    pub(super) fn unlink(&mut self, index: usize) {
        if let Some(parent) = self.sim.objects[index].parent.take()
            && let Some(child) = ObjectNumber::new(index)
        {
            self.sim.objects[parent.index()].lose_child(child);
        }
    }

    /// Takes the object at `index` out of the grid and the world and puts its number on
    /// the head of the free list. A tank's route record is freed.
    fn release(&mut self, index: usize) {
        if let Some(number) = ObjectNumber::new(index) {
            self.sim.grid.take_out(number);
            self.sim.live.retain(|live| *live != number);
            self.sim.free_numbers.push(number);
            self.forget_tank(number);
            self.sim.counted.freed(number);
        }
        self.sim.objects[index].gone = true;
    }
}
