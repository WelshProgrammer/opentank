//! Resting and placing objects: the mover's rest, adding and attaching objects, their owners
//! and their matrices.

use tt_formats::Fixed;
use tt_formats::player::Player;
use tt_formats::trig::TrigTable;
use tt_map::GroundBox;
use tt_maths::{Matrix, Turn};

use super::crane::Crane;
use super::{LISTED_TANKS, LOCAL_PLAYER, World, group};
use crate::local::speech::Message;
use crate::magnet::Magnet;
use crate::object::{Bounds, Flags, HitBits, Kind, Object, ObjectNumber, Pose, Reaches};

/// Half the side of the box the tilt is given for a tank that has no parts, and how far below
/// the tank its lowest y is taken to be.
const BARE_TANK_REACH: i32 = Fixed::ONE.0;

impl World {
    /// The mover's rest. An object marked [`Flags::PLACE_AGAIN`] or that has moved is
    /// rested and placed, one that has only turned is given its turn, and one that has not
    /// changed loses [`Flags::PLACED`]. An object other than a tank that is aloft and
    /// [`Flags::TOUCHED`] is given its turn even when nothing changed.
    ///
    /// The box of a tank is refilled from its parts, and that of any other object from its
    /// children ([`World::refill_from_children`]), when it turned or was placed again; a
    /// move alone leaves the box as it was.
    pub(super) fn rest(&mut self, index: usize, trig: &TrigTable) {
        let object = &self.sim.objects[index];
        let again = object.flags.contains(Flags::PLACE_AGAIN);
        let tank = object.kind == Kind::Tank;
        let turns_anyway = !tank && object.aloft && object.flags.contains(Flags::TOUCHED);
        let refilled = if !again && object.pose == object.copy && !turns_anyway {
            self.sim.objects[index].flags.remove(Flags::PLACED);
            false
        } else if !again && object.pose.position == object.copy.position {
            let turn = object.pose.turn;
            self.turn(index, turn, trig);
            true
        } else {
            let pose = self.rested(object, trig);
            let refill = again || pose.turn != object.copy.turn;
            self.place(index, pose, trig);
            self.sim.objects[index].flags.remove(Flags::PLACE_AGAIN);
            refill
        };
        if refilled {
            if tank {
                self.refill_tank_box(index);
            } else {
                self.refill_from_children(index);
            }
        }
    }

    /// Refills the box of an object with no parent so it holds everything below it, each
    /// box taken as stored and not turned. The box always takes in the object's own x and
    /// z, its old box takes no part, and its reaches are left as they were. An object with
    /// no child, or a bubble holder, keeps its box.
    pub(super) fn refill_from_children(&mut self, index: usize) {
        const EMPTY: i32 = 67_108_864;
        let object = &self.sim.objects[index];
        if object.children.is_empty() || matches!(object.kind, Kind::BubbleHolder(_)) {
            return;
        }
        let at = object.world.translation();
        let mut least = [at[0], EMPTY, at[2]];
        let mut greatest = [at[0], -EMPTY, at[2]];
        let mut below = object.children.clone();
        while let Some(number) = below.pop() {
            let child = &self.sim.objects[number.index()];
            let place = child.world.translation();
            for axis in 0..3 {
                least[axis] = least[axis].min(child.bounds.lowest[axis].0.wrapping_add(place[axis]));
                greatest[axis] = greatest[axis].max(child.bounds.highest[axis].0.wrapping_add(place[axis]));
            }
            below.extend_from_slice(&child.children);
        }
        let about = |corner: [i32; 3]| [0, 1, 2].map(|axis| Fixed(corner[axis].wrapping_sub(at[axis])));
        self.sim.objects[index].bounds = Bounds {
            lowest: about(least),
            highest: about(greatest),
        };
    }

    /// The pose the mover rests an object in. One in the air keeps its own, but for the
    /// lean of a tank in the air ([`World::lean_in_air`]). A tank on the ground is tilted
    /// to it and takes the tilt's height. Any other object on the ground is tilted if it
    /// [`Flags::TILTS`], and sits with the bottom of its box on the ground.
    pub(super) fn rested(&self, object: &Object, trig: &TrigTable) -> Pose {
        let mut pose = object.pose;
        if object.aloft {
            self.lean_in_air(object, &mut pose.turn);
            return pose;
        }
        let [wx, _, wz] = object.world.translation().map(Fixed);
        if object.kind == Kind::Tank {
            let tilt = self.sim.map.tilt(trig, wx, wz, self.tank_box(object));
            pose.turn.x = tilt.x_angle;
            pose.turn.z = tilt.z_angle;
            pose.position[1] = tilt.y;
            return pose;
        }
        if object.flags.contains(Flags::TILTS) {
            let tilt = self.sim.map.tilt(trig, wx, wz, object.ground_box());
            pose.turn.x = tilt.x_angle;
            pose.turn.z = tilt.z_angle;
        }
        let [x, _, z] = pose.position;
        let ground = self.sim.map.ground_at(x, z).height;
        let [_, lowest, _] = object.bounds.lowest;
        pose.position[1] = Fixed(ground.0.wrapping_sub(lowest.0));
        pose
    }

