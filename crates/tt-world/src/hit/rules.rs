//! Which pairs of objects may hit each other, and what answers a hit: the owner rule and the
//! kind rule, by each object's class.

use tt_formats::objects::ObjectClass;

/// Whether the owner rule lets `x` be tested against `y`, by their classes. A carrier is
/// never tested against a flyer. The cases that turn on who fired a shot allow the pair.
#[must_use]
pub fn owner_allows(x: ObjectClass, y: ObjectClass) -> bool {
    !(x == ObjectClass::Carrier && y == ObjectClass::Flyer)
}

/// Whether the kind rule lets `a` hit `b`, by their classes. The object of lower class
/// decides, and of two of one class that is `b`.
///
/// A flyer hits nothing and nothing but a shot hits a flyer. Two shots do not hit each
/// other. A drop of liquid as the lower class is let through: the original answers it with a
/// byte it never set, which is seldom 0. The cases that turn on who fired a shot and on what a
/// drop of liquid holds are left to the caller, which knows the objects.
#[must_use]
pub fn kind_allows(a: ObjectClass, b: ObjectClass) -> bool {
    let (low, high) = if a < b { (a, b) } else { (b, a) };
    match low {
        ObjectClass::Flyer => false,
        ObjectClass::Projectile => high != ObjectClass::Projectile,
        ObjectClass::Drop => true,
        _ => high != ObjectClass::Flyer,
    }
}

/// What answers a hit, picked by the lower of the two classes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Handler {
    /// A part's: [`PartHit`].
    Part,
    /// A shot's.
    Shot,
    /// A tank's: [`TankHit`].
    Tank,
    /// That of a boulder or a sheep: [`BoulderOrSheepHit`].
    BoulderOrSheep,
    /// The flyer's.
    Flyer,
    /// The carrier's.
    Carrier,
    /// That of a part-o-matic's holder: [`MachineHit`].
    Machine,
    /// A pickup's: [`PickupHit`].
    Pickup,
    /// That of a gate's holder.
    GateHolder,
    /// The bounce, which is also all that a bubble's holder does.
    Bounce,
    /// Nothing: two lengths of wall.
    Nothing,
}

impl Handler {
    /// The handler for a pair whose lower class is `low` and whose other class is `high`.
    #[must_use]
    pub fn of(low: ObjectClass, high: ObjectClass) -> Self {
        match (low, high) {
            (ObjectClass::TankPart, _) => Self::Part,
            (ObjectClass::Projectile, _) => Self::Shot,
            (ObjectClass::Tank, _) => Self::Tank,
            (ObjectClass::BoulderOrSheep, _) => Self::BoulderOrSheep,
            (ObjectClass::Flyer, _) => Self::Flyer,
            (ObjectClass::Carrier, _) => Self::Carrier,
            (ObjectClass::Machine, _) => Self::Machine,
            (ObjectClass::Pickup, _) => Self::Pickup,
            (ObjectClass::GateHolder, _) => Self::GateHolder,
            (ObjectClass::Wall, ObjectClass::Wall) => Self::Nothing,
            _ => Self::Bounce,
        }
    }
}

/// What a part-o-matic does about a hit, by which of its own pieces was touched.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MachineHit {
    /// The hopper: [`HopperHit`].
    Hopper,
    /// The ring.
    Ring,
    /// Any other piece: the bounce.
    Bounce,
}

impl MachineHit {
    /// What a part-o-matic does when its piece of class `piece` is touched.
    #[must_use]
    pub fn of(piece: ObjectClass) -> Self {
        match piece {
            ObjectClass::Hopper => Self::Hopper,
            ObjectClass::Ring => Self::Ring,
            _ => Self::Bounce,
        }
    }
}

/// What a part-o-matic's hopper does about the object that touched it, by that object's class.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum HopperHit {
    /// A part, a boulder or a sheep, or a crate: the recycling.
    Recycle,
    /// A pickup.
    Pickup,
    /// A turret's top piece: the last made goes in.
    TurretTop,
    /// Anything else: the bounce.
    Bounce,
}

impl HopperHit {
    /// What a hopper does about an object of class `other`.
    #[must_use]
    pub fn of(other: ObjectClass) -> Self {
        match other {
            ObjectClass::TankPart | ObjectClass::BoulderOrSheep | ObjectClass::Crate => Self::Recycle,
            ObjectClass::Pickup => Self::Pickup,
            ObjectClass::TurretTop => Self::TurretTop,
            _ => Self::Bounce,
        }
    }
}

/// What a pickup does about an object of a higher class it has hit.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PickupHit {
    /// A receiver or any of its pieces: the push apart alone.
    PushApart,
    /// Anything else: the bounce.
    Bounce,
}

impl PickupHit {
    /// What a pickup does about an object of class `other`.
    #[must_use]
    pub fn of(other: ObjectClass) -> Self {
        match other {
            ObjectClass::Receiver
            | ObjectClass::ReceiverBase
            | ObjectClass::ReceiverPetals
            | ObjectClass::ReceiverCore => Self::PushApart,
            _ => Self::Bounce,
        }
    }
}

