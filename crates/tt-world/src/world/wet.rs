//! An object and the liquid under it: the liquid test, with what each
//! liquid does to an object that goes into it and stays in it.

use tt_formats::Fixed;
use tt_formats::liquid::Liquid;
use tt_formats::objects::{Part, PartKind};
use tt_formats::player::Player;
use tt_map::HEIGHT_UNIT;
use tt_maths::{TurnUnits as _, float_term};

use super::velocity::NO_LIQUID_DRAG;
use super::{Tables, World, turned_about_y};
use crate::drive::power::PowerUps;
use crate::drive::squares::Crossing;
use crate::effect::Smoke;
use crate::liquid::record::{Entering, Record, Staying};
use crate::machine::Sheep;
use crate::object::{Flags, Kind, Shadow};
use crate::shade::ShadeTable;
use crate::sound::Sample;

/// The steps an object goes on throwing off pieces after it has been in a liquid: a
/// sheep's, and any other object's.
const SHEEP_PIECES: u8 = 64;
const PIECES: u8 = 16;

/// The fire lava sets: 240 hits of 20, one a step.
const LAVA_FIRE: (u8, u8, u8) = (240, 1, 20);

/// The sample an object makes going into `liquid`.
fn entering_sample(liquid: Liquid) -> Sample {
    match liquid {
        Liquid::Lava | Liquid::Acid => Sample::ACID_BURN,
        Liquid::Water => Sample::WATER_SPLASH,
        Liquid::Mud | Liquid::Slime | Liquid::Oil | Liquid::Quicksand => Sample::GLOOP,
    }
}

/// What the smoke over an object in lava rises by each step.
const LAVA_SMOKE_RISE: i32 = 13_107;

/// What the staying routines of lava and acid take their random number modulo.
const TEN: u32 = 10;

/// The speed of a part that is slowed or muddy, half the usual.
pub(super) const SLOWED: Fixed = Fixed(Fixed::ONE.0 / 2);

/// What an object stirs a liquid by when it goes in, and a blast's splash.
const STIRRED_ENTERING: u8 = 1;
pub(super) const STIRRED_SPLASHING: u8 = 3;

impl World {
    /// Marks the liquid of every map point of a pool whose level is not 0 in the square
    /// table: its kind, which is its liquid, and the players its system shuts
    /// out.
    pub(super) fn mark_liquids(&mut self) {
        let wet: Vec<_> = self
            .sim
            .liquids
            .wet_points()
            .filter(|(_, wet)| wet.level != 0)
            .collect();
        for (square, wet) in wet {
            let shut_out = self
                .sim
                .liquids
                .pools()
                .get(usize::from(wet.system))
                .map_or(0, crate::liquid::Pool::shut_out);
            let crossing = Crossing {
                liquid: Some(wet.liquid),
                shut_out,
            };
            self.sim.driving.squares.set_liquid(square, crossing);
        }
    }

    /// Shuts `player` out of the liquid system `system`, and marks the
    /// liquids again the first time.
    pub(super) fn shut_liquid(&mut self, system: u8, player: Player) {
        if self.sim.liquids.shut(system, player) {
            self.mark_liquids();
        }
    }

    /// Takes the liquid systems of the stirred pools of quicksand a frame found in view:
    /// each shuts the keyboard player out.
    pub fn note_stirred(&mut self, systems: &[u8]) {
        for system in systems {
            self.shut_liquid(*system, super::LOCAL_PLAYER);
        }
    }

    /// The map point a world position along x or z falls on, in whole points toward 0.
    pub(super) fn whole_point(at: i32) -> Option<u8> {
        u8::try_from(at / Fixed::ONE.0).ok()
    }

    /// The level of the liquid at (`x`, `z`) and what it is, in [`HEIGHT_UNIT`]s. The map
    /// marks a pool's edge with a negative level, and the edge has the pool's level too.
    /// `None` where the point belongs to no system.
    pub(super) fn liquid_at(&self, x: Fixed, z: Fixed) -> Option<(i32, Liquid)> {
        let wet = self.sim.liquids.under_cut(x.0, z.0)?;
        Some((i32::from(wet.level) * HEIGHT_UNIT.0, wet.liquid))
    }

