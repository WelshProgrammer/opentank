//! The tally at a level's end that the score sheet reads, and the counts it
//! takes from the level's set-up and its part-o-matics.

use crate::machine::Sheep;
use crate::object::{Flags, Kind};

use super::{CAMPAIGN_PLAYER, World};

/// The bonus for each live tank of the keyboard player, and for each live white sheep.
const TANK_POINTS: u16 = 50;
const SHEEP_POINTS: u16 = 100;

/// What the tally finds, each a 16-bit count as the original keeps it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Tally {
    /// The strength of the keyboard player's hopper, written only when a live part-o-matic
    /// of the keyboard player is found, and otherwise 0.
    pub hopper: u16,
    /// 100 for each live sheep that is not black, whoever's side it is on.
    pub sheep: u16,
    /// 50 for each live tank of the keyboard player.
    pub tanks: u16,
}

impl World {
    /// The tally the level's end takes: every object not destroyed, by its kind. A tank of
    /// the keyboard player adds 50 to the tanks, a sheep that is not black 100 to the
    /// sheep, and a part-o-matic of the keyboard player sets the hopper.
    #[must_use]
    pub fn tally(&self) -> Tally {
        let mut tally = Tally::default();
        let live = self
            .sim
            .objects
            .iter()
            .filter(|object| !object.gone && !object.flags.contains(Flags::DESTROYED));
        for object in live {
            match object.kind {
                Kind::Tank if object.owner == Some(CAMPAIGN_PLAYER) => {
                    tally.tanks = tally.tanks.wrapping_add(TANK_POINTS);
                }
                Kind::Sheep(sheep) if sheep.blackness != Sheep::BLACK => {
                    tally.sheep = tally.sheep.wrapping_add(SHEEP_POINTS);
                }
                Kind::Machine(machine) if machine.owner == CAMPAIGN_PLAYER => {
                    tally.hopper = self.hopper(CAMPAIGN_PLAYER).cast_unsigned();
                }
                _ => {}
            }
        }
        tally
    }

    /// The ordinary white sheep the level's set-up made, those that start neither tired,
    /// infected nor black, as a byte.
    #[must_use]
    pub fn white_sheep_made(&self) -> u8 {
        self.sim.white_sheep_made
    }

    /// One more white sheep made by the level's set-up.
    pub(crate) fn count_white_sheep(&mut self) {
        self.sim.white_sheep_made = self.sim.white_sheep_made.wrapping_add(1);
    }

    /// The things the part-o-matics have built since the level's set-up, every player's,
    /// as the 16-bit count each build adds to.
    #[must_use]
    pub fn builds(&self) -> u16 {
        self.sim.builds
    }
}
