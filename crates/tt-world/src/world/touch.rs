//! What follows a move: the look for what the object hit, the backing off, and
//! the answer to the hit by the kinds of the two.

use tt_formats::Fixed;
use tt_formats::objects::ObjectClass;
use tt_formats::trig::TrigTable;

use super::handlers::Hit;
use super::{Tables, World};
use crate::hit::rules::{self, Handler};
use crate::hit::{self, Body, HitShape};
use crate::object::{Flags, HitBits, Kind, ObjectNumber, Pose};
use crate::sound::{Impact, ImpactRoutine, Sample};

impl World {
    pub(super) fn kind_of(&self, index: usize) -> ObjectClass {
        self.sim.objects[index].kind.class()
    }

    fn hits(&self, index: usize) -> bool {
        self.sim.objects[index].flags.contains(Flags::HITS)
    }

    fn has_parts(&self, index: usize) -> bool {
        !self.sim.objects[index].children.is_empty()
    }

    fn shape(&self, index: usize) -> HitShape {
        let object = &self.sim.objects[index];
        HitShape {
            position: object.world.translation(),
            y_axis: object.world.rows().map(|row| row[1]),
            reach: object.reaches.sphere.0,
            across: object.reaches.across.0,
            along: object.reaches.along.0,
        }
    }

    /// The kind rule's cases that turn on the objects themselves: an object of a lower kind
    /// is not tested against a drop shed by a part of the same parent, and a shot is kept
    /// from some objects by who fired it. A drop is made with no shedder's parent, so it
    /// passes through every object with no parent.
    fn kind_keeps_apart(&self, a: usize, b: usize) -> bool {
        let (low, high) = if self.kind_of(a) < self.kind_of(b) {
            (a, b)
        } else {
            (b, a)
        };
        match (self.sim.objects[low].kind, self.sim.objects[high].kind) {
            (Kind::Drop(_), _) => false,
            (_, Kind::Drop(drop)) => drop.shedder_parent == self.sim.objects[low].parent,
            _ => self.kind_keeps_shot(low, high),
        }
    }

    /// The leaf test: both can be hit, the kind rule allows the pair, their
    /// spheres touch and their ellipses touch.
    fn leaf(&self, a: usize, b: usize, trig: &TrigTable) -> bool {
        if !self.hits(a) || !self.hits(b) || !rules::kind_allows(self.kind_of(a), self.kind_of(b)) {
            return false;
        }
        if self.kind_keeps_apart(a, b) {
            return false;
        }
        let (a, b) = (self.shape(a), self.shape(b));
        hit::spheres_touch(&a, &b) && hit::ellipses_touch(&a, &b, trig)
    }

    /// Tries `object` against the parts below `root`: each child in turn, and on a no the
    /// parts below it before its next sibling. Gives the first part that touches.
    fn against_tree(&self, object: usize, root: usize, trig: &TrigTable) -> Option<usize> {
        self.sim.objects[root].children.iter().find_map(|part| {
            let part = part.index();
            if self.leaf(object, part, trig) {
                return Some(part);
            }
            self.against_tree(object, part, trig)
        })
    }

    /// Tries each part below `x`, in the same order, against the whole tree below `y`.
    fn tree_against_tree(&self, x: usize, y: usize, trig: &TrigTable) -> Option<(usize, usize)> {
        self.sim.objects[x].children.iter().find_map(|part| {
            let part = part.index();
            let found = self.against_tree(part, y, trig).map(|other| (part, other));
            found.or_else(|| self.tree_against_tree(part, y, trig))
        })
    }

    /// The top test on (`x`, `y`): both can be hit, the owner rule allows the pair when it
    /// is asked, their world boxes overlap, and the descent finds a touching pair of parts,
    /// `x`'s first.
    fn top(&self, x: usize, y: usize, owner_rule: bool, trig: &TrigTable) -> Option<(usize, usize)> {
        if !self.hits(x) || !self.hits(y) {
            return None;
        }
        if owner_rule && (!rules::owner_allows(self.kind_of(x), self.kind_of(y)) || self.own_shot(x, y)) {
            return None;
        }
        if !hit::boxes_overlap(self.world_box(x), self.world_box(y)) {
            return None;
        }
        match (self.has_parts(x), self.has_parts(y)) {
            (true, true) => self.tree_against_tree(x, y, trig),
            (true, false) => self.against_tree(y, x, trig).map(|part| (part, y)),
            (false, true) => self.against_tree(x, y, trig).map(|part| (x, part)),
            (false, false) => Some((x, y)),
        }
    }

