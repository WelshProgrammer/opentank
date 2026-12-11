//! The records a part-o-matic and a sheep carry.

use std::hash::{Hash, Hasher};

use serde::{Deserialize, Deserializer, Serialize, Serializer, de};
use tt_formats::Fixed;
use tt_formats::era::EraNumber;
use tt_formats::player::Player;
use tt_formats::raw::Unknown;

use crate::object::ObjectNumber;

bitflags::bitflags! {
    /// The state of a part-o-matic.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, serde::Serialize, serde::Deserialize)]
    pub struct MachineBits: u8 {
        /// The frenzy. The speed is held at 8 while [`Machine::count`] runs down, and a sheep
        /// on the ring is thrown off it.
        const FRENZY = 1 << 7;
    }
}

bitflags::bitflags! {
    /// How a part-o-matic works through its list, as its level record gives it.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, serde::Serialize, serde::Deserialize)]
    pub struct ListBits: u8 {
        /// The list starts again from its first entry once the last is built.
        const LOOPS = 1 << 0;
        const _ = !0;
    }
}

/// The record of a part-o-matic.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, serde::Serialize, serde::Deserialize)]
pub struct Machine {
    /// The machine's number among those of its level, which picks its list of entries.
    pub number: u8,
    /// The stock, of which each thing built costs 2.
    pub stock: u16,
    /// The machine's ring.
    pub ring: Option<ObjectNumber>,
    /// The machine's hopper.
    pub hopper: Option<ObjectNumber>,
    /// The machine's funnel.
    pub funnel: Option<ObjectNumber>,
    /// The steps before the machine's warning can sound again.
    pub warned: u16,
    /// A count of steps, for the frenzy and the decay of the speed.
    pub count: u16,
    /// The machine's state.
    pub bits: MachineBits,
    /// The machine's era.
    pub era: EraNumber,
    /// The player that owns the machine.
    pub owner: Player,
    /// The speed, 0 to 8, or 9 while a sheep that got on in a frenzy has yet to be thrown off.
    pub speed: u8,
    /// How many sheep are on the ring.
    pub sheep: u8,
    /// The progress on the current entry, out of 400.
    pub progress: u16,
    /// The number of the current entry.
    pub entry: u16,
    /// How the machine works through its list.
    pub list: ListBits,
}

impl Machine {
    /// The speed of a frenzy.
    pub const FRENZY_SPEED: u8 = 8;
    /// The steps a frenzy lasts.
    pub const FRENZY_STEPS: u16 = 360;

    /// Whether the machine is in a frenzy.
    #[must_use]
    pub fn in_frenzy(&self) -> bool {
        self.bits.contains(MachineBits::FRENZY)
    }
}

/// The record of a sheep.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, serde::Serialize, serde::Deserialize)]
pub struct Sheep {
    /// 0 as made. [`TriggerAction::OpenGate`] and [`TriggerAction::CloseGate`] set their ask in it,
    /// [`GateBits::OPEN_ASKED`] and [`GateBits::CLOSE_ASKED`], as they would on a gate.
    ///
    /// [`TriggerAction::OpenGate`]: tt_formats::level::TriggerAction::OpenGate
    /// [`TriggerAction::CloseGate`]: tt_formats::level::TriggerAction::CloseGate
    /// [`GateBits::OPEN_ASKED`]: crate::GateBits::OPEN_ASKED
    /// [`GateBits::CLOSE_ASKED`]: crate::GateBits::CLOSE_ASKED
    pub byte_0: u8,
    /// The sheep's state.
    pub state: SheepState,
    /// How black the sheep is, from [`Sheep::WHITE`] to [`Sheep::BLACK`], which also picks
    /// its fleece. An infected sheep darkens by 54 a step until it is black, and the dip takes
    /// 546 a step off.
    pub blackness: u16,
    /// The ring the sheep is on.
    pub ring: Option<ObjectNumber>,
    /// How far from the ring's middle the sheep runs.
    pub radius: Fixed,
    /// Where on the ring the sheep is, 4,096 to the turn.
    pub angle: i16,
    /// The sheep's energy, which running on a ring uses up.
    pub energy: i16,
    /// A hit has set the state to [`SheepState::Hit`] on this step or the one before. Every
    /// step of the sheep clears it.
    pub just_hit: bool,
    /// The sheep is dying, and its step only counts [`Sheep::count`] down.
    pub dying: bool,
    /// The steps the sheep's state waits, or a dying sheep has left.
    pub count: u16,
    /// The map point the sheep walks to, x and z.
    pub target: (i32, i32),
    /// How far the sheep walks in a step.
    pub pace: i32,
    /// The angle the sheep aims at.
    pub aim: i16,
    /// What the sheep's angle gains each step it turns.
    pub turn_rate: i16,
    /// The direction of the sheep's last step, 0 to 7, from +z turning through +x.
    pub direction: u8,
    /// The way the sheep spins in a hop, 1 or 2.
    pub spin: u8,
    /// The sheep this one is to sneeze on.
    pub sneeze_at: Option<ObjectNumber>,
}

