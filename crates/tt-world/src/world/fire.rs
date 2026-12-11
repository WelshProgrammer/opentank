//! Fire and drops of liquid: setting an object burning, the timers every
//! object shares, which count a fire, a flash, the glow of a hit, a pulse of
//! colour and the pieces of a liquid down, a part's shield and a drop of
//! liquid.

use tt_formats::Fixed;
use tt_formats::liquid::Liquid;
use tt_formats::objects::ObjectClass;
use tt_formats::trig::TrigTable;
use tt_maths::{Turn, TurnOrder};

use super::handlers::Hit as Touch;
use super::{Tables, World};
use crate::armour::HitSlot;
use crate::create;
use crate::effect::{Frames, Picture, Smoke, picture};
use crate::liquid::record::{Hit, Record};
use crate::object::{Drop, Flags, Kind, Object, ObjectNumber, PartBits, Pose, Reaches, Side};
use crate::sound::Sample;

/// The number that names no terrain sprite and no object.
const NO_SPRITE: u16 = 65_535;

/// A drop's weight, a hundredth of a part's.
const DROP_WEIGHT: Fixed = Fixed(655);

/// A drop's strength.
const DROP_STRENGTH: i16 = 1_024;

impl World {
    /// Sets the object at `index` burning, unless it is [`Flags::FIREPROOF`]: `hits` hits of
    /// `amount`, `between` steps apart. A fire effect follows the object while it burns.
    pub(super) fn set_burning(&mut self, index: usize, (hits, between, amount): (u8, u8, u8)) {
        let object = &mut self.sim.objects[index];
        if object.flags.contains(Flags::FIREPROOF) {
            return;
        }
        object.flags.insert(Flags::BURNING);
        object.fire.hits = hits;
        object.fire.between = between;
        object.fire.wait = between;
        object.fire.amount = amount;
        let at = object.world.translation();
        let number = u16::try_from(index).unwrap_or(NO_SPRITE);
        if let Some(fire) = self.make_fire(number, NO_SPRITE) {
            self.send_effect(fire, at, [0; 3]);
        }
    }

    /// Ends the fire on the object at `index`. A sheep plays [`Sample::SHEEP_PUT_OUT`].
    pub(super) fn put_out(&mut self, index: usize) {
        self.sim.objects[index].flags.remove(Flags::BURNING);
        if self.sim.objects[index].kind.is_sheep() {
            self.play(Sample::SHEEP_PUT_OUT, index);
        }
    }

    /// The fire a bounce spreads: when exactly one of the two parts that touched burns and
    /// has hits left, the other catches fire with one hit fewer.
    pub(super) fn spread_fire(&mut self, touch: Touch) {
        let burning = |index: usize| self.sim.objects[index].flags.contains(Flags::BURNING);
        let (from, to) = match (burning(touch.part_a), burning(touch.part_b)) {
            (true, false) => (touch.part_a, touch.part_b),
            (false, true) => (touch.part_b, touch.part_a),
            _ => return,
        };
        let fire = self.sim.objects[from].fire;
        if fire.hits != 0 {
            self.set_burning(to, (fire.hits - 1, fire.between, fire.amount));
        }
    }

    /// The timers that run for every object after the step of its kind, in this order: the
    /// fire, the flash, the glow of a hit, the pulse of colour and the pieces of a liquid.
    /// The original's timer for a change of side, on a bit of the flags with no name here,
    /// is not built.
    pub(super) fn run_timers(&mut self, index: usize, tables: &Tables<'_>) {
        if self.sim.objects[index].flags.contains(Flags::BURNING) {
            self.burn(index, tables.trig);
        }
        if self.sim.objects[index].flags.contains(Flags::FLASHING) {
            self.run_flash(index);
        }
        if self.sim.objects[index].glow.hit > 0 {
            self.run_glow(index);
        }
        if self.sim.objects[index].glow.pulse != 0 {
            self.run_pulse(index, tables.trig);
        }
        if self.sim.objects[index].flags.contains(Flags::SHEDS_PIECES) {
            self.shed_pieces(index, tables);
        }
    }

