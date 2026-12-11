//! The answers to a hit by kind: a part's, a tank's, that of a boulder or a sheep with the
//! squashing they share, and those of a pickup and a gate's holder.

use tt_formats::Fixed;
use tt_formats::objects::{ObjectClass, PartKind};
use tt_formats::trig::TrigTable;

use super::{CAMPAIGN_PLAYER, Tables, World, turned_about_y};
use crate::hit::rules::{BoulderOrSheepHit, PartHit, PickupHit, TankHit};
use crate::machine::Sheep;
use crate::object::{Boulder, GateBits, GateHolder, Kind, ObjectNumber, Pose};
use crate::sound::Sample;

/// The two objects of a hit as a handler gets them, with the object within each that
/// touched.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Hit {
    pub(super) a: usize,
    pub(super) b: usize,
    pub(super) part_a: usize,
    pub(super) part_b: usize,
}

impl Hit {
    /// A hit of two objects that touched as wholes.
    pub(super) fn of(a: usize, b: usize) -> Self {
        Self {
            a,
            b,
            part_a: a,
            part_b: b,
        }
    }

    /// The same hit with the two objects the other way round.
    pub(super) fn swapped(self) -> Self {
        Self {
            a: self.b,
            b: self.a,
            part_a: self.part_b,
            part_b: self.part_a,
        }
    }
}

impl World {
    /// Whether the object at `index` is a boulder, as against the crystal.
    fn is_boulder(&self, index: usize) -> bool {
        self.sim.objects[index].kind == Kind::Boulder(Boulder::new(0))
    }

    /// Whether the tank at `tank` is beaming in.
    pub(super) fn is_beaming_in(&self, tank: usize) -> bool {
        let driver = ObjectNumber::new(tank).and_then(|tank| self.driver(tank));
        driver.is_some_and(|driver| driver.beaming_in)
    }

    /// The bounce and then the push apart of `pushed` from the other of the two.
    fn bounce_and_push(&mut self, hit: Hit, pushed: usize, trig: &TrigTable) {
        let from = if pushed == hit.a { hit.b } else { hit.a };
        self.bounce(hit, trig);
        self.push_apart(pushed, from);
    }

    /// A part's answer to a hit, with the part first in `hit`.
    ///
    /// Two parts are stacked, and so are a part and the part of a tank it touched. A pair
    /// that does not stack bounces and the part is pushed apart from the other. A boulder
    /// may squash the part. A carrier answers with its own handler, and so do a drop of
    /// liquid, a part-o-matic and a gate's holder. A receiver or its pieces push the part
    /// apart and nothing else, and any other kind is a bounce.
    pub(super) fn part_hit(&mut self, hit: Hit, tables: &Tables<'_>) {
        let Hit {
            a, b, part_a, part_b, ..
        } = hit;
        let trig = tables.trig;
        match PartHit::of(self.kind_of(b)) {
            PartHit::Part => {
                if !self.stack(a, b, tables) {
                    self.bounce_and_push(hit, a, trig);
                }
            }
            PartHit::Shot => self.shot_hit(Hit::of(b, a), tables),
            PartHit::Tank => {
                let stacked = self.kind_of(part_b) == ObjectClass::TankPart && self.stack(a, part_b, tables);
                if !stacked {
                    self.bounce_and_push(hit, a, trig);
                }
            }
            PartHit::BoulderOrSheep if self.is_boulder(b) => self.squash(hit.swapped(), trig),
            PartHit::Flyer => self.bounce(Hit::of(b, a), trig),
            PartHit::Carrier => self.carrier_hit(hit.swapped(), trig),
            PartHit::Drop => self.drop_hit(b, part_a, trig),
            PartHit::Machine => self.machine_hit(hit.swapped(), tables),
            PartHit::GateHolder => self.gate_holder_hit(hit.swapped(), trig),
            PartHit::PushApart => self.push_apart(a, b),
            PartHit::BoulderOrSheep | PartHit::Bounce => self.bounce(hit, trig),
        }
    }