    /// The drag of the liquid the object at `index` is in: the liquid's record's, and the
    /// air's for no liquid. `None` for an object in no liquid.
    pub(super) fn liquid_drag(&self, index: usize) -> Option<i32> {
        let soak = self.sim.objects[index].soak;
        soak.in_liquid.then(|| {
            soak.liquid
                .map_or(NO_LIQUID_DRAG, |liquid| Record::of(liquid).drag)
        })
    }

    /// How far the bottom of the box of the object at `index` is below the liquid it floats
    /// in (the third step of settling a moved object's velocity): for a
    /// [`Flags::FLOATS`] object in a liquid, where its x and z have one, and only when the
    /// bottom is below the level.
    pub(super) fn sunk(&self, index: usize) -> Option<i32> {
        let object = &self.sim.objects[index];
        if !object.flags.contains(Flags::FLOATS) || !object.soak.in_liquid {
            return None;
        }
        let [x, y, z] = object.pose.position;
        let (level, _) = self.liquid_at(x, z)?;
        let bottom = y.0.wrapping_add(object.bounds.lowest[1].0);
        (bottom < level).then(|| level.wrapping_sub(bottom))
    }

    /// The object at `index` and everything below it, the object first and each child
    /// before its next sibling.
    pub(super) fn tree(&self, index: usize) -> Vec<usize> {
        let mut found = Vec::new();
        let mut waiting = vec![index];
        while let Some(at) = waiting.pop() {
            found.push(at);
            let below = self.sim.objects[at].children.iter().rev();
            waiting.extend(below.map(|child| child.index()));
        }
        found
    }

    /// The liquid test, for an object with no parent that is not
    /// [`Flags::IGNORES_LIQUID`].
    ///
    /// When the bottom of the object's box is below the level of a liquid that is not 0,
    /// the object goes under and the liquid's staying routine runs. Otherwise an object
    /// that was in a liquid leaves it and casts its shadow again. On the way in and out it
    /// makes a ring of splashes.
    pub(super) fn liquid_test(&mut self, index: usize, tables: &Tables<'_>) {
        let object = &self.sim.objects[index];
        if object.parent.is_some() || object.flags.contains(Flags::IGNORES_LIQUID) {
            return;
        }
        let [x, _, z] = object.pose.position;
        let bottom = object.world.translation()[1].wrapping_add(object.bounds.lowest[1].0);
        let under = self
            .liquid_at(x, z)
            .filter(|(level, _)| *level != 0 && bottom < *level);
        let was_in = object.soak.in_liquid;
        let kind = object.kind;
        if let Some((level, liquid)) = under {
            self.go_under(index, level, liquid, tables);
            if !was_in {
                if !matches!(kind, Kind::Drop(_)) {
                    self.play(entering_sample(liquid), index);
                }
                if let (Some(x), Some(z)) = (Self::whole_point(x.0), Self::whole_point(z.0)) {
                    self.sim.liquids.raise(x, z, STIRRED_ENTERING);
                }
                self.splash_round(index, level, tables);
            }
            if let Some(staying) = Record::of(liquid).staying {
                self.stay_in(index, staying);
            }
        } else if was_in {
            self.sim.objects[index].shadow = Shadow::Cast;
            for at in self.tree(index) {
                self.sim.objects[at].soak.in_liquid = false;
            }
            let level = self.liquid_at(x, z).map_or(0, |(level, _)| level);
            self.splash_round(index, level, tables);
        }
    }