    /// The smoke a burning object gives off on 2 steps in 10: [`Smoke::Slow`] at a random
    /// place over the top of its box. The four random numbers for the place are drawn only
    /// when the smoke is made. A side of the box at 0 gives 0, where the original would
    /// divide by it.
    fn smoke_of_fire(&mut self, index: usize) {
        if self.sim.random.draw() % 10 <= 7 {
            return;
        }
        let Some(smoke) = self.make_smoke(Smoke::Slow) else {
            return;
        };
        let bounds = self.sim.objects[index].model_bounds;
        let mut within = |limit: Fixed| {
            let limit = limit.0.unsigned_abs();
            let drawn = u32::from(self.sim.random.draw()).checked_rem(limit).unwrap_or(0);
            i32::try_from(drawn).unwrap_or(0)
        };
        let across = within(bounds.highest[0]) - within(bounds.lowest[0]);
        let along = within(bounds.highest[2]) - within(bounds.lowest[2]);
        let [x, y, z] = self.sim.objects[index].world.translation();
        let position = [x + across, y.wrapping_add(bounds.highest[1].0), z + along];
        self.send_effect(smoke, position, [0; 3]);
    }

    /// One step of a fire: it may give off smoke, and each time the wait runs out the object
    /// takes a fire hit of the fire's amount, until the last hit puts the fire out. The
    /// original leaves the hit's seventh value as whatever its stack held; here it is 0.
    fn burn(&mut self, index: usize, trig: &TrigTable) {
        self.smoke_of_fire(index);
        let fire = &mut self.sim.objects[index].fire;
        fire.wait = fire.wait.wrapping_sub(1);
        if fire.wait != 0 {
            return;
        }
        let amount = i16::from(fire.amount);
        self.hurt(index, Hit::of(HitSlot::Fire.raw(), amount), trig);
        let fire = &mut self.sim.objects[index].fire;
        if fire.hits > 1 {
            fire.hits -= 1;
            fire.wait = fire.between;
        } else {
            self.put_out(index);
        }
    }

    /// One step of throwing off pieces of the liquid the object was in. Any liquid but lava
    /// puts out a fire, and a harmful liquid hits the object. Out of the liquid, an object
    /// in the air throws a piece, and the count of pieces drops; when it runs out the object
    /// stops shedding.
    fn shed_pieces(&mut self, index: usize, tables: &Tables<'_>) {
        let soak = self.sim.objects[index].soak;
        if soak.pieces == 0 || soak.pieces > i8::MAX.unsigned_abs() {
            self.sim.objects[index].flags.remove(Flags::SHEDS_PIECES);
            return;
        }
        if let Some(liquid) = soak.liquid {
            if liquid != Liquid::Lava {
                self.sim.objects[index].flags.remove(Flags::BURNING);
            }
            if let Some(hit) = Record::of(liquid).hit() {
                self.hurt(index, hit, tables.trig);
            }
        }
        if self.sim.objects[index].soak.in_liquid {
            return;
        }
        if self.sim.objects[index].aloft {
            self.throw_piece(index, soak.liquid, tables);
        }
        self.sim.objects[index].soak.pieces = soak.pieces - 1;
    }

    /// A piece thrown off the object at `index`: on 8 throws in 10 a drop effect, otherwise
    /// a drop object. It starts under the object, within the reach of its box along x and z,
    /// with the velocity of the object's root, and an effect's x and z velocities are jolted
    /// by up to a quarter of a map point either way. Only the first random number is drawn
    /// when no piece is made. An object with no reach throws nothing, where the original
    /// would divide by 0.
    fn throw_piece(&mut self, index: usize, liquid: Option<Liquid>, tables: &Tables<'_>) {
        const SPREAD: u16 = 16_383;
        let as_effect = self.sim.random.draw() % 10 <= 7;
        let object = &self.sim.objects[index];
        let reach = Reaches::of(&object.model_bounds).sphere.0;
        let Some(span) = u32::try_from(reach)
            .ok()
            .filter(|reach| *reach > 0)
            .map(|reach| 2 * reach)
        else {
            return;
        };
        let [x, y, z] = object.world.translation();
        let under = y.wrapping_add(object.bounds.lowest[1].0);
        let parent = object.parent;
        let mut root = index;
        while let Some(above) = self.sim.objects[root].parent {
            root = above.index();
        }
        let velocity = self.sim.objects[root].velocity.map(|part| part.0);
        let near = |middle: i32, world: &mut Self| {
            let off = i32::try_from(u32::from(world.sim.random.draw()) % span).unwrap_or(0);
            middle.wrapping_add(off).wrapping_sub(reach)
        };
        if as_effect {
            let Some(drop) = self.make_drop_effect(liquid) else {
                return;
            };
            let position = [near(x, self), under, near(z, self)];
            let mut spread =
                || i32::from(self.sim.random.draw() & SPREAD) - i32::from(self.sim.random.draw() & SPREAD);
            let velocity = [velocity[0] + spread(), velocity[1], velocity[2] + spread()];
            self.send_effect(drop, position, velocity);
        } else if let Some(drop) = self.make_drop(liquid, [Fixed::ZERO; 3], tables) {
            let top = self.sim.objects[drop.index()].model_bounds.highest[1].0;
            let position = [near(x, self), under.wrapping_sub(top), near(z, self)].map(Fixed);
            let made = &mut self.sim.objects[drop.index()];
            made.velocity = velocity.map(Fixed);
            if let Kind::Drop(record) = &mut made.kind {
                record.shedder_parent = parent;
            }
            let pose = Pose {
                position,
                ..made.pose
            };
            self.place(drop.index(), pose, tables.trig);
            self.sim.objects[drop.index()].copy = pose;
        }
    }

