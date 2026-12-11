//! A tank's power-ups as its step runs them down, what each pickup does to
//! the tank that uses it, and the tank's rank.

use tt_formats::Fixed;
use tt_formats::objects::{HitPoints, PartKind};
use tt_formats::pickup::PickupType;

use super::wet::SLOWED;
use super::{LOCAL_PLAYER, NO_OWNER, Tables, World};
use crate::drive::power::{PowerUps, Timed, shot_strength};
use crate::effect::{EffectFlags, Growth, Sort, model, picture};
use crate::local::panel::PanelCall;
use crate::marker::MarkerAnimation;
use crate::object::{Kind, ObjectNumber};
use crate::shade::ShadeTable;
use crate::sound::Sample;
use tt_maths::Matrix;

/// The shield a tank shield pickup gives every part of a tank.
const SHIELD: i16 = 1_024;

/// The pickup type whose model and picture animation the mark over a tank shows for each
/// power-up, and the mark's y and z.
const fn mark_of(timed: Timed) -> (PickupType, i32, i32) {
    match timed {
        Timed::Slowed => (PickupType::SlowDown, 65_536, 131_072),
        Timed::PowerUp => (PickupType::TripleDamage, 131_072, 65_536),
        Timed::Ceasefire => (PickupType::Pacify, 65_536, 196_608),
    }
}

/// What a pickup does to the tank that uses it: one variant for each of the eight
/// [`PickupType`]s that do something to a tank, named as the type is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PickupEffect {
    /// The tank is slowed.
    SlowDown,
    /// Every part gets its full strength back.
    IncreaseTankHealth,
    /// The tank's rank goes up.
    GainExperience,
    /// The tank's shots are powered up ([`PowerUps::POWER_UP`]).
    TripleDamage,
    /// Every part gets a shield.
    TankShield,
    /// The tank gives up its attacks.
    Pacify,
    /// The tank's rank goes down.
    LoseExperience,
    /// A repair, and slowing, the ceasefire and mud end.
    RepairAll,
}

impl PickupEffect {
    /// The effect of a pickup of type `kind` on a tank. The part-o-matic's four types, and
    /// any type the game does not know, do nothing to a tank.
    #[must_use]
    pub fn of(kind: PickupType) -> Option<Self> {
        match kind {
            PickupType::SlowDown => Some(Self::SlowDown),
            PickupType::IncreaseTankHealth => Some(Self::IncreaseTankHealth),
            PickupType::GainExperience => Some(Self::GainExperience),
            PickupType::TripleDamage => Some(Self::TripleDamage),
            PickupType::TankShield => Some(Self::TankShield),
            PickupType::Pacify => Some(Self::Pacify),
            PickupType::LoseExperience => Some(Self::LoseExperience),
            PickupType::RepairAll => Some(Self::RepairAll),
            PickupType::PartoFrenzy
            | PickupType::Freeze
            | PickupType::PartoShield
            | PickupType::PartoHealth
            | PickupType::Other(_) => None,
        }
    }
}

impl World {
    /// The strength of the shots of the tank that is object `tank`.
    #[must_use]
    pub(crate) fn shot_strength(&self, tank: ObjectNumber) -> Option<i32> {
        let driver = self.driver(tank)?;
        Some(shot_strength(driver.rank.rank, driver.power.bits))
    }

    /// The wheels and weapons among the parts of the tank at `tank`.
    fn slowable(&self, tank: usize) -> Vec<usize> {
        let slowable = |part: &&ObjectNumber| {
            let kind = self.sim.objects[part.index()].kind;
            matches!(kind, Kind::Part(part) if matches!(part.kind(), PartKind::Wheels | PartKind::Weapon))
        };
        let parts = self.sim.objects[tank].parts().iter().filter(slowable);
        parts.map(|part| part.index()).collect()
    }