    /// The box the tilt is given for a tank: the box of its first part. A tank
    /// with no parts gets a box one map point either way about its own position, with a
    /// lowest y of minus one map point.
    pub(super) fn tank_box(&self, tank: &Object) -> GroundBox {
        let moved = |by: i32, edge: Fixed| Fixed(by.wrapping_add(edge.0));
        let Some(part) = tank.parts().first().map(|part| &self.sim.objects[part.index()]) else {
            let [x, _, z] = tank.pose.position.map(|value| value.0);
            let reach = Fixed(BARE_TANK_REACH);
            return GroundBox {
                x0: Fixed(x.wrapping_sub(reach.0)),
                x1: moved(x, reach),
                y0: Fixed(-reach.0),
                z0: Fixed(z.wrapping_sub(reach.0)),
                z1: moved(z, reach),
            };
        };
        let [wx, _, wz] = part.world.translation();
        let [x0, y0, z0] = part.bounds.lowest;
        let [x1, _, z1] = part.bounds.highest;
        let [_, within, _] = part.pose.position;
        GroundBox {
            x0: moved(wx, x0),
            x1: moved(wx, x1),
            y0: moved(within.0, y0),
            z0: moved(wz, z0),
            z1: moved(wz, z1),
        }
    }

    /// Adds `object` and places it where its pose says. `None` when the world is full.
    ///
    /// It takes the number freed last, or with none freed the lowest number not yet
    /// handed out; past number 511, the numbers put back behind the list, oldest first.
    /// The object goes at the head of the list of live objects.
    pub(crate) fn add(&mut self, object: Object, trig: &TrigTable) -> Option<ObjectNumber> {
        let number = self.take_number()?;
        self.sim.live.insert(0, number);
        self.sim.counted.made(number, object.kind);
        let pose = object.pose;
        let reaches = Reaches::of(&object.bounds);
        let made = self.next_instance();
        let object = Object {
            reaches,
            made,
            ..object
        };
        match self.sim.objects.get_mut(number.index()) {
            Some(slot) => *slot = object,
            None => self.sim.objects.push(object),
        }
        self.place(number.index(), pose, trig);
        Some(number)
    }

    /// Makes `child` a child of `parent`, placed within it by the pose it has.
    /// It becomes the first of the parent's children, and goes after the
    /// parent's parts and before what the parent has loaded.
    pub(crate) fn attach(&mut self, child: ObjectNumber, parent: ObjectNumber) {
        self.sim.grid.take_out(child);
        self.sim.objects[child.index()].parent = Some(parent);
        self.sim.objects[parent.index()].take_child(child);
        let within = self.sim.objects[parent.index()].world;
        self.rebuild(child.index(), Some(within));
    }

    /// Ties the flyer, the magnet and the carrier of `player`'s crane together. The crane
    /// starts with no target.
    pub(crate) fn add_crane(&mut self, player: Player, [flyer, magnet, carrier]: [ObjectNumber; 3]) {
        self.sim.cranes.push(Crane {
            player,
            flyer,
            carrier,
            magnet,
            push: None,
            switch: Magnet::default(),
            target: None,
            held: None,
            frozen: false,
            wing_frame: 0,
        });
    }

    /// Makes player `owner` the owner of `tank`, as a radar going on does. The tank goes on
    /// the end of the player's list of tanks, which does not check for a tank already there
    /// and takes no more once it holds 96, and is left in no group. While the level is
    /// played, a tank that becomes the keyboard player's says [`Message::RadarOn`].
    pub(crate) fn own(&mut self, tank: ObjectNumber, owner: Player) {
        self.sim.objects[tank.index()].owner = Some(owner);
        if let Some(list) = self.sim.tank_lists.get_mut(owner.index())
            && list.len() < LISTED_TANKS
        {
            list.push(tank);
        }
        self.file(tank, group::UNGROUPED);
        if self.sim.in_play && owner == LOCAL_PLAYER {
            self.speak(tank.index(), Message::RadarOn);
        }
    }