    /// Whether two objects touch, as the part of each that does: the objects
    /// themselves when neither has parts, and otherwise what the top test finds. Two
    /// objects with parts are tested without the owner rule.
    pub(super) fn touch(&self, a: usize, b: usize, trig: &TrigTable) -> Option<(usize, usize)> {
        match (self.has_parts(a), self.has_parts(b)) {
            (false, false) => self.leaf(a, b, trig).then_some((a, b)),
            (false, true) => self.top(b, a, true, trig).map(|(of_b, of_a)| (of_a, of_b)),
            (true, false) => self.top(a, b, true, trig),
            (true, true) => self.top(a, b, false, trig),
        }
    }

    /// The look for what an object has hit, a cell at a time: the first object in the cells
    /// it is filed under that has no parent, can be hit, is another object and touches it.
    pub(super) fn look(&self, index: usize, trig: &TrigTable) -> Option<(usize, (usize, usize))> {
        let number = ObjectNumber::new(index)?;
        self.sim
            .grid
            .candidates(number)
            .map(ObjectNumber::index)
            .filter(|other| *other != index && self.sim.objects[*other].parent.is_none() && self.hits(*other))
            .find_map(|other| self.touch(index, other, trig).map(|parts| (other, parts)))
    }

    /// The look through every live object for one the mover at `index` hit: the first
    /// other object with no parent that touches it, newest first. Both must be
    /// [`Flags::HITS`].
    pub(super) fn look_through_all(&self, index: usize, trig: &TrigTable) -> Option<(usize, (usize, usize))> {
        if !self.hits(index) {
            return None;
        }
        self.sim
            .live
            .iter()
            .map(|number| number.index())
            .filter(|other| *other != index && self.sim.objects[*other].parent.is_none() && self.hits(*other))
            .find_map(|other| self.touch(index, other, trig).map(|parts| (other, parts)))
    }

    /// The look for an object filed by its map points that a mover has hit.
    ///
    /// The map points under the mover's box are walked, x by x and then z by z. At each
    /// marked point the objects are gone through from the highest number down, and the
    /// first filed by its points with no parent that touches the mover is the answer. A
    /// marked point is not tied to the object that marked it, so any such object can be
    /// found from any marked point.
    pub(super) fn look_by_point(&self, index: usize, trig: &TrigTable) -> Option<(usize, (usize, usize))> {
        let (least, greatest) = self.world_box(index);
        let span = |from: i32, to: i32, side: u8| {
            let first = usize::try_from(from / Fixed::ONE.0).unwrap_or(0);
            let end = (to / Fixed::ONE.0).min(i32::from(side) - 1);
            usize::try_from(end).map_or(0..0, |end| first..end + 1)
        };
        let across = span(least[0], greatest[0], self.sim.map.width());
        let along = span(least[2], greatest[2], self.sim.map.height());
        let filed = |other: &usize| {
            let object = &self.sim.objects[*other];
            let by_point = object.hit_bits.contains(HitBits::BY_POINT);
            *other != index && !object.gone && by_point && object.parent.is_none()
        };
        across
            .flat_map(|x| along.clone().map(move |z| (x, z)))
            .filter(|(x, z)| self.sim.grid.is_marked(*x, *z))
            .find_map(|_| {
                let mut others = (0..self.sim.objects.len()).rev().filter(filed);
                others.find_map(|other| self.touch(index, other, trig).map(|parts| (other, parts)))
            })
    }

