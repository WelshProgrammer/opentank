//! The records that some kinds of object carry of their own.

use tt_formats::era::EraNumber;
use tt_formats::liquid::Liquid;
use tt_formats::pickup::PickupType;
use tt_formats::player::Player;

use super::ObjectNumber;

/// The record of a boulder.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, serde::Serialize, serde::Deserialize)]
pub struct Boulder {
    /// 0 as made. [`TriggerAction::OpenGate`] and [`TriggerAction::CloseGate`] set their ask in it,
    /// [`GateBits::OPEN_ASKED`] and [`GateBits::CLOSE_ASKED`], as they would on a gate.
    ///
    /// [`TriggerAction::OpenGate`]: tt_formats::level::TriggerAction::OpenGate
    /// [`TriggerAction::CloseGate`]: tt_formats::level::TriggerAction::CloseGate
    pub byte_0: u8,
    /// The number its maker is given. Boulder 0 squashes what it falls on.
    pub number: u8,
}

impl Boulder {
    /// The record the maker leaves for boulder `number`.
    #[must_use]
    pub fn new(number: u8) -> Self {
        Self { byte_0: 0, number }
    }
}

/// The record of a bubble's holder.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub struct BubbleHolder {
    /// The object closed in the bubble.
    pub held: Option<ObjectNumber>,
    /// The bubble.
    pub bubble: Option<ObjectNumber>,
    /// Whether the held object was [`Flags::INVULNERABLE`](super::Flags::INVULNERABLE) as it
    /// went in, which it gets back when let out.
    pub was_invulnerable: bool,
    /// Whether the held object [`Flags::HITS`](super::Flags::HITS) as it went in, which it
    /// gets back when let out.
    pub was_touchable: bool,
}

/// The record of a transmitter.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, serde::Serialize, serde::Deserialize)]
pub struct Transmitter {
    /// The era its maker is given, which picks its model, its animations and its sample.
    pub era: EraNumber,
    /// The transmitter is folded into a crate, free to move, and a tank can load it.
    /// [`TriggerAction::CloseObject`](tt_formats::level::TriggerAction::CloseObject) sets it and
    /// [`TriggerAction::OpenObject`](tt_formats::level::TriggerAction::OpenObject) clears it.
    pub loose: bool,
}

/// How a switch answers a press.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum SwitchMode {
    /// A press turns it on for good (mode 0).
    Once,
    /// A press turns it on or off, and then it takes no press for its time (mode 1).
    Toggle,
    /// A press turns it on for its time (mode 2).
    Timed,
    /// Any other value, which does nothing.
    Other(u8),
}

impl From<u8> for SwitchMode {
    fn from(mode: u8) -> Self {
        match mode {
            0 => Self::Once,
            1 => Self::Toggle,
            2 => Self::Timed,
            other => Self::Other(other),
        }
    }
}

impl From<SwitchMode> for u8 {
    fn from(mode: SwitchMode) -> Self {
        match mode {
            SwitchMode::Once => 0,
            SwitchMode::Toggle => 1,
            SwitchMode::Timed => 2,
            SwitchMode::Other(other) => other,
        }
    }
}

/// The record of a switch.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub struct Switch {
    /// How it answers a press.
    pub mode: SwitchMode,
    /// The kind, which picks its pictures.
    pub kind: u8,
    /// The switch is on.
    pub on: bool,
    /// A press its step has yet to take, as
    /// [`TriggerAction::PressSwitch`](tt_formats::level::TriggerAction::PressSwitch) leaves.
    pub pressed: bool,
    /// Its time in steps.
    pub time: u16,
    /// The steps left of its time.
    pub count: u16,
}

/// The record of a receiver.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub struct Receiver {
    /// The era, 0 to 4.
    pub era: EraNumber,
    /// [`TriggerAction::CloseObject`](tt_formats::level::TriggerAction::CloseObject) sets it and
    /// [`TriggerAction::OpenObject`](tt_formats::level::TriggerAction::OpenObject) clears it.
    pub raised: bool,
    /// The ring of petals.
    pub middle: Option<ObjectNumber>,
}

/// The three pieces of a receiver.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum ReceiverPiece {
    /// The base, at the bottom.
    Base,
    /// The ring of petals on top of the base, which shuts into a cage round the rest and
    /// spreads open.
    Petals,
    /// The core, at the petals' height.
    Core,
}

/// The record of a pickup.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub struct Pickup {
    /// The type, which picks what the pickup does.
    pub kind: PickupType,
    /// The steps the pickup has left, or `None` for one that lasts.
    pub steps_left: Option<u16>,
    /// The pickup has hung from a crane or been pulled by a magnet. Only then does it do
    /// anything to a tank that touches it.
    pub armed: bool,
}

