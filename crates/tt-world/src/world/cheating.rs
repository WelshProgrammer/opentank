//! Cheat mode in play: its two keys, what each cheat does, and the doubling of a hit by
//! Stronks and Babanks.

use tt_formats::player::Player;

use super::power::PickupEffect;
use super::{LOCAL_PLAYER, NO_OWNER, Tables, World};
use crate::cheat_mode::{Cheat, CheatMode, Switches};
use crate::object::{Kind, ObjectNumber};
use crate::sound::Sample;

/// What Stronks and Babanks each multiply a hit by.
const DOUBLED: i16 = 2;

impl World {
    /// Cheat mode as the game holds it.
    #[must_use]
    pub fn cheat_mode(&self) -> &CheatMode {
        &self.sim.cheat_mode
    }

    /// Puts `mode` in place of the world's cheat mode, as a quicksave that kept it is loaded.
    pub fn set_cheat_mode(&mut self, mode: CheatMode) {
        self.sim.cheat_mode = mode;
    }

    /// Turns cheat mode on for the game, as `--cheats` does when a level starts.
    pub fn turn_on_cheats(&mut self) {
        self.sim.cheat_mode.turn_on();
    }

    /// The cycle key (Shift with key code 40), which does nothing with cheat mode off.
    pub(super) fn next_cheat(&mut self) {
        if self.sim.cheat_mode.is_on() {
            self.sim.cheat_mode.cycle();
        }
    }

    /// The make key (key code 43 with no modifier): the cheat reached is made, or a switch
    /// turned over, and its name shows. Nothing happens with cheat mode off.
    pub(super) fn make_cheat(&mut self, tables: &Tables<'_>) {
        if !self.sim.cheat_mode.is_on() {
            return;
        }
        let cheat = self.sim.cheat_mode.reached();
        let switched = self.sim.cheat_mode.make();
        tracing::info!(?cheat, ?switched, "a cheat is made");
        let (chosen, every) = (self.chosen_keyboard_tanks(), self.keyboard_tanks());
        match cheat {
            Cheat::InstantWin => {
                self.declare_winner(LOCAL_PLAYER);
                if let Some(movie) = self.movie_of_a_win(LOCAL_PLAYER) {
                    self.sim.script.set_era_movie(movie);
                }
            }
            Cheat::RepairTank => self.give_tanks(chosen, PickupEffect::IncreaseTankHealth, tables),
            Cheat::RepairAllTanks => self.give_tanks(every, PickupEffect::IncreaseTankHealth, tables),
            Cheat::RepairPartOMatic => self.repair_part_o_matic(tables),
            Cheat::PromoteAllTanks => self.give_tanks(every, PickupEffect::GainExperience, tables),
            Cheat::InfiniteFrenzy if switched == Some(true) => self.start_held_frenzy(tables),
            Cheat::PowerUp => self.give_tanks(chosen, PickupEffect::TripleDamage, tables),
            Cheat::Shield => self.give_tanks(chosen, PickupEffect::TankShield, tables),
            Cheat::DisableBeamIn
            | Cheat::Stronks
            | Cheat::Babanks
            | Cheat::InfiniteResources
            | Cheat::InfiniteFrenzy => {}
        }
    }

    /// Every live tank of the player at the keyboard, in the order the tanks were made.
    fn keyboard_tanks(&self) -> Vec<usize> {
        let owned = |tank: &usize| {
            let object = &self.sim.objects[*tank];
            !object.gone && object.owner == Some(LOCAL_PLAYER)
        };
        self.tanks().filter(owned).collect()
    }

    /// The chosen tanks that are live tanks of the player at the keyboard, in the order they
    /// were chosen.
    fn chosen_keyboard_tanks(&self) -> Vec<usize> {
        let owned = |tank: &usize| self.sim.objects[*tank].owner == Some(LOCAL_PLAYER);
        self.chosen_tanks().into_iter().filter(owned).collect()
    }

    /// Gives each of `tanks` what a pickup of `effect` gives the tank that uses it, with the
    /// pickup's sound ([`Sample::PICKUP_USED`] for the repair and the power-up) and no ring
    /// thrown off.
    fn give_tanks(&mut self, tanks: Vec<usize>, effect: PickupEffect, tables: &Tables<'_>) {
        let heard = matches!(
            effect,
            PickupEffect::IncreaseTankHealth | PickupEffect::TripleDamage
        );
        for tank in tanks {
            if heard {
                self.play(Sample::PICKUP_USED, tank);
            }
            self.power_up(tank, effect, tables);
        }
    }