    /// Takes `tank` out of its owner's list of tanks: the first place that
    /// holds its number goes and the ones after it move down.
    pub(super) fn unlist_tank(&mut self, tank: usize) {
        let owner = self.sim.objects[tank].owner.map(Player::index);
        let Some(list) = owner.and_then(|owner| self.sim.tank_lists.get_mut(owner)) else {
            return;
        };
        if let Some(place) = list.iter().position(|listed| listed.index() == tank) {
            list.remove(place);
        }
    }

    /// Gives an object a position and a turn, builds its matrices and those of everything
    /// below it, and marks it [`Flags::PLACED`]. An object with no parent is filed again in
    /// the grid where it now is, by cell when [`HitBits::FILED`] and by map point when
    /// [`HitBits::BY_POINT`].
    ///
    /// The original moves an object that has not turned by adding the move to everything
    /// below it. That gives the same matrices as building them again, which is done here.
    pub(crate) fn place(&mut self, index: usize, pose: Pose, trig: &TrigTable) {
        let number = ObjectNumber::new(index);
        if let Some(number) = number {
            self.sim.grid.take_out(number);
        }
        self.sim.objects[index].flags.insert(Flags::PLACED);
        self.pose(index, pose, trig);
        let object = &self.sim.objects[index];
        if let Some(number) = number
            && object.parent.is_none()
        {
            let (least, greatest) = self.world_box(index);
            let (least, greatest) = ((least[0], least[2]), (greatest[0], greatest[2]));
            if object.hit_bits.contains(HitBits::FILED) {
                self.sim.grid.file(number, least, greatest);
            } else if object.hit_bits.contains(HitBits::BY_POINT) {
                self.sim.grid.file_by_point(number, least, greatest);
            }
        }
    }

    /// Gives an object a turn: the matrices are built again as [`World::place`] builds
    /// them and the object stays filed in the grid where it was. Only an object with a
    /// parent is marked [`Flags::PLACED`].
    pub(super) fn turn(&mut self, index: usize, turn: Turn, trig: &TrigTable) {
        let object = &mut self.sim.objects[index];
        if object.parent.is_some() {
            object.flags.insert(Flags::PLACED);
        }
        let position = object.pose.position;
        self.pose(index, Pose { position, turn }, trig);
    }

    /// Stores a pose and builds the object's own matrix and the world matrices of the
    /// object and of everything below it.
    pub(super) fn pose(&mut self, index: usize, pose: Pose, trig: &TrigTable) {
        let within = self.sim.objects[index]
            .parent
            .map(|parent| self.sim.objects[parent.index()].world);
        let object = &mut self.sim.objects[index];
        object.pose = pose;
        object.own = pose
            .turn
            .matrix(trig)
            .with_translation(pose.position.map(|value| value.0));
        self.rebuild(index, within);
    }

    /// An object's box in world terms: its least and greatest corners about its world
    /// position.
    pub(super) fn world_box(&self, index: usize) -> ([i32; 3], [i32; 3]) {
        let object = &self.sim.objects[index];
        let at = object.world.translation();
        let moved = |corner: [Fixed; 3]| [0, 1, 2].map(|axis| at[axis].wrapping_add(corner[axis].0));
        (moved(object.bounds.lowest), moved(object.bounds.highest))
    }

    /// Refills a tank's box from its parts: from the bottom of its first part to the top of its
    /// last part, and half a map point each way along x and z whatever the parts. A tank
    /// with no parts keeps its heights.
    pub(super) fn refill_tank_box(&mut self, index: usize) {
        const HALF: Fixed = Fixed(Fixed::ONE.0 / 2);
        let tank = &self.sim.objects[index];
        let part = |number: &ObjectNumber| &self.sim.objects[number.index()];
        let [_, mut least, _] = tank.bounds.lowest;
        let [_, mut greatest, _] = tank.bounds.highest;
        if let Some(first) = tank.parts().first().map(part) {
            least = first.bounds.lowest[1];
        }
        if let Some(last) = tank.parts().last().map(part) {
            greatest = Fixed(last.bounds.highest[1].0.wrapping_add(last.pose.position[1].0));
        }
        let bounds = Bounds {
            lowest: [Fixed(-HALF.0), least, Fixed(-HALF.0)],
            highest: [HALF, greatest, HALF],
        };
        let tank = &mut self.sim.objects[index];
        tank.bounds = bounds;
        tank.reaches = Reaches::of_tank(&bounds);
    }

    /// Builds an object's world matrix, the parent's times its own or its
    /// own alone, and then the world matrices of its children.
    pub(super) fn rebuild(&mut self, index: usize, within: Option<Matrix>) {
        let object = &mut self.sim.objects[index];
        let world = within.map_or(object.own, |within| within.product(&object.own));
        object.world = world;
        for child in 0..object.children.len() {
            let child = self.sim.objects[index].children[child];
            self.rebuild(child.index(), Some(world));
        }
    }
}