    /// A tank's answer to a hit, with the tank first in `hit`.
    ///
    /// A tank that is beaming in pushes a carrier away and flattens anything else with
    /// [`Sample::SQUASHED`]. Any other tank hands a boulder or a sheep to its handler,
    /// pushes a carrier away, bounces off a part-o-matic, is hit by a drop of liquid, uses a
    /// pickup, and answers a gate's holder with that holder's handler. Anything else it
    /// loads if it can: the touching part of a crate, which bounces when not loaded, or the
    /// whole object, which bounces and is pushed apart when not loaded.
    pub(super) fn tank_hit(&mut self, hit: Hit, tables: &Tables<'_>) {
        let Hit {
            a: tank,
            b,
            part_a,
            part_b,
        } = hit;
        let trig = tables.trig;
        let other = self.kind_of(b);
        if self.is_beaming_in(tank) {
            if other == ObjectClass::Carrier {
                self.push_carrier(tank, b, trig);
            } else {
                self.flatten(b);
                self.play(Sample::SQUASHED, b);
            }
            return;
        }
        match TankHit::of(other) {
            TankHit::BoulderOrSheep => self.boulder_or_sheep_hit(hit.swapped(), tables),
            TankHit::Carrier => self.push_carrier(tank, b, trig),
            TankHit::Bounce => self.bounce(hit, trig),
            TankHit::Drop => self.drop_hit(b, part_a, trig),
            TankHit::Pickup => self.use_pickup(hit.swapped(), tables),
            TankHit::GateHolder => self.gate_holder_hit(hit.swapped(), trig),
            TankHit::LoadPart => {
                if !self.load_cargo(part_b, tank, trig) {
                    self.bounce(hit, trig);
                }
            }
            TankHit::Load => {
                if !self.load_cargo(b, tank, trig) {
                    self.bounce_and_push(hit, b, trig);
                }
            }
        }
    }

    /// A tank against a carrier, while the campaign player's crane has its flyer: the
    /// carrier bounces off the tank as if the tank were at its height and is pushed apart,
    /// and the tank is left as it was, so only the carrier moves.
    fn push_carrier(&mut self, tank: usize, carrier: usize, trig: &TrigTable) {
        let has_crane = self
            .crane(CAMPAIGN_PLAYER)
            .is_some_and(|crane| !self.sim.objects[crane.flyer.index()].gone);
        if !has_crane {
            return;
        }
        let (velocity, world) = (self.sim.objects[tank].velocity, self.sim.objects[tank].world);
        let [x, _, z] = world.translation();
        let [_, level, _] = self.sim.objects[carrier].world.translation();
        self.sim.objects[tank].world = world.with_translation([x, level, z]);
        self.bounce(Hit::of(tank, carrier), trig);
        self.push_apart(carrier, tank);
        let tank = &mut self.sim.objects[tank];
        tank.velocity = velocity;
        tank.world = world;
    }