    /// Gives the part at `part` a shield of `count`, with chrome spreading over it on a part
    /// of the keyboard player's era.
    pub(super) fn shield(&mut self, part: usize, count: i16, tables: &Tables<'_>) {
        let marks = &mut self.sim.objects[part].marks;
        marks.bits.insert(PartBits::SHIELDED);
        marks.shield = count;
        if let Kind::Part(kind) = self.sim.objects[part].kind {
            self.chrome_shield(part, kind, tables);
        }
    }

    /// Makes a drop of `liquid` at `position`: an object on nobody's side, a hundredth of a
    /// part's weight, in the air and never counted as on the ground, running its liquid's
    /// drop animation. A drop of no liquid has no type and no box. The original's limit of
    /// 1,424 instances never refuses one, since a level's objects and terrain sprites
    /// cannot come to that many.
    pub(super) fn make_drop(
        &mut self,
        liquid: Option<Liquid>,
        position: [Fixed; 3],
        tables: &Tables<'_>,
    ) -> Option<ObjectNumber> {
        let raw = liquid.map_or(7, Liquid::raw);
        let type_number = ObjectClass::Drop.type_number(7, raw);
        let bounds = type_number
            .and_then(|number| create::bounds_of(tables, number))
            .unwrap_or_default();
        let turn = Turn {
            order: TurnOrder::Zxy,
            x: 0,
            y: 0,
            z: 0,
        };
        let drop = Object {
            type_number,
            model: type_number,
            flags: Flags::DROP,
            aloft: true,
            weight: DROP_WEIGHT,
            strength: DROP_STRENGTH,
            side: Side::Nobody,
            bounds,
            model_bounds: bounds,
            picture: picture::drop(raw).and_then(Picture::start),
            frames: Frames::Shown,
            ..Object::new(
                Kind::Drop(Drop {
                    liquid,
                    shedder_parent: None,
                }),
                Pose { position, turn },
            )
        };
        self.add(drop, tables.trig)
    }

    /// The step of a drop: it is destroyed once its picture animation has stopped or it
    /// [`Flags::SHEDS_PIECES`]. The animations run before the objects' steps, so a drop
    /// shows its 8 frames for 2 steps each and is destroyed on the 16th step after it is
    /// made.
    pub(super) fn step_drop(&mut self, index: usize) {
        let object = &self.sim.objects[index];
        if object.picture.is_none() || object.flags.contains(Flags::SHEDS_PIECES) {
            self.destroy(index);
        }
    }

    /// A drop of liquid reaching the ground at `height`: it is never landed, but leaves a
    /// splash of its liquid there and is destroyed.
    pub(super) fn land_drop(&mut self, index: usize, height: i32) {
        let object = &self.sim.objects[index];
        if let Kind::Drop(drop) = object.kind {
            let [x, _, z] = object.pose.position.map(|part| part.0);
            if let Some(splash) = self.make_splash(drop.liquid) {
                self.send_effect(splash, [x, height, z], [0; 3]);
            }
        }
        self.destroy(index);
    }

    /// A drop's answer to a hit, given the drop and its part and the other object and its
    /// part.
    ///
    /// A drop of no liquid does nothing. Any other puts out the part it touched unless it is
    /// lava, hits that part when its liquid harms, and is destroyed.
    pub(super) fn drop_hit(&mut self, drop: usize, touched: usize, trig: &TrigTable) {
        let Kind::Drop(Drop {
            liquid: Some(liquid), ..
        }) = self.sim.objects[drop].kind
        else {
            return;
        };
        if liquid != Liquid::Lava && self.sim.objects[touched].flags.contains(Flags::BURNING) {
            self.put_out(touched);
        }
        if let Some(hit) = Record::of(liquid).hit() {
            self.hurt(touched, hit, trig);
        }
        self.destroy(drop);
    }
}
