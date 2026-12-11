//! The chrome animations of the objects' instances: who starts one and what steps them.

use tt_formats::era::EraSet;
use tt_formats::objects::Part;

use super::{LOCAL_PLAYER, Tables, World};
use crate::chrome::ChromeAnimation;
use crate::object::PartBits;

/// The shield count below which a shield's chrome blinks.
const BLINKS_BELOW: i16 = 40;

impl World {
    /// How many faces the model the object at `index` is shown as has.
    fn face_count(&self, index: usize, tables: &Tables<'_>) -> usize {
        let model = self.sim.objects[index].model;
        model
            .and_then(|number| tables.models.model(number))
            .map_or(0, |model| model.faces().len())
    }

    /// Starts `animation` on the instance of the object at `index`.
    pub(crate) fn start_chrome(&mut self, index: usize, animation: ChromeAnimation, tables: &Tables<'_>) {
        let faces = self.face_count(index, tables);
        self.sim.objects[index].retexture.start(animation, faces);
    }

    /// One drawing pass of the chrome animation of the object at `index`.
    pub(super) fn step_chrome(&mut self, index: usize, tables: &Tables<'_>) {
        let faces = self.face_count(index, tables);
        self.sim.objects[index].retexture.step(faces);
    }

    /// Turns on the chrome of the instance of the object at `index` and nothing more. With
    /// no animation started, the instance runs [`ChromeAnimation::Spread`].
    pub(crate) fn retexture(&mut self, index: usize) {
        self.sim.objects[index].retexture.set(true);
    }

    /// Whether `part` is of the era of the player at the keyboard, which is what lets a
    /// shield show as chrome.
    fn is_of_keyboard_era(&self, part: Part, tables: &Tables<'_>) -> bool {
        let keyboard = self.player_era(LOCAL_PLAYER).map(EraSet::raw);
        keyboard == Some(self.era_of(part, tables))
    }

    /// Spreads chrome over the part at `index` as it gains a shield, when the part is of the
    /// keyboard player's era.
    pub(super) fn chrome_shield(&mut self, index: usize, part: Part, tables: &Tables<'_>) {
        if self.is_of_keyboard_era(part, tables) {
            self.start_chrome(index, ChromeAnimation::Spread, tables);
        }
    }

    /// Runs out the shield of a [`PartBits::SHIELDED`] part at `index`.
    ///
    /// Once the shield is spent the part loses it and, on a part of the keyboard player's
    /// era, the chrome drains. Before that, such a part blinks while its shield is under
    /// [`BLINKS_BELOW`], starting the blink each time the last animation ends. The original
    /// also tests for a shield under 20, which can never pass after the test for 40.
    pub(super) fn end_shield(&mut self, index: usize, part: Part, tables: &Tables<'_>) {
        let marks = self.sim.objects[index].marks;
        if !marks.bits.contains(PartBits::SHIELDED) {
            return;
        }
        let shown = self.is_of_keyboard_era(part, tables);
        if marks.shield <= 0 {
            self.sim.objects[index].marks.bits.remove(PartBits::SHIELDED);
            if shown {
                self.start_chrome(index, ChromeAnimation::Drain, tables);
            }
        } else if shown && self.sim.objects[index].retexture.has_ended() && marks.shield < BLINKS_BELOW {
            self.start_chrome(index, ChromeAnimation::Blink, tables);
        }
    }
}