    /// The checks after an object with no parent that is not [`Flags::ANCHORED`] has moved.
    ///
    /// It loses [`Flags::TOUCHED`] and [`Flags::AT_EDGE`]. A [`HitBits::SEARCHES_ALL`]
    /// mover looks through every live object. Otherwise a [`HitBits::FILED`] mover looks
    /// in the grid when it can be hit, then for an object filed by its map points, then
    /// for a terrain sprite. On a hit the mover backs off and the pair is handed on by its
    /// kinds ([`World::take_hit`]), and a mover that has gained a parent or was freed by it
    /// is checked no further. Then the ground test lands an object that has sunk into the
    /// ground, the map's edge holds it in, and it is put in the air or on the ground.
    pub(super) fn after_move(&mut self, index: usize, tables: &Tables<'_>) {
        let trig = tables.trig;
        let object = &mut self.sim.objects[index];
        if object.parent.is_some() || object.flags.contains(Flags::ANCHORED) {
            return;
        }
        object.flags.remove(Flags::TOUCHED | Flags::AT_EDGE);
        if object.hit_bits.contains(HitBits::SEARCHES_ALL) {
            if let Some(found) = self.look_through_all(index, trig)
                && self.take_hit(index, found, tables)
            {
                return;
            }
        } else if object.hit_bits.contains(HitBits::FILED) {
            let in_grid = object.flags.contains(Flags::HITS);
            if in_grid
                && let Some(found) = self.look(index, trig)
                && self.take_hit(index, found, tables)
            {
                return;
            }
            if let Some(found) = self.look_by_point(index, trig)
                && self.take_hit(index, found, tables)
            {
                return;
            }
            if let Some(sprite) = self.sprite_hit(index) {
                self.meet_sprite(index, sprite, tables);
            }
        }
        self.ground_test(index, tables);
        self.hold_in_map(index, trig);
        self.air_or_ground(index, tables);
    }

    /// What a search's hit does to the mover at `index` and the object it found: both are
    /// [`Flags::TOUCHED`], the mover backs off and the pair is handed on. Says whether the
    /// mover now has a parent or is freed, when nothing more is checked.
    fn take_hit(
        &mut self,
        index: usize,
        (other, parts): (usize, (usize, usize)),
        tables: &Tables<'_>,
    ) -> bool {
        self.sim.objects[index].flags.insert(Flags::TOUCHED);
        self.sim.objects[other].flags.insert(Flags::TOUCHED);
        self.back_off(index, other, tables.trig);
        self.hand_on([(index, parts.0), (other, parts.1)], tables);
        let object = &self.sim.objects[index];
        object.parent.is_some() || object.gone
    }

    /// Backs a mover off from what it hit: it is placed halfway between where
    /// it is and where it was when the step began, placed there once more when the two
    /// still touch, and put back where it was when they touch even then.
    fn back_off(&mut self, index: usize, other: usize, trig: &TrigTable) {
        let object = &self.sim.objects[index];
        let (now, old) = (object.world.translation(), object.copy.position);
        let middle = [0, 1, 2].map(|axis| Fixed(now[axis].wrapping_add(old[axis].0) >> 1));
        let turn = object.pose.turn;
        let place = |world: &mut Self, position| world.place(index, Pose { position, turn }, trig);
        place(self, middle);
        if self.touch(index, other, trig).is_some() {
            place(self, middle);
            if self.touch(index, other, trig).is_some() {
                place(self, old);
            }
        }
    }

    /// Hands a hit on by the lower of the two kinds, the object of that kind
    /// first and the mover first of two of one kind. The pair is the mover and the object
    /// it hit, each with its part that touched.
    pub(super) fn hand_on(&mut self, pair: [(usize, usize); 2], tables: &Tables<'_>) {
        let [(mover, of_mover), (other, of_other)] = pair;
        let hit = Hit {
            a: mover,
            b: other,
            part_a: of_mover,
            part_b: of_other,
        };
        let hit = if self.kind_of(other) < self.kind_of(mover) {
            hit.swapped()
        } else {
            hit
        };
        match Handler::of(self.kind_of(hit.a), self.kind_of(hit.b)) {
            Handler::Part => self.part_hit(hit, tables),
            Handler::Shot => self.shot_hit(hit, tables),
            Handler::Tank => self.tank_hit(hit, tables),
            Handler::BoulderOrSheep => self.boulder_or_sheep_hit(hit, tables),
            Handler::Flyer => self.flyer_hit(hit, tables.trig),
            Handler::Carrier => self.carrier_hit(hit, tables.trig),
            Handler::Machine => self.machine_hit(hit, tables),
            Handler::Pickup => self.pickup_hit(hit, tables.trig),
            Handler::GateHolder => self.gate_holder_hit(hit, tables.trig),
            Handler::Bounce => self.bounce(hit, tables.trig),
            Handler::Nothing => {}
        }
    }