    /// Gives every wheels and weapon of the tank at `tank` whose speed is `from` the
    /// speed `to`.
    fn set_speed(&mut self, tank: usize, from: impl Fn(Fixed) -> bool, to: Fixed) {
        for part in self.slowable(tank) {
            let marks = &mut self.sim.objects[part].marks;
            if from(marks.factor) {
                marks.factor = to;
            }
        }
    }

    /// The power-up timers of a tank's step.
    ///
    /// Each running power-up, in the order of [`Timed::ALL`], counts down a step and keeps
    /// the tank shaded in its colour. When it runs out it ends, its mark goes and the tank
    /// is shaded plain again; slowed wheels and weapons get their speed back. A tank nobody
    /// owns shows no marks, and an owned tank that lost its mark gets one again. Then a
    /// [`PowerUps::CURE`] ends the slowing, the ceasefire and the mud.
    pub(super) fn run_power_ups(&mut self, tank: usize) {
        let Some(driver) = self.driver_at(tank) else {
            return;
        };
        if driver.power.bits.is_empty() {
            return;
        }
        for timed in Timed::ALL {
            let Some(driver) = self
                .driver_at(tank)
                .filter(|driver| driver.power.bits.contains(timed.bit()))
            else {
                continue;
            };
            let (left, mark) = (driver.power.steps_left(timed), driver.power.mark(timed));
            let unowned = self.sim.objects[tank].owner.is_none_or(|owner| owner == NO_OWNER);
            if unowned {
                self.free_mark(tank, timed);
            } else if mark.is_none() {
                self.make_mark(tank, timed, left);
            }
            let Some(driver) = self.driver_at(tank) else {
                continue;
            };
            if left != 0 {
                driver.power.set_steps(timed, left - 1);
                self.shade(tank, timed.shade_table());
            } else {
                driver.power.bits.remove(timed.bit());
                self.free_mark(tank, timed);
                self.shade(tank, ShadeTable::Plain);
                if timed == Timed::Slowed {
                    self.set_speed(tank, |speed| speed < Fixed::ONE, Fixed::ONE);
                }
            }
        }
        if let Some(driver) = self
            .driver_at(tank)
            .filter(|driver| driver.power.bits.contains(PowerUps::CURE))
        {
            driver.power.set_steps(Timed::Slowed, 0);
            driver.power.set_steps(Timed::Ceasefire, 0);
            driver.power.bits.remove(PowerUps::CURE | PowerUps::MUDDY);
            self.shade(tank, ShadeTable::Plain);
        }
    }

    /// Makes the mark over the tank at `tank` for `timed`, to last `life` steps: the
    /// pickup's model, riding on the tank's last part, kept out of view and with no shadow.
    fn make_mark(&mut self, tank: usize, timed: Timed, life: u16) {
        let (pickup, y, z) = mark_of(timed);
        let last = self.sim.objects[tank].parts().last().copied();
        let Some(made) = model::pickup(pickup).and_then(|model| self.make_model(model, life, last)) else {
            return;
        };
        let one = Fixed::ONE.0;
        self.change_effect(made, |effect| {
            effect.flags.insert(EffectFlags::KEPT_OUT_OF_VIEW);
            if let Some(number) = picture::pickup(pickup) {
                effect.show_picture(number);
            }
            effect.no_shadow = true;
            if let Sort::Model(model) = &mut effect.sort {
                model.growth = Some(Growth {
                    matrix: Matrix::new([[one, 0, 0, 0], [0, one, 0, y], [0, 0, one, z]]),
                    rate: 0,
                });
            }
        });
        if let Some(driver) = self.driver_at(tank) {
            driver.power.set_mark(timed, Some(made));
        }
    }

    /// Frees the mark over the tank at `tank` for `timed`, when it has one.
    fn free_mark(&mut self, tank: usize, timed: Timed) {
        let Some(driver) = self.driver_at(tank) else {
            return;
        };
        if let Some(mark) = driver.power.mark(timed) {
            driver.power.set_mark(timed, None);
            self.sim.effects.queue(mark);
        }
    }