/// The record of a drop of liquid.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub struct Drop {
    /// The liquid, or `None`.
    pub liquid: Option<Liquid>,
    /// The parent of the object that shed the drop, which the drop does not touch. `None` as
    /// the maker leaves it.
    pub shedder_parent: Option<ObjectNumber>,
}

bitflags::bitflags! {
    /// The state of a gate.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
    pub struct GateBits: u8 {
        /// An ask to open, which [`TriggerAction::OpenGate`] sets and the gate's step takes.
        ///
        /// [`TriggerAction::OpenGate`]: tt_formats::level::TriggerAction::OpenGate
        const OPEN_ASKED = 1 << 0;
        /// The halves are swinging open.
        const OPENING = 1 << 1;
        /// An ask to close, which [`TriggerAction::CloseGate`] sets and the gate's step takes.
        ///
        /// [`TriggerAction::CloseGate`]: tt_formats::level::TriggerAction::CloseGate
        const CLOSE_ASKED = 1 << 2;
        /// The halves are swinging shut, and what touches the holder is moved along.
        const CLOSING = 1 << 3;
        /// The gate shuts its squares to tanks. It clears once the gate is fully open and is
        /// set again only once it is fully shut, so tanks can cross for the whole swing shut.
        const SHUTS_SQUARE = 1 << 4;
        const _ = !0;
    }
}

/// The record of a gate's holder.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub struct GateHolder {
    /// The state.
    pub bits: GateBits,
    /// The kind the gate was made with, which picks its types and its sample.
    pub kind: u8,
    /// How many steps of 56 the halves have swung open, 18 at the most.
    pub count: u8,
    /// The angle about y the gate lies at, which is also the way a closing gate moves what
    /// touches it.
    pub angle: i16,
    /// The towers T1 and T0.
    pub towers: [Option<ObjectNumber>; 2],
    /// The fence halves F0 and F1.
    pub halves: [Option<ObjectNumber>; 2],
}

impl GateHolder {
    /// The record its maker leaves: shut, with no pieces yet.
    #[must_use]
    pub fn new(kind: u8, angle: i16) -> Self {
        Self {
            bits: GateBits::SHUTS_SQUARE,
            kind,
            count: 0,
            angle,
            towers: [None; 2],
            halves: [None; 2],
        }
    }
}

/// The record of a turret's holder.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, serde::Serialize, serde::Deserialize)]
pub struct TurretHolder {
    /// The bottom piece.
    pub base: Option<ObjectNumber>,
    /// The middle piece.
    pub middle: Option<ObjectNumber>,
    /// The top piece.
    pub top: Option<ObjectNumber>,
}

bitflags::bitflags! {
    /// The state of a turret's top piece.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, serde::Serialize, serde::Deserialize)]
    pub struct TopBits: u8 {
        /// The player the piece's shots belong to.
        const OWNER = (1 << 0) | (1 << 1);
        /// Which way the piece turns, as 1 for one way and 3 for the other.
        const TURN_DIRECTION = (1 << 2) | (1 << 3);
        /// The holder's step has woken the piece.
        const AWAKE = 1 << 4;
        /// The piece has come to the place it flies to, which
        /// [`TriggerCondition::TurretTopArrived`] reads.
        ///
        /// [`TriggerCondition::TurretTopArrived`]: tt_formats::level::TriggerCondition::TurretTopArrived
        const ARRIVED = 1 << 5;
        /// [`TriggerAction::DropTurretTop`] has let the piece fall.
        ///
        /// [`TriggerAction::DropTurretTop`]: tt_formats::level::TriggerAction::DropTurretTop
        const LET_FALL = 1 << 6;
        /// The piece has come within 10 map points of the place it flies to.
        const NEAR = 1 << 7;
        const _ = !0;
    }
}

impl TurretTop {
    /// The player the piece's shots belong to, which the owner rule reads too. The maker
    /// leaves player 1.
    #[must_use]
    pub fn owner(&self) -> Player {
        Player::new((self.bits & TopBits::OWNER).bits())
    }

    /// The owner the maker leaves: player 1.
    pub const MADE_OWNER: u8 = 1;
}

/// The record of a turret's top piece.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, serde::Serialize, serde::Deserialize)]
pub struct TurretTop {
    /// The place the piece flies to once it is let go.
    pub goal: [i32; 3],
    /// How fast the piece turns.
    pub speed: i16,
    /// The angle to the tank it turns towards.
    pub bearing: i16,
    /// The steps before the main gun fires again.
    pub reload: u8,
    /// The steps before each of the six side guns fires again.
    pub side_reloads: [u8; 6],
    /// The piece's state.
    pub bits: TopBits,
}