    /// The answer of a boulder or a sheep to a hit, with it first in `hit`.
    ///
    /// Against a tank, a boulder harms the tank's parts and itself, a sheep that touched the
    /// tank's wheels may be squashed under the tank, and anything else bounces. A boulder
    /// may squash a sheep. A carrier, a drop of liquid, a part-o-matic and a gate's holder
    /// answer with their own handlers. A hopper, a transmitter, a gate's tower, a wall, a
    /// bubble's holder or a receiver bounces and pushes the boulder or sheep apart, and
    /// anything else bounces.
    pub(super) fn boulder_or_sheep_hit(&mut self, hit: Hit, tables: &Tables<'_>) {
        let Hit {
            a, b, part_a, part_b, ..
        } = hit;
        let trig = tables.trig;
        let sheep = |index: usize| self.sim.objects[index].kind.is_sheep();
        match BoulderOrSheepHit::of(self.kind_of(b)) {
            BoulderOrSheepHit::Tank if self.is_boulder(a) => self.boulder_on_tank(a, b, trig),
            BoulderOrSheepHit::Tank if sheep(a) && self.wheels_of_tank(b) == Some(part_b) => {
                self.squash(hit.swapped(), trig);
            }
            BoulderOrSheepHit::BoulderOrSheep if self.is_boulder(a) && sheep(b) => self.squash(hit, trig),
            BoulderOrSheepHit::BoulderOrSheep if sheep(a) && self.is_boulder(b) => {
                self.squash(hit.swapped(), trig);
            }
            BoulderOrSheepHit::Carrier => self.carrier_hit(hit.swapped(), trig),
            BoulderOrSheepHit::Drop => self.drop_hit(b, part_a, trig),
            BoulderOrSheepHit::Machine => self.machine_hit(hit.swapped(), tables),
            BoulderOrSheepHit::GateHolder => self.gate_holder_hit(hit.swapped(), trig),
            BoulderOrSheepHit::BounceAndPush => self.bounce_and_push(hit, a, trig),
            BoulderOrSheepHit::Tank | BoulderOrSheepHit::BoulderOrSheep | BoulderOrSheepHit::Bounce => {
                self.bounce(hit, trig);
            }
        }
    }

    /// The wheels of the tank at `tank`: its first part when that is a set of
    /// wheels.
    pub(super) fn wheels_of_tank(&self, tank: usize) -> Option<usize> {
        let first = self.sim.objects[tank].parts().first()?.index();
        let wheels =
            matches!(self.sim.objects[first].kind, Kind::Part(part) if part.kind() == PartKind::Wheels);
        wheels.then_some(first)
    }

    /// One object squashing another, with the object that squashes first in `hit`. When the
    /// first is in the air above the second, which is on the ground, the second is flattened
    /// with [`Sample::SQUASHED`], and a black sheep scores. Otherwise the two bounce.
    fn squash(&mut self, hit: Hit, trig: &TrigTable) {
        let (above, under) = (&self.sim.objects[hit.a], &self.sim.objects[hit.b]);
        let lower = under.world.translation()[1] < above.world.translation()[1];
        if lower && above.aloft && !under.aloft {
            let marked = matches!(under.kind, Kind::Sheep(sheep) if sheep.blackness == Sheep::BLACK);
            self.flatten(hit.b);
            self.play(Sample::SQUASHED, hit.b);
            if marked {
                self.award(hit.b, 1);
            }
        } else {
            self.bounce(hit, trig);
        }
    }

    /// A pickup's answer to a hit by an object of a higher class, with the pickup first in
    /// `hit`: a receiver or its pieces push it apart, and anything else bounces.
    pub(super) fn pickup_hit(&mut self, hit: Hit, trig: &TrigTable) {
        match PickupHit::of(self.kind_of(hit.b)) {
            PickupHit::PushApart => self.push_apart(hit.a, hit.b),
            PickupHit::Bounce => self.bounce(hit, trig),
        }
    }

    /// The answer of a gate's holder to a hit, with it first in `hit`: the two bounce, and a
    /// closing gate then shoves the other object 0.3 of a map point along −z turned by the
    /// gate's angle.
    pub(super) fn gate_holder_hit(&mut self, hit: Hit, trig: &TrigTable) {
        const ALONG: i32 = -19_660;
        self.bounce(hit, trig);
        let Kind::GateHolder(GateHolder { bits, angle, .. }) = self.sim.objects[hit.a].kind else {
            return;
        };
        if !bits.contains(GateBits::CLOSING) {
            return;
        }
        let (x, z) = turned_about_y((0, ALONG), angle, trig);
        let moved = &self.sim.objects[hit.b];
        let [at_x, y, at_z] = moved.pose.position;
        let pose = Pose {
            position: [Fixed(at_x.0.wrapping_add(x)), y, Fixed(at_z.0.wrapping_add(z))],
            turn: moved.pose.turn,
        };
        self.place(hit.b, pose, trig);
    }
}