    /// The ring of splashes of an object on its way into or out of a liquid: one splash
    /// for an object whose reach is a quarter of a map point or less, and otherwise 12 and
    /// one more for each map point of its reach doubled, at even turns about the object, a
    /// quarter of the width and depth of its box out. A splash of the liquid the object was
    /// last in is made at `level` at each of those places that is in a liquid.
    fn splash_round(&mut self, index: usize, level: i32, tables: &Tables<'_>) {
        const SMALL: i32 = 16_384;
        const DEGREES: i32 = 360;
        let object = &self.sim.objects[index];
        let Some(liquid) = object.soak.liquid else {
            return;
        };
        let reach = object.reaches.sphere.0;
        let count = if reach <= SMALL {
            1
        } else {
            12 + (reach.wrapping_mul(2) >> 16)
        };
        let step = (DEGREES / count.max(1)) * i32::TURN / DEGREES % i32::TURN;
        let bounds = object.bounds;
        let span = |axis: usize| bounds.highest[axis].0.wrapping_sub(bounds.lowest[axis].0);
        let radius = span(0).wrapping_add(span(2)) >> 2;
        let [x, _, z] = object.world.translation();
        for turn in 0..count {
            let angle = i16::try_from(turn * step % i32::TURN).unwrap_or(0);
            let (across, along) = turned_about_y((0, Fixed::ONE.0), angle, tables.trig);
            let at = [
                x.wrapping_add(float_term(across, radius)),
                level,
                z.wrapping_add(float_term(along, radius)),
            ];
            let wet = self
                .liquid_at(Fixed(at[0]), Fixed(at[2]))
                .is_some_and(|(level, _)| level != 0);
            if wet && let Some(splash) = self.make_splash(Some(liquid)) {
                self.send_effect(splash, at, [0; 3]);
            }
        }
    }

    /// Each object of the tree at `index` whose box is below `level` is in the liquid,
    /// throws off pieces of it for a while, and gets the liquid's entering routine. The
    /// walk reads what is below an object once that object's routine has run, so the parts
    /// of a tank that quicksand has broken up are not walked. In any liquid but acid the
    /// object at the top loses its shadow when it has a model. A tank in quicksand shuts its
    /// owner out of the system at its world x and z.
    fn go_under(&mut self, index: usize, level: i32, liquid: Liquid, tables: &Tables<'_>) {
        let top = &mut self.sim.objects[index];
        if top.model.is_some() && liquid != Liquid::Acid {
            top.shadow = Shadow::Taken;
        }
        let mut waiting = vec![index];
        while let Some(at) = waiting.pop() {
            let object = &mut self.sim.objects[at];
            let bottom = object.world.translation()[1].wrapping_add(object.bounds.lowest[1].0);
            if !object.gone && bottom < level {
                object.soak.in_liquid = true;
                object.flags.insert(Flags::SHEDS_PIECES);
                object.soak.pieces = if object.kind.is_sheep() {
                    SHEEP_PIECES
                } else {
                    PIECES
                };
                object.soak.liquid = Some(liquid);
                self.enter(at, Record::of(liquid).entering, tables);
                if liquid == Liquid::Quicksand {
                    self.shut_owner_out(at);
                }
            }
            let below = self.sim.objects[at].children.iter().rev();
            waiting.extend(below.map(|child| child.index()));
        }
    }

    /// Shuts the owner of the object at `index`, when it is a tank, out of the liquid
    /// system at its world x and z.
    fn shut_owner_out(&mut self, index: usize) {
        let object = &self.sim.objects[index];
        if object.kind != Kind::Tank {
            return;
        }
        let [x, _, z] = object.world.translation();
        let owner = object.owner;
        let system = self.sim.liquids.under_cut(x, z);
        if let (Some(wet), Some(owner)) = (system, owner) {
            self.shut_liquid(wet.system, owner);
        }
    }

    /// The tank that the part at `part` is on, when it is on one.
    pub(super) fn tank_of(&self, part: usize) -> Option<usize> {
        let parent = self.sim.objects[part].parent?.index();
        (self.sim.objects[parent].kind == Kind::Tank).then_some(parent)
    }

    /// Marks the tank the part at `part` is on as [`PowerUps::MUDDY`], or clears the mark.
    fn mark_muddy(&mut self, part: usize, muddy: bool) {
        let tank = self.tank_of(part).and_then(|tank| self.driver_at(tank));
        if let Some(driver) = tank {
            driver.power.bits.set(PowerUps::MUDDY, muddy);
        }
    }