    /// The rank of a tank nobody owns, which drops to 0 once its count has run down.
    pub(super) fn run_rank(&mut self, tank: usize) {
        let unowned = self.sim.objects[tank].owner.is_none_or(|owner| owner == NO_OWNER);
        if let Some(driver) = self.driver_at(tank).filter(|_| unowned) {
            if driver.rank.count > 0 {
                driver.rank.count -= 1;
            } else {
                driver.rank.set(0);
            }
        }
    }

    /// Repairs the tank at `tank`: every part of it gets the strength its type has in the
    /// table of strengths, and the panel is told.
    fn repair(&mut self, tank: usize, tables: &Tables<'_>) {
        for part in self.sim.objects[tank].parts().to_vec() {
            let part = &mut self.sim.objects[part.index()];
            if let Some(number) = part.type_number {
                let HitPoints(full) = *tables.hit_points.get(number);
                part.strength = full;
            }
        }
        self.tell_panel(PanelCall::Refresh);
    }

    /// Gives the tank at `tank` what a pickup of `effect` does.
    ///
    /// A timed pickup that is not already running first puts a mark over the tank for
    /// [`Timed::STEPS`] steps. A change of rank goes on to [`World::rank_changed`].
    pub(super) fn power_up(&mut self, tank: usize, effect: PickupEffect, tables: &Tables<'_>) {
        let timed = match effect {
            PickupEffect::SlowDown => Some(Timed::Slowed),
            PickupEffect::TripleDamage => Some(Timed::PowerUp),
            PickupEffect::Pacify => Some(Timed::Ceasefire),
            _ => None,
        };
        let running = |world: &mut Self, timed: Timed| {
            world
                .driver_at(tank)
                .is_some_and(|driver| driver.power.bits.contains(timed.bit()))
        };
        if let Some(timed) = timed
            && !running(self, timed)
        {
            self.make_mark(tank, timed, Timed::STEPS);
        }
        if matches!(effect, PickupEffect::IncreaseTankHealth | PickupEffect::RepairAll) {
            self.repair(tank, tables);
        }
        if effect == PickupEffect::TankShield {
            for part in self.sim.objects[tank].parts().to_vec() {
                self.shield(part.index(), SHIELD, tables);
            }
        }
        if effect == PickupEffect::SlowDown {
            self.shade(tank, Timed::Slowed.shade_table());
            self.set_speed(tank, |speed| speed == Fixed::ONE, SLOWED);
        }
        if effect == PickupEffect::TripleDamage {
            self.shade(tank, Timed::PowerUp.shade_table());
        }
        let Some(driver) = self.driver_at(tank) else {
            return;
        };
        match effect {
            PickupEffect::SlowDown => driver.power.start(Timed::Slowed),
            PickupEffect::TripleDamage => driver.power.start(Timed::PowerUp),
            PickupEffect::Pacify => driver.power.start(Timed::Ceasefire),
            PickupEffect::RepairAll => driver.power.bits.insert(PowerUps::CURE),
            PickupEffect::GainExperience => {
                if driver.rank.raise() {
                    self.rank_changed(tank, true);
                }
            }
            PickupEffect::LoseExperience => {
                if driver.rank.lower() {
                    self.rank_changed(tank, false);
                }
            }
            PickupEffect::IncreaseTankHealth | PickupEffect::TankShield => {}
        }
    }

    /// What follows a change of rank, up or down: a chosen tank shows its new rank on its
    /// radar dish ([`MarkerAnimation::Chosen`]), and the keyboard player's tank plays
    /// [`Sample::RANK_UP`] or [`Sample::RANK_DOWN`].
    pub(super) fn rank_changed(&mut self, tank: usize, up: bool) {
        if ObjectNumber::new(tank).is_some_and(|number| self.local.selection.contains(number)) {
            self.mark_radar(tank, MarkerAnimation::Chosen);
        }
        if self.sim.objects[tank].owner == Some(LOCAL_PLAYER) {
            self.play(if up { Sample::RANK_UP } else { Sample::RANK_DOWN }, tank);
        }
    }
}