    /// The flyer's handler, the flyer first in `hit`: against another flyer or
    /// a part-o-matic's holder the bounce runs with the pair turned round, and against a
    /// carrier too unless it is the flyer's own. Against any other kind nothing happens.
    fn flyer_hit(&mut self, hit: Hit, trig: &TrigTable) {
        match self.kind_of(hit.b) {
            ObjectClass::Flyer | ObjectClass::Machine => self.bounce(hit.swapped(), trig),
            ObjectClass::Carrier => {
                let own = self
                    .sim
                    .cranes
                    .iter()
                    .any(|crane| crane.flyer.index() == hit.a && crane.carrier.index() == hit.b);
                if !own {
                    self.bounce(hit.swapped(), trig);
                }
            }
            _ => {}
        }
    }

    /// The bounce of the two objects of `hit`, which have no parent: a fire on
    /// one of the two parts that touched spreads to the other, the velocities of the two
    /// are worked out again, and both are taken off the ground unless they are
    /// [`Flags::STAYS_DOWN`].
    pub(super) fn bounce(&mut self, hit: Hit, trig: &TrigTable) {
        let body = |object: &crate::object::Object| Body {
            position: object.world.translation(),
            velocity: object.velocity.map(|part| part.0),
            weight: object.weight.0,
            heavy: object.flags.contains(Flags::ANCHORED),
        };
        self.spread_fire(hit);
        let bounced = hit::bounce(
            body(&self.sim.objects[hit.a]),
            body(&self.sim.objects[hit.b]),
            trig,
        );
        for (index, velocity) in [hit.a, hit.b].into_iter().zip(bounced.velocities) {
            let object = &mut self.sim.objects[index];
            object.velocity = velocity.map(Fixed);
        }
        if bounced.impact > Fixed::ONE.0 {
            let [x, _, z] = self.sim.objects[hit.a].world.translation();
            self.bounce_sound((Fixed(x), Fixed(z)), bounced.impact, hit.part_b);
        }
        for index in [hit.a, hit.b] {
            self.sim.objects[index].lift();
        }
    }

    /// The sound of a bounce at `at` with `impact` as its strength, by the kind of `of`:
    /// [`Sample::DROP_ON_STONE`] for a part or a shot, [`Sample::SHEEP_BAA`] for a sheep,
    /// [`Sample::DROP_ON_SNOW`] for a boulder and none for any other.
    pub(super) fn bounce_sound(&mut self, at: (Fixed, Fixed), impact: i32, of: usize) {
        let sample = match self.sim.objects[of].kind {
            Kind::Sheep(_) => Sample::SHEEP_BAA,
            _ => match self.kind_of(of) {
                ObjectClass::TankPart | ObjectClass::Projectile => Sample::DROP_ON_STONE,
                ObjectClass::BoulderOrSheep => Sample::DROP_ON_SNOW,
                _ => return,
            },
        };
        let impact = Impact {
            routine: ImpactRoutine::Bounce,
            strength: Fixed(impact),
        };
        self.sound_at(sample, at, Some(impact));
    }

    /// The push apart of `object` from `from`.
    pub(super) fn push_apart(&mut self, object: usize, from: usize) {
        let from = self.sim.objects[from].world.translation();
        let pushed = &mut self.sim.objects[object];
        let velocity = pushed.velocity.map(|part| part.0);
        let velocity = hit::push_apart(velocity, pushed.world.translation(), from, &mut self.sim.random);
        pushed.velocity = velocity.map(Fixed);
    }
}
