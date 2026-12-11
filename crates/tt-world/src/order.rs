//! Orders: the 11-byte records the game queues on one step and carries out on the next.

#[cfg(test)]
mod tests;

use tt_formats::player::Player;
use tt_formats::raw::Unknown;

#[cfg(doc)]
use crate::drive::{Attack, DriveFlags};

tt_formats::raw_enum! {
    /// The kinds of order the order step acts on. The builders the original has for
    /// kinds 2, 3, 4, 10 and 13 make orders that step does nothing with.
    pub enum OrderKind(u8) as "order kind" {
        /// Push the player's crane.
        MoveCrane = 1,
        /// Switch the player's magnet.
        SwitchMagnet = 5,
        /// Move a tank to a place or to an object.
        Move = 6,
        /// Stop (kind 7): ask a tank to stop, which sets its [`DriveFlags::STOP_ASKED`].
        Stop = 7,
        /// Send a tank after an object.
        AttackObject = 8,
        /// Send a tank after a place.
        AttackPlace = 9,
        /// Hold (kind 11): ask a tank to stop where it stands and fire on what comes in range,
        /// which sets its [`DriveFlags::HOLD_ASKED`].
        Hold = 11,
        /// Use the item (kind 12): ask a tank to act on the item it carries, which sets its
        /// [`DriveFlags::ITEM_ASKED`].
        UseItem = 12,
    }
}

tt_formats::raw_enum! {
    /// The modes of a move order (kind 6), the first of its 16-bit values.
    enum MoveMode(u16) as "move mode" {
        /// Mode 0: a move to a place.
        Place = 0,
        /// Mode 1: a move to an object.
        Object = 1,
    }
}

/// What an order asks for, with the 16-bit values it carries as they sit in the record.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum Action {
    /// The two pushes of the crane's steering, each in 256ths of a full push.
    MoveCrane {
        /// The first push.
        first: i16,
        /// The second push.
        second: i16,
    },
    /// The magnet switches.
    SwitchMagnet,
    /// A move to a place.
    MoveToPlace {
        /// The place's x in 256ths of a map point.
        x: u16,
        /// The place's z in 256ths of a map point.
        z: u16,
        /// The distance the tank may stop within.
        distance: u16,
    },
    /// A move to an object.
    MoveToObject {
        /// The object's number.
        target: u16,
        /// A value the tank keeps where a move to a place keeps its distance.
        distance: u16,
    },
    /// The tank stops.
    Stop,
    /// Go after an object until it is in range, then fire on it.
    AttackObject {
        /// The object's number.
        target: u16,
        /// Whether the attack goes on against a tank nobody owns: with 0 it is given up
        /// ([`Attack::SPARES_OWNERLESS`], [`Attack::ATTACKS_OWNERLESS`]).
        ownerless: u8,
    },
    /// Go after a place until it is in range, then fire on it.
    AttackPlace {
        /// The place's x in 256ths of a map point.
        x: u16,
        /// The place's y in 256ths of a map point.
        y: u16,
        /// The place's z in 256ths of a map point.
        z: u16,
    },
    /// The tank stops where it stands and fires on what comes in range.
    Hold,
    /// The tank acts on the item it carries, delivering a resource block or dropping anything
    /// else.
    UseItem,
}

impl Action {
    /// The kind of order that carries the action.
    #[must_use]
    pub fn kind(&self) -> OrderKind {
        match self {
            Self::MoveCrane { .. } => OrderKind::MoveCrane,
            Self::SwitchMagnet => OrderKind::SwitchMagnet,
            Self::MoveToPlace { .. } | Self::MoveToObject { .. } => OrderKind::Move,
            Self::Stop => OrderKind::Stop,
            Self::AttackObject { .. } => OrderKind::AttackObject,
            Self::AttackPlace { .. } => OrderKind::AttackPlace,
            Self::Hold => OrderKind::Hold,
            Self::UseItem => OrderKind::UseItem,
        }
    }
}

/// Why 11 bytes are no order this module carries.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum Error {
    /// The kind is one the step does nothing with, or none at all.
    #[error(transparent)]
    Kind(#[from] Unknown),
    /// A move order's mode is neither 0 nor 1.
    #[error("a move order has mode {0}; it should be 0 for a place or 1 for an object")]
    MoveMode(u16),
}

/// One order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub struct Order {
    /// The player who gives it, 0 to 3.
    pub player: Player,
    /// The number of the object it is for, 0 to 1,023: a tank for kinds 6 to 12.
    pub object: u16,
    /// What it asks for.
    pub action: Action,
}

impl Order {
    /// The size of an order's record.
    pub const BYTES: usize = 11;

