//! Stacking two parts: a new tank from two loose parts, or one more part on a
//! tank nobody owns, with the making of a tank and the putting of a part on
//! one.

use tt_formats::Fixed;
use tt_formats::era::EraSet;
use tt_formats::objects::{Part, PartKind};
use tt_formats::trig::TrigTable;

use super::hang::half;
use super::{Tables, World};
use crate::object::{Flags, Kind, Object, ObjectNumber, PartBits, Pose, Side};
use crate::sound::Sample;

/// The record of the mass table that holds the weight of a tank with no parts.
const TANK_MASS: usize = 980;

/// The era number that matches every other, which a new tank has until a part is put on it.
pub(super) const ANY_ERA: u8 = 5;

/// Whether two era numbers match: they are equal, or either is 5.
fn eras_match(a: u8, b: u8) -> bool {
    a == b || a == ANY_ERA || b == ANY_ERA
}

/// What stacking reads of a part.
#[derive(Debug, Clone, Copy)]
struct Stacked {
    index: usize,
    part: Part,
    kind: PartKind,
    loose: bool,
    marked: bool,
}

impl World {
    /// Whether the object at `x` sits wholly above the one at `y`: its y as
    /// `y` sees it, less half its reach along its y axis, is above half the
    /// reach of `y` along its own.
    fn sits_above(&self, x: usize, y: usize, trig: &TrigTable) -> bool {
        let [_, height, _] = self.seen(x, Some(y), trig).translation();
        let (upper, lower) = (&self.sim.objects[x], &self.sim.objects[y]);
        height.wrapping_sub(half(upper.reaches.along)) > half(lower.reaches.along)
    }

    fn stacked(&self, index: usize) -> Option<Stacked> {
        let object = &self.sim.objects[index];
        let Kind::Part(part) = object.kind else {
            return None;
        };
        Some(Stacked {
            index,
            part,
            kind: part.kind(),
            loose: object.parent.is_none(),
            marked: object.marks.bits.contains(PartBits::STEER_WAIT),
        })
    }

    /// A part's era: the era table's for wheels, an engine or a weapon, and
    /// for a radar dish the era of its player. A dish of a player the level does not have
    /// counts as shared.
    pub(super) fn era_of(&self, part: Part, tables: &Tables<'_>) -> u8 {
        const SHARED: u8 = 4;
        let of_player = |player: u8| self.sim.player_eras.get(usize::from(player)).copied().flatten();
        let set = match part {
            Part::Radar(player) => of_player(player),
            other => tables.eras.set_of(other),
        };
        set.map_or(SHARED, EraSet::raw)
    }

    /// The era of the tank at `tank`, or [`ANY_ERA`] for a tank with none yet.
    pub(super) fn tank_era(&self, tank: usize) -> u8 {
        let driver = ObjectNumber::new(tank).and_then(|tank| self.driver(tank));
        driver.and_then(|driver| driver.era).map_or(ANY_ERA, EraSet::raw)
    }

    /// Stacks the parts at `p` and `q` when one sits wholly above the other,
    /// and says whether it did.
    ///
    /// A loose engine on loose wheels, or a loose weapon on a loose engine when neither is
    /// waiting to steer ([`PartBits::STEER_WAIT`]), becomes a new tank when their eras
    /// match, the lower part going on first. Otherwise a loose part that is not wheels
    /// goes on the tank whose top part it sits on, when neither part is waiting to steer,
    /// it is not an engine on a weapon, nobody owns the tank and the eras match. Once the
    /// upper part is on, the tank's box is filled again and [`Sample::PART_FITTED`] plays,
    /// except for a radar dish on a tank its weapons overload.
    pub(super) fn stack(&mut self, p: usize, q: usize, tables: &Tables<'_>) -> bool {
        let trig = tables.trig;
        let (upper, lower) = if self.sits_above(p, q, trig) {
            (p, q)
        } else if self.sits_above(q, p, trig) {
            (q, p)
        } else {
            return false;
        };
        let (Some(upper), Some(lower)) = (self.stacked(upper), self.stacked(lower)) else {
            return false;
        };
        let unmarked = !upper.marked && !lower.marked;
        let starts_a_tank = upper.loose
            && lower.loose
            && match (upper.kind, lower.kind) {
                (PartKind::Engine, PartKind::Wheels) => true,
                (PartKind::Weapon, PartKind::Engine) => unmarked,
                _ => false,
            };
        let tank = if starts_a_tank {
            let matched = eras_match(self.era_of(upper.part, tables), self.era_of(lower.part, tables));
            let made = matched
                .then(|| self.make_tank(self.sim.objects[lower.index].pose, tables))
                .flatten();
            let Some(tank) = made else {
                return false;
            };
            self.put_on(tank.index(), lower.index, tables);
            tank.index()
        } else {
            let Some(tank) = self.takes_on_top(upper, lower, tables) else {
                return false;
            };
            tank
        };
        let on = self.put_on(tank, upper.index, tables);
        if on {
            self.refill_tank_box(tank);
            let (power, load) = self.power_and_load(tank);
            if upper.kind != PartKind::Radar || load <= power {
                self.play(Sample::PART_FITTED, upper.index);
            }
        }
        on || starts_a_tank
    }

    /// The tank that takes the loose part `upper` on top of its part `lower`, when it does.
    fn takes_on_top(&self, upper: Stacked, lower: Stacked, tables: &Tables<'_>) -> Option<usize> {
        let fits = upper.loose && upper.kind != PartKind::Wheels && !upper.marked && !lower.marked;
        let engine_on_weapon = upper.kind == PartKind::Engine && lower.kind == PartKind::Weapon;
        let tank = self.sim.objects[lower.index]
            .parent
            .filter(|_| fits && !engine_on_weapon)?;
        let onto = &self.sim.objects[tank.index()];
        let on_top = onto.parts().last().map(|top| top.index()) == Some(lower.index);
        let free = onto.kind == Kind::Tank && on_top && onto.owner.is_none();
        let era = self.tank_era(tank.index());
        (free && eras_match(self.era_of(upper.part, tables), era)).then_some(tank.index())
    }

    /// Makes a tank with no parts at `pose`: it has no model, nobody's side, the weight of
    /// a bare tank and a box of zeros, and starts in the air. `None` when the world is
    /// full.
    pub(crate) fn make_tank(&mut self, pose: Pose, tables: &Tables<'_>) -> Option<ObjectNumber> {
        let weight = tables.masses.records().get(TANK_MASS);
        let tank = Object {
            flags: Flags::TANK,
            side: Side::Nobody,
            aloft: true,
            weight: weight.map_or(Fixed::ZERO, |mass| mass.0),
            ..Object::new(Kind::Tank, pose)
        };
        let number = self.add(tank, tables.trig)?;
        self.add_tank(number);
        Some(number)
    }
}
