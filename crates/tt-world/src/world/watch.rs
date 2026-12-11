//! The part-o-matic watch and the beaming-in warning, which the world's half of the panel's step
//! runs on every drawn frame, paused or not, whether the panel is shown or not, as its
//! fourth step.

use super::{CAMPAIGN_PLAYER, LOCAL_PLAYER, NO_OWNER, World};
use crate::local::panel::PanelCall;
use crate::object::Kind;
use crate::sound::Sample;

/// The calls the watch waits after its warning before it may sound again.
const WARNING_WAIT: u16 = 200;

/// The rate of the part-o-matic's warning with no hopper strength, and the least it may be.
const WARNING_RATE: u16 = 15_500;
const LEAST_WARNING_RATE: u16 = 11_025;

/// A sample the watch plays on the speech channel, which stops what the channel plays and
/// starts the sample at pan 64 and volume 100.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Warning {
    /// The sample.
    pub sample: Sample,
    /// Its rate, or `None` for the sample's own.
    pub rate: Option<u32>,
}

impl World {
    /// Watches each part-o-matic that has an owner, and a fall tells the panel the keyboard
    /// player's hopper strength. Then, while nothing plays on the speech channel, a tank of
    /// another player beaming in sounds [`Sample::BEAMING_WARNING`].
    ///
    /// The watch takes 1 off the machine's count when that is not 0. When the keyboard
    /// player's hopper strength is below the machine's own strength, signed, the machine's
    /// strength becomes it, and with the count at 0 and nothing playing
    /// [`Sample::MACHINE_WARNING`] sounds and the count becomes 200. Its rate is 15,500
    /// less the hopper strength, worked in 16 bits and raised to 11,025 when lower. So
    /// every part-o-matic's strength follows the keyboard player's hopper strength down.
    pub(crate) fn watch_machines(&mut self) {
        let hopper = self.hopper(CAMPAIGN_PLAYER);
        let mut playing = self.local.speech.is_playing();
        for index in 0..self.sim.objects.len() {
            if self.watch_machine(index, hopper, &mut playing) {
                self.tell_panel(PanelCall::Hopper(hopper));
            }
        }
        let beaming = self.sim.driving.tanks.iter().filter(|(tank, driver)| {
            let owner = tank.and_then(|tank| self.sim.objects.get(tank.index())?.owner);
            driver.beaming_in && owner.is_some_and(|owner| owner != NO_OWNER && owner != LOCAL_PLAYER)
        });
        if beaming.count() > 0 && !playing {
            self.warn(Sample::BEAMING_WARNING, None);
            playing = true;
        }
        self.local.speech.set_playing(playing);
    }

    /// The watch of one part-o-matic, run on the object at `index` when it is a part-o-matic
    /// with an owner, with the keyboard player's hopper strength `hopper`: whether the
    /// strength fell. `playing` says whether the speech channel plays, and becomes true
    /// when the warning sounds.
    pub(super) fn watch_machine(&mut self, index: usize, hopper: i16, playing: &mut bool) -> bool {
        let Kind::Machine(mut record) = self.sim.objects[index].kind else {
            return false;
        };
        if self.sim.objects[index].gone || record.owner == NO_OWNER {
            return false;
        }
        record.warned = record.warned.saturating_sub(1);
        let fell = hopper < self.sim.objects[index].strength;
        if fell {
            self.sim.objects[index].strength = hopper;
            if record.warned == 0 && !*playing {
                let rate = WARNING_RATE
                    .wrapping_sub(hopper.cast_unsigned())
                    .max(LEAST_WARNING_RATE);
                self.warn(Sample::MACHINE_WARNING, Some(u32::from(rate)));
                *playing = true;
                record.warned = WARNING_WAIT;
            }
        }
        self.sim.objects[index].kind = Kind::Machine(record);
        fell
    }

    /// The warnings the watch sounded since they were last taken.
    pub fn take_warnings(&mut self) -> Vec<Warning> {
        std::mem::take(&mut self.local.warnings)
    }

    pub(super) fn warn(&mut self, sample: Sample, rate: Option<u32>) {
        self.local.warnings.push(Warning { sample, rate });
    }
}