/// What a part does about the object it has hit, by that object's class.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PartHit {
    /// Another part: the two are stacked, or bounce and are pushed apart.
    Part,
    /// A shot: the shot's own handler, the shot first.
    Shot,
    /// A tank: the part is stacked on the tank's part that touched, or the two bounce and
    /// are pushed apart.
    Tank,
    /// A boulder or a sheep: boulder 0 may squash the part, and any other bounces.
    BoulderOrSheep,
    /// The flyer: the bounce with the two the other way round.
    Flyer,
    /// The carrier: its own handler, the carrier first.
    Carrier,
    /// A drop of liquid: the drop's handler, the drop first.
    Drop,
    /// A part-o-matic's holder: its own handler, the holder first.
    Machine,
    /// A gate's holder: its own handler, the holder first.
    GateHolder,
    /// A receiver or any of its pieces: the push apart alone.
    PushApart,
    /// Anything else: the bounce. A bubble's holder answers a part with the bounce too, and
    /// the handler of a shot is not built.
    Bounce,
}

impl PartHit {
    /// What a part does about an object of class `other`.
    #[must_use]
    pub fn of(other: ObjectClass) -> Self {
        match other {
            ObjectClass::TankPart => Self::Part,
            ObjectClass::Projectile => Self::Shot,
            ObjectClass::Tank => Self::Tank,
            ObjectClass::BoulderOrSheep => Self::BoulderOrSheep,
            ObjectClass::Flyer => Self::Flyer,
            ObjectClass::Carrier => Self::Carrier,
            ObjectClass::Drop => Self::Drop,
            ObjectClass::Machine => Self::Machine,
            ObjectClass::GateHolder => Self::GateHolder,
            ObjectClass::Receiver
            | ObjectClass::ReceiverBase
            | ObjectClass::ReceiverPetals
            | ObjectClass::ReceiverCore => Self::PushApart,
            _ => Self::Bounce,
        }
    }
}

/// What a boulder or a sheep does about the object it has hit, by that object's class.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BoulderOrSheepHit {
    /// A tank: boulder 0 harms it, a sheep may be squashed under its wheels, and any other
    /// boulder bounces.
    Tank,
    /// Another boulder or sheep: boulder 0 may squash a sheep, and any other pair bounces.
    BoulderOrSheep,
    /// The carrier: its own handler, the carrier first.
    Carrier,
    /// A drop of liquid: the drop's handler, the drop first.
    Drop,
    /// A part-o-matic's holder: its own handler, the holder first.
    Machine,
    /// A gate's holder: its own handler, the holder first.
    GateHolder,
    /// A hopper, a transmitter, a gate's tower, a wall, a bubble's holder, or a receiver or
    /// any of its pieces: the bounce and then the push apart.
    BounceAndPush,
    /// Anything else: the bounce.
    Bounce,
}

impl BoulderOrSheepHit {
    /// What a boulder or a sheep does about an object of class `other`.
    #[must_use]
    pub fn of(other: ObjectClass) -> Self {
        match other {
            ObjectClass::Tank => Self::Tank,
            ObjectClass::BoulderOrSheep => Self::BoulderOrSheep,
            ObjectClass::Carrier => Self::Carrier,
            ObjectClass::Drop => Self::Drop,
            ObjectClass::Machine => Self::Machine,
            ObjectClass::GateHolder => Self::GateHolder,
            ObjectClass::Hopper
            | ObjectClass::Transmitter
            | ObjectClass::GateTower
            | ObjectClass::Wall
            | ObjectClass::BubbleHolder
            | ObjectClass::Receiver
            | ObjectClass::ReceiverBase
            | ObjectClass::ReceiverPetals
            | ObjectClass::ReceiverCore => Self::BounceAndPush,
            _ => Self::Bounce,
        }
    }
}

/// What the ground test does with an object it has found below the ground, by its class.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Landing {
    /// The landing of [`landed`](super::ground::landed).
    Lands,
    /// A drop of liquid: never landed, and destroyed.
    Drop,
    /// A shot's, which goes by the projectile's number.
    Shot,
    /// The flyer's: a shake in the future era, then the landing with a sound.
    Flyer,
}

impl Landing {
    /// What becomes of an object of class `kind`.
    #[must_use]
    pub fn of(kind: ObjectClass) -> Self {
        match kind {
            ObjectClass::Projectile => Self::Shot,
            ObjectClass::Flyer => Self::Flyer,
            ObjectClass::Drop => Self::Drop,
            _ => Self::Lands,
        }
    }
}

/// What a tank that is not beaming in does about the object it has hit, by that object's
/// class.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TankHit {
    /// A boulder or a sheep: its handler, [`BoulderOrSheepHit`], the boulder or sheep first.
    BoulderOrSheep,
    /// The carrier: only the carrier is moved.
    Carrier,
    /// A part-o-matic's holder: the bounce.
    Bounce,
    /// A drop of liquid: the drop's handler, the drop first.
    Drop,
    /// A pickup: the tank uses it.
    Pickup,
    /// A gate's holder: its own handler.
    GateHolder,
    /// A crate: the tank loads the part of it that touched, or the two bounce.
    LoadPart,
    /// Anything else, another tank included: the tank loads the object, or the two bounce
    /// and the object is pushed apart from the tank.
    Load,
}

impl TankHit {
    /// What a tank does about an object of class `other`.
    #[must_use]
    pub fn of(other: ObjectClass) -> Self {
        match other {
            ObjectClass::BoulderOrSheep => Self::BoulderOrSheep,
            ObjectClass::Carrier => Self::Carrier,
            ObjectClass::Machine => Self::Bounce,
            ObjectClass::Drop => Self::Drop,
            ObjectClass::Pickup => Self::Pickup,
            ObjectClass::GateHolder => Self::GateHolder,
            ObjectClass::Crate => Self::LoadPart,
            _ => Self::Load,
        }
    }
}
