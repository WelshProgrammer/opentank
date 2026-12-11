//! What a save holds of a world: every value that play writes and a later step reads.

use serde::{Deserialize, Serialize};

use super::state::{Local, Sim};
use super::{Pointer, World, group};
use crate::local::selection::Selection;
use crate::object::ObjectNumber;

/// The play values of a world, which a load puts over a freshly set-up world of the same
/// level: what a step reads and writes, less what the set-up fixes, plus the local seat's
/// pointer, chosen tanks and groups.
///
/// The players' colours and eras, the game's setting and the white sheep come from the
/// set-up. Cheat mode is kept beside these values ([`World::cheat_mode`],
/// [`World::set_cheat_mode`]). What only the drawing, the panel or the sound reads is left
/// out, from the score pop-ups and waiting sounds to the radar's blinks, so the screen
/// shows none of it until the drawing has run again.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Saved {
    sim: Sim,
    pointer: Pointer,
    selection: Selection,
    groups: [Vec<ObjectNumber>; group::SLOTS],
}

impl World {
    /// The play values of the world, for a save.
    #[must_use]
    pub fn save(&self) -> Saved {
        let local = &self.local;
        Saved {
            sim: self.sim.for_save(),
            pointer: local.pointer.clone(),
            selection: local.selection.clone(),
            groups: local.groups.clone(),
        }
    }

    /// Puts the play values of `saved` over the world, which is the world of the level the
    /// save was made on as its set-up left it. The values the save leaves out start as the
    /// set-up left them, apart from what the drawing keeps of the name under the pointer,
    /// the panel's picture window and the radar's blinks, which go back to none.
    pub fn load(&mut self, saved: Saved) {
        let Saved {
            sim,
            pointer,
            selection,
            groups,
        } = saved;
        self.sim = self.sim.loaded(sim);
        self.local = Local {
            speech: std::mem::take(&mut self.local.speech),
            pointer,
            selection,
            groups,
            ..Local::default()
        };
        self.local.heard = (self.local.sounds.len(), self.local.speech.spoken().len());
    }
}