    /// Repairs the keyboard player's part-o-matic: each live piece of the hopper, the ring
    /// and the funnel goes back to the strength a new one starts with, and the machine takes
    /// the least of them. The panel is told the hopper's strength and [`Sample::MENDED_SILENT`]
    /// plays, as for the pickup that repairs a part-o-matic.
    fn repair_part_o_matic(&mut self, tables: &Tables<'_>) {
        let Some(machine) = self.part_o_matic(LOCAL_PLAYER).map(ObjectNumber::index) else {
            return;
        };
        let Some(record) = self.machine_at(machine) else {
            return;
        };
        let mut least: Option<i16> = None;
        for piece in [record.hopper, record.ring, record.funnel].into_iter().flatten() {
            let piece = &mut self.sim.objects[piece.index()];
            if piece.gone {
                continue;
            }
            if let Some(number) = piece.type_number {
                piece.strength = tables.hit_points.get(number).0;
            }
            least = Some(least.map_or(piece.strength, |least| least.min(piece.strength)));
        }
        if let Some(least) = least {
            self.sim.objects[machine].strength = least;
        }
        self.tell_hopper();
        self.play_placed(Sample::MENDED_SILENT, machine);
    }

    /// Starts the frenzy pickup's frenzy in the keyboard player's part-o-matic, with
    /// [`Sample::FRENZY`].
    fn start_held_frenzy(&mut self, tables: &Tables<'_>) {
        if let Some(machine) = self.part_o_matic(LOCAL_PLAYER).map(ObjectNumber::index) {
            self.start_frenzy(machine, tables.trig);
            self.play_placed(Sample::FRENZY, machine);
        }
    }

    /// Whether the part-o-matic of `owner` builds without spending stock.
    pub(super) fn builds_free(&self, owner: Player) -> bool {
        owner == LOCAL_PLAYER && self.sim.cheat_mode.has(Switches::INFINITE_RESOURCES)
    }

    /// Whether the frenzy of the part-o-matic of `owner` is held.
    pub(super) fn holds_frenzy(&self, owner: Player) -> bool {
        owner == LOCAL_PLAYER && self.sim.cheat_mode.has(Switches::INFINITE_FRENZY)
    }

    /// Whether [`TriggerAction::BeamTankIn`](tt_formats::level::TriggerAction::BeamTankIn)
    /// beams no tank in.
    pub(super) fn beams_nothing_in(&self) -> bool {
        self.sim.cheat_mode.has(Switches::NO_BEAM_IN)
    }

    /// What each share of a hit on the object at `index` is multiplied by: 2 by Stronks for
    /// a shot from a keyboard player's tank, 2 by Babanks for a hit on a part of another
    /// player's tank, 4 for both, and 1 with cheat mode off.
    pub(super) fn cheat_scale(&self, index: usize) -> i16 {
        let mut scale = 1;
        if self.sim.keyboard_shot && self.sim.cheat_mode.has(Switches::STRONKS) {
            scale *= DOUBLED;
        }
        let enemy = |tank: usize| {
            self.sim.objects[tank]
                .owner
                .is_some_and(|owner| owner != LOCAL_PLAYER && owner != NO_OWNER)
        };
        let part = matches!(self.sim.objects[index].kind, Kind::Part(_));
        if part && self.sim.cheat_mode.has(Switches::BABANKS) && self.tank_of(index).is_some_and(enemy) {
            scale *= DOUBLED;
        }
        scale
    }

    /// Whether Stronks is on and the tank the part `thrower` is on, when it is on one, is the
    /// keyboard player's.
    pub(super) fn stronks_shot(&self, thrower: Option<ObjectNumber>) -> bool {
        if !self.sim.cheat_mode.has(Switches::STRONKS) {
            return false;
        }
        let tank = thrower.and_then(|thrower| self.tank_of(thrower.index()));
        tank.is_some_and(|tank| self.sim.objects[tank].owner == Some(LOCAL_PLAYER))
    }
}