    /// The entering routine of a liquid for one object.
    ///
    /// A liquid that [`Entering::Scalds`] destroys a black sheep. One that
    /// [`Entering::Washes`] gives a part that is slowed its speed back, with the plain
    /// shade and [`Sample::WASHED`]. Mud halves the speed of wheels and of a weapon. Oil
    /// takes away [`Flags::FIREPROOF`]. Quicksand takes the wheels off a tank and destroys
    /// them, and destroys any other object that has no parent and nothing below it. A tank
    /// with no weapon among its parts stops its engines first.
    pub(super) fn enter(&mut self, index: usize, entering: Entering, tables: &Tables<'_>) {
        let object = &self.sim.objects[index];
        let part = match object.kind {
            Kind::Part(part) => Some(part.kind()),
            _ => None,
        };
        let factor = object.marks.factor;
        match entering {
            Entering::Scalds => {
                if matches!(object.kind, Kind::Sheep(sheep) if sheep.blackness == Sheep::BLACK) {
                    self.destroy(index);
                }
            }
            Entering::Washes => {
                if part.is_some() && factor < Fixed::ONE {
                    self.shade(index, ShadeTable::Plain);
                    self.mark_muddy(index, false);
                    self.sim.objects[index].marks.factor = Fixed::ONE;
                    self.play(Sample::WASHED, index);
                }
            }
            Entering::Muddies => {
                if matches!(part, Some(PartKind::Wheels | PartKind::Weapon)) && factor == Fixed::ONE {
                    self.mark_muddy(index, true);
                    self.sim.objects[index].marks.factor = SLOWED;
                }
            }
            Entering::Soaks => self.sim.objects[index].flags.remove(Flags::FIREPROOF),
            Entering::Swallows => {
                if object.kind == Kind::Tank {
                    if let Some(wheels) = self.wheels_of_tank(index) {
                        let armed = object.parts().iter().any(|part| {
                            matches!(self.sim.objects[part.index()].kind, Kind::Part(Part::Weapon(_)))
                        });
                        if !armed {
                            self.stop_engines(index);
                        }
                        self.take_off(index, wheels, tables.trig);
                        self.destroy(wheels);
                    }
                } else if object.parent.is_none() && object.children.is_empty() {
                    self.destroy(index);
                }
            }
        }
    }

    /// The staying routine of a liquid, for the top object of a tree in it.
    ///
    /// Lava sets every object of the tree that is not burning on fire,
    /// and one step in ten makes quick smoke over the top of the object's box, rising a
    /// fifth of a map point a step. Acid draws its random number too, for a maker that
    /// makes nothing five steps in ten.
    fn stay_in(&mut self, index: usize, staying: Staying) {
        if staying == Staying::Burns {
            for at in self.tree(index) {
                if !self.sim.objects[at].flags.contains(Flags::BURNING) {
                    self.set_burning(at, LAVA_FIRE);
                }
            }
        }
        let drawn = self.sim.random.below(TEN);
        if staying == Staying::Burns
            && drawn > 8
            && let Some(smoke) = self.make_smoke(Smoke::Quick)
        {
            let object = &self.sim.objects[index];
            let [x, y, z] = object.pose.position.map(|part| part.0);
            let over = y.wrapping_add(object.bounds.highest[1].0);
            self.send_effect(smoke, [x, over, z], [0, LAVA_SMOKE_RISE, 0]);
        }
    }

    /// Sets shade table `table` on the object at `index` and everything below it, and on the
    /// siblings after it and what is below them.
    pub(super) fn shade(&mut self, index: usize, table: ShadeTable) {
        let siblings = self.sim.objects[index].parent.map_or_else(Vec::new, |parent| {
            let listed = &self.sim.objects[parent.index()].children;
            let after = listed.iter().skip_while(|child| child.index() != index).skip(1);
            after.map(|child| child.index()).collect()
        });
        for top in std::iter::once(index).chain(siblings) {
            for at in self.tree(top) {
                self.sim.objects[at].shade_row = Some(table.number());
            }
        }
    }
}
