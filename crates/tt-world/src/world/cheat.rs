//! The tanks of given parts that work cheats, from a table of 8 records the original fills
//! as each level is set up.

use tt_formats::objects::TypeNumber;

use super::World;
use crate::armour::Shares;

/// The parts of each record's tank, bottom up, as the model numbers of their instances.
const RECORDS: [&[u16]; 8] = [
    &[0, 8, 9, 10],
    &[0, 10, 37, 37, 37],
    &[283, 294, 295, 296],
    &[422, 433, 434, 435],
    &[422, 433, 434, 49],
    &[422, 433, 434, 183],
    &[422, 433, 434, 321],
    &[422, 433, 434, 464],
];

/// The record whose cheat doubles the stone age row of the armour table.
const ARMOUR: usize = 0;

/// The record whose done flag lets the stone age flamethrower throw flames.
const FLAMES: usize = 1;

/// The records whose routine puts up a line naming the cheat. Those of records 4 to 7 do
/// nothing.
const SHOWN: usize = 4;

/// The cheats of a level and the armour table they change.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub(crate) struct Cheats {
    /// The done flag of each record, all clear as each level is set up.
    done: [bool; RECORDS.len()],
    /// The records whose line went up since the step began.
    shown: Vec<u8>,
    /// The armour table, filled again as each level is set up (before the
    /// level's objects are made) and changed by the level's cheats.
    pub(crate) shares: Shares,
}

impl Cheats {
    /// Forgets the lines put up on the step before, but on the first step those put up
    /// while the level was set up, which stay listed for it.
    pub(super) fn start_step(&mut self, in_play: bool) {
        if in_play {
            self.shown.clear();
        }
    }

    /// Whether the stone age flamethrower throws flames, which its cheat turns on.
    pub(super) fn flames(&self) -> bool {
        self.done[FLAMES]
    }
}

impl World {
    /// Looks at the tank at `tank` for a cheat: a tank whose parts' models, bottom up, are
    /// exactly those of a record works that record's cheat, once a level, whoever owns it.
    ///
    /// Record 0 doubles the stone age armour ([`Shares::double_stone_age`]), record 1 lets
    /// the stone age flamethrower throw flames, and records 0 to 3 put up a line naming the
    /// cheat.
    pub(super) fn look_for_cheat(&mut self, tank: usize) {
        let models: Vec<Option<u16>> = self.sim.objects[tank]
            .parts()
            .iter()
            .map(|part| self.sim.objects[part.index()].model.map(TypeNumber::get))
            .collect();
        let matches = |record: &&[u16]| {
            record.len() == models.len()
                && record
                    .iter()
                    .zip(&models)
                    .all(|(wanted, model)| *model == Some(*wanted))
        };
        let Some(record) = RECORDS.iter().position(matches) else {
            return;
        };
        if self.sim.cheats.done[record] {
            return;
        }
        self.sim.cheats.done[record] = true;
        if record == ARMOUR {
            self.sim.cheats.shares.double_stone_age();
        }
        if record < SHOWN {
            self.sim.cheats.shown.extend(u8::try_from(record));
        }
    }

    /// The records of the cheats whose line went up in the last step, in order, with
    /// those of the level's set-up listed until the first step ends.
    #[must_use]
    pub fn cheats_shown(&self) -> &[u8] {
        &self.sim.cheats.shown
    }

    /// The armour table as the level's cheats have left it.
    #[must_use]
    #[cfg(test)]
    pub(crate) fn armour_shares(&self) -> Shares {
        self.sim.cheats.shares
    }
}
