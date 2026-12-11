//! A pickup dropped into a part-o-matic, with the flash and the wait a freeze pickup gives
//! every enemy tank.

use tt_formats::Fixed;
use tt_formats::pickup::PickupType;
use tt_formats::player::Player;
use tt_formats::report::Scope;
use tt_formats::trig::TrigTable;

use super::{LOCAL_PLAYER, NO_OWNER, World};
use crate::drawing::BRIGHT_LIT;
use crate::effect::EffectFlags;
use crate::effect::model;
use crate::machine::Machine;
use crate::object::{Flags, Kind, Pickup};
use crate::shade::ShadeTable;
use crate::sound::Sample;

/// The steps a freeze pickup makes every enemy tank wait and flash.
const STUNNED: u16 = 600;

/// What a part-o-matic health pickup adds to the strength of a piece, the strength past
/// which the piece takes the full one, and the full one.
const MEND: i16 = 1_536;
const MENDED_PAST: i16 = 1_024;
const FULL: i16 = 6_144;

/// The shade row of an object that flashes, and the count under which it blinks.
const FLASH_ROW: ShadeTable = ShadeTable::Blue;
const FLASH_BLINKS_UNDER: u16 = 25;

impl World {
    /// A pickup dropped into a part-o-matic, given the machine and the pickup. Every pickup
    /// is used up. A frenzy pickup starts the machine's frenzy, a freeze pickup stuns every
    /// enemy tank, and a part-o-matic health pickup mends the machine, each with its sound;
    /// any other type does nothing more.
    pub(super) fn drop_in(&mut self, machine: usize, pickup: usize, trig: &TrigTable) {
        let (Kind::Machine(record), Kind::Pickup(Pickup { kind, .. })) =
            (self.sim.objects[machine].kind, self.sim.objects[pickup].kind)
        else {
            return;
        };
        self.destroy(pickup);
        match kind {
            PickupType::PartoFrenzy => {
                self.start_frenzy(machine, trig);
                self.play_placed(Sample::FRENZY, machine);
            }
            PickupType::Freeze => {
                self.stun_flash(machine);
                let owned_by_another = |owner: Option<Player>| {
                    owner.is_some_and(|owner| owner != record.owner && owner != NO_OWNER)
                };
                let enemies: Vec<usize> = self.tanks().collect();
                for tank in enemies {
                    if !self.sim.objects[tank].gone && owned_by_another(self.sim.objects[tank].owner) {
                        self.stun(tank, STUNNED);
                    }
                }
                self.play_placed(Sample::STUN, machine);
            }
            PickupType::PartoHealth => {
                self.mend(machine, record);
                self.play_placed(Sample::MENDED_SILENT, pickup);
            }
            PickupType::PartoShield => tt_formats::no_op_id!(
                Scope::Level,
                "pickup type",
                kind.raw(),
                name = kind,
                key = machine,
                stage = "dropped in a part-o-matic",
                pickup,
                machine,
                owner = record.owner.raw()
            ),
            PickupType::Other(raw) => tt_formats::unknown_id!(
                Scope::Level,
                called "pickup type",
                raw,
                key = machine,
                stage = "dropped in a part-o-matic",
                pickup,
                machine,
                owner = record.owner.raw()
            ),
            PickupType::SlowDown
            | PickupType::IncreaseTankHealth
            | PickupType::GainExperience
            | PickupType::TripleDamage
            | PickupType::TankShield
            | PickupType::Pacify
            | PickupType::LoseExperience
            | PickupType::RepairAll => {}
        }
    }

    /// The freeze pickup's flash at the machine: its model growing by 1.5 times a step, drawn
    /// brightly lit and blue, and kept when it leaves the view.
    fn stun_flash(&mut self, machine: usize) {
        const RATE: i32 = 98_304;
        let at = self.sim.objects[machine].world.translation();
        if let Some(made) = self.make_growing(model::FREEZE, Fixed::ONE.0, RATE, 0, 1) {
            self.change_effect(made, |effect| {
                effect.matrix = effect.matrix.with_translation(at);
                effect.drawing = BRIGHT_LIT;
                effect.shade_row = FLASH_ROW.number();
                effect.flags.insert(EffectFlags::KEPT_OUT_OF_VIEW);
            });
        }
    }

    /// The part-o-matic health pickup: the hopper, the funnel and the ring each gain
    /// [`MEND`] of strength, and go to [`FULL`] once that takes them past [`MENDED_PAST`].
    /// The machine takes the least of the three. For the keyboard player's machine the
    /// panel is told the hopper's strength.
    fn mend(&mut self, machine: usize, record: Machine) {
        let mut least = None;
        for piece in [record.hopper, record.funnel, record.ring].into_iter().flatten() {
            let piece = &mut self.sim.objects[piece.index()];
            let mended = piece.strength.wrapping_add(MEND);
            piece.strength = if mended > MENDED_PAST { FULL } else { mended };
            least = Some(least.map_or(piece.strength, |least: i16| least.min(piece.strength)));
        }
        if let Some(least) = least {
            self.sim.objects[machine].strength = least;
        }
        if record.owner == LOCAL_PLAYER {
            self.tell_hopper();
        }
    }

    /// Stops the tank at `tank` for `steps` steps, with each of its parts flashing.
    pub(super) fn stun(&mut self, tank: usize, steps: u16) {
        for part in self.sim.objects[tank].parts().to_vec() {
            self.flash(part.index(), steps);
        }
        if let Some(driver) = self.driver_at(tank) {
            driver.wait_for(steps);
        }
    }

    /// Makes the object at `index` flash blue for `steps` steps, unless it
    /// [`Flags::NEVER_FLASHES`]. One more bit the original sets on the object's instance is
    /// not kept, since nothing reads it.
    pub(super) fn flash(&mut self, index: usize, steps: u16) {
        let object = &mut self.sim.objects[index];
        if object.flags.contains(Flags::NEVER_FLASHES) {
            return;
        }
        object.flags.insert(Flags::FLASHING);
        object.flash = steps;
        object.shade_row = Some(FLASH_ROW.number());
    }

    /// One step of a flash. Under [`FLASH_BLINKS_UNDER`] steps left the object blinks, blue
    /// on odd counts and plain on even ones, and when the count runs out the flash ends.
    pub(super) fn run_flash(&mut self, index: usize) {
        let object = &mut self.sim.objects[index];
        object.flash = object.flash.saturating_sub(1);
        if object.flash == 0 {
            object.flags.remove(Flags::FLASHING);
            object.shade_row = Some(ShadeTable::Plain.number());
        } else if object.flash < FLASH_BLINKS_UNDER {
            object.shade_row = Some(ShadeTable::blue_if(object.flash % 2 == 1).number());
        }
    }
}