impl Sheep {
    /// The steps the state of a sheep sneezed on lasts.
    pub const SNEEZE_STEPS: u16 = 8;
    /// The blackness of a white sheep.
    pub const WHITE: u16 = 0;
    /// The blackness of a sheep as its infection starts: one sneezed on, or one its maker
    /// leaves infected.
    pub const INFECTED: u16 = 54;
    /// The blackness of a black sheep, which lava and acid destroy.
    pub const BLACK: u16 = 32_767;
    /// The steps a dying sheep is given.
    pub const DYING_STEPS: u16 = 24;
    /// The energy of a rested sheep.
    pub const FULL: i16 = i16::MAX;
}

/// A sheep's state, one bit at a time. It is stored and hashed as its number.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(u16)]
pub enum SheepState {
    /// No state, as in a record of zeros.
    #[default]
    Unset = 0,
    /// Walking to its target point.
    Walking = 1,
    /// The sheep has chosen a step.
    Chosen = 2,
    /// Turning to face its step.
    Turning = 4,
    /// Grazing.
    Grazing = 8,
    /// Infected. Its blackness grows each step and it stands still until black, unless
    /// dipped, and it does not get on a ring.
    Infected = 16,
    /// On a ring.
    OnRing = 32,
    /// About to sneeze.
    AboutToSneeze = 64,
    /// Sneezed on.
    SneezedOn = 128,
    /// Has just turned black.
    TurnedBlack = 256,
    /// Cured by the dip.
    Cured = 512,
    /// Thrown off a ring.
    Thrown = 1_024,
    /// Landed after the ring.
    Landed = 2_048,
    /// The state a hit leaves a sheep in. It hops once more and goes to [`Self::Hopping`],
    /// and one under a ring is thrown off it.
    Hit = 4_096,
    /// Hopping after a hit.
    Hopping = 8_192,
    /// Resting after its hops.
    Resting = 16_384,
}

impl SheepState {
    /// Every state, in order of the raw values.
    pub const ALL: [Self; 16] = [
        Self::Unset,
        Self::Walking,
        Self::Chosen,
        Self::Turning,
        Self::Grazing,
        Self::Infected,
        Self::OnRing,
        Self::AboutToSneeze,
        Self::SneezedOn,
        Self::TurnedBlack,
        Self::Cured,
        Self::Thrown,
        Self::Landed,
        Self::Hit,
        Self::Hopping,
        Self::Resting,
    ];

    /// The raw value.
    #[must_use]
    pub const fn raw(self) -> u16 {
        self as u16
    }
}

impl TryFrom<u16> for SheepState {
    type Error = Unknown;

    fn try_from(value: u16) -> Result<Self, Unknown> {
        Self::ALL
            .into_iter()
            .find(|state| state.raw() == value)
            .ok_or(Unknown {
                what: "sheep state",
                value: u32::from(value),
            })
    }
}

impl Hash for SheepState {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.raw().hash(state);
    }
}

impl Serialize for SheepState {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_u16(self.raw())
    }
}

impl<'de> Deserialize<'de> for SheepState {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let raw = u16::deserialize(deserializer)?;
        Self::try_from(raw).map_err(de::Error::custom)
    }
}

#[cfg(test)]
mod tests {
    use tt_formats::StableHash as _;

    use super::*;

    #[test]
    fn a_sheep_state_keeps_the_bytes_and_hash_of_its_number() {
        for state in SheepState::ALL {
            let bytes = postcard::to_stdvec(&state.raw()).unwrap();
            assert_eq!(postcard::to_stdvec(&state).unwrap(), bytes);
            assert_eq!(postcard::from_bytes::<SheepState>(&bytes).unwrap(), state);
            assert_eq!(state.stable_hash(), state.raw().stable_hash());
        }
        let three = postcard::to_stdvec(&3_u16).unwrap();
        assert!(postcard::from_bytes::<SheepState>(&three).is_err());
    }
}