    const KIND_MASK: u8 = 0b1111;
    const PLAYER_UNIT: u8 = Self::KIND_MASK + 1;
    const OBJECTS: u16 = 1_024;
    const OBJECT_AT: usize = 1;
    const VALUES_AT: usize = 3;
    const VALUES: usize = 4;

    /// The order's record: the kind in the low 4 bits of byte 0 with the player in bits 4
    /// and 5, the object's number in the low 10 bits of the value at offset 1, and four
    /// 16-bit values from offset 3. A player above 3 and an object number above 1,023 are
    /// kept to those bits, and every byte the kind does not use is 0.
    #[must_use]
    pub fn encode(&self) -> [u8; Self::BYTES] {
        let values: [u16; Self::VALUES] = match self.action {
            Action::MoveCrane { first, second } => [first.cast_unsigned(), second.cast_unsigned(), 0, 0],
            Action::MoveToPlace { x, z, distance } => [MoveMode::Place.raw(), x, z, distance],
            Action::MoveToObject { target, distance } => [MoveMode::Object.raw(), target, distance, 0],
            Action::AttackObject { target, ownerless } => [target, u16::from(ownerless), 0, 0],
            Action::AttackPlace { x, y, z } => [x, y, z, 0],
            Action::SwitchMagnet | Action::Stop | Action::Hold | Action::UseItem => [0; Self::VALUES],
        };
        let mut bytes = [0; Self::BYTES];
        bytes[0] = self.action.kind().raw() + (self.player.raw() % Player::COUNT) * Self::PLAYER_UNIT;
        let object = (self.object % Self::OBJECTS).to_le_bytes();
        bytes[Self::OBJECT_AT..Self::VALUES_AT].copy_from_slice(&object);
        bytes[Self::VALUES_AT..].copy_from_slice(values.map(u16::to_le_bytes).as_flattened());
        bytes
    }

    /// The order a record holds, read as the order step and the routines under it read one: the
    /// bits and bytes a kind does not use are not looked at.
    ///
    /// # Errors
    ///
    /// [`Error`] for a kind the step does nothing with and for a move in a mode other than
    /// 0 and 1.
    pub fn decode(bytes: &[u8; Self::BYTES]) -> Result<Self, Error> {
        let [head, object_low, object_high, values @ ..] = *bytes;
        let (values, _) = values.as_chunks::<2>();
        let [first, second, third, fourth] = [0, 1, 2, 3].map(|at| u16::from_le_bytes(values[at]));
        let [low, _] = second.to_le_bytes();
        let action = match OrderKind::try_from(head & Self::KIND_MASK)? {
            OrderKind::MoveCrane => Action::MoveCrane {
                first: first.cast_signed(),
                second: second.cast_signed(),
            },
            OrderKind::SwitchMagnet => Action::SwitchMagnet,
            OrderKind::Move => match MoveMode::try_from(first) {
                Ok(MoveMode::Place) => Action::MoveToPlace {
                    x: second,
                    z: third,
                    distance: fourth,
                },
                Ok(MoveMode::Object) => Action::MoveToObject {
                    target: second,
                    distance: third,
                },
                Err(_) => return Err(Error::MoveMode(first)),
            },
            OrderKind::Stop => Action::Stop,
            OrderKind::AttackObject => Action::AttackObject {
                target: first,
                ownerless: low,
            },
            OrderKind::AttackPlace => Action::AttackPlace {
                x: first,
                y: second,
                z: third,
            },
            OrderKind::Hold => Action::Hold,
            OrderKind::UseItem => Action::UseItem,
        };
        Ok(Self {
            player: Player::new((head / Self::PLAYER_UNIT) % Player::COUNT),
            object: u16::from_le_bytes([object_low, object_high]) % Self::OBJECTS,
            action,
        })
    }
}

/// The two lists of orders: those given on this step and those of the step before, which
/// are carried out on this one. Both start empty at each level's set-up and are emptied
/// again at its end.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default, serde::Serialize, serde::Deserialize)]
pub struct Orders {
    given: Vec<Order>,
    due: Vec<Order>,
}

impl Orders {
    /// How many orders a list holds.
    pub const MOST: usize = 128;

    /// Adds `order` to the orders given on this step, and says whether the list had room for
    /// it.
    pub fn give(&mut self, order: Order) -> bool {
        let room = self.given.len() < Self::MOST;
        if room {
            self.given.push(order);
        }
        room
    }

    /// The start of a step: the orders given since the last call become the ones that are
    /// due, and the list of given orders is emptied.
    pub fn turn_over(&mut self) {
        self.due.clear();
        std::mem::swap(&mut self.given, &mut self.due);
    }

    /// The orders to carry out on this step, in the order they were given.
    #[must_use]
    pub fn due(&self) -> &[Order] {
        &self.due
    }

    /// The orders given on this step so far.
    #[must_use]
    pub fn given(&self) -> &[Order] {
        &self.given
    }
}
