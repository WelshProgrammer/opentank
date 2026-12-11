//! The name shown for the object under the pointer: an entry of the shared
//! list of names or of an era's list of weapon names.

use tt_formats::objects::{PartKind, Weapon};

use super::{LOCAL_PLAYER, NO_OWNER, World};
use crate::machine::Sheep;
use crate::object::{Kind, ObjectNumber};

/// Where an object's name is found.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Name {
    /// Entry n of the shared list, T (item 46 of the language chunk).
    Shared(u8),
    /// Entry `index` of the weapon names of era `era`, 0 to 3 (items 42 to 45).
    Weapon {
        /// The era.
        era: u8,
        /// The entry, 0 to 6.
        index: u8,
    },
}

/// The shared names of the sets of wheels, by the wheels' number.
const WHEELS: [u8; 25] = [
    0, 1, 3, 4, 0, 1, 2, 3, 4, 0, 1, 2, 3, 4, 5, 0, 1, 2, 3, 4, 5, 0, 3, 4, 5,
];

/// The weapons of each era's seven names, in the order of the names.
const WEAPONS: [[Weapon; 7]; 4] = [
    [
        Weapon::RockCannon,
        Weapon::StoneAgeFlamethrower,
        Weapon::StoneAgeCatapult,
        Weapon::StalagBlaster,
        Weapon::LavaThrower,
        Weapon::HomingRocks,
        Weapon::IceBlaster,
    ],
    [
        Weapon::SmallCannon,
        Weapon::MedievalFlamethrower,
        Weapon::Ballista,
        Weapon::LargeCannon,
        Weapon::FlechetteGun,
        Weapon::MedievalCatapult,
        Weapon::LightningRod,
    ],
    [
        Weapon::Cannon,
        Weapon::ModernFlamethrower,
        Weapon::IncendiaryCannon,
        Weapon::HeapLauncher,
        Weapon::MachineGun,
        Weapon::GrenadeLauncher,
        Weapon::HeavyMachineGun,
    ],
    [
        Weapon::PlasmaCannon,
        Weapon::FutureFlamethrower,
        Weapon::RippleRocket,
        Weapon::Ripper,
        Weapon::TwinAutocannon,
        Weapon::BlastCannon,
        Weapon::ElectroBeam,
    ],
];

/// The numbers of the first weapon with a shared name, the Persuader Beam with `T[37]`, and
/// of the last, the Pinball Gun with `T[43]`.
const SHARED_WEAPONS: std::ops::RangeInclusive<u8> = Weapon::PersuaderBeam.raw()..=Weapon::PinballGun.raw();
const FIRST_SHARED_WEAPON: u8 = 37;

/// The shared names of a pickup, by its type; type 6 has none.
const PICKUPS: [Option<u8>; 12] = [
    Some(23),
    Some(17),
    Some(26),
    Some(19),
    Some(24),
    Some(21),
    None,
    Some(25),
    Some(22),
    Some(18),
    Some(27),
    Some(20),
];

/// The frames an object is under the pointer before its name shows: it shows from the
/// next one, the 41st.
const FRAMES_BEFORE: u8 = 40;

/// What the name's frame step keeps from one frame to the next: the object of the frame
/// before, the name last worked out and the count of frames, all none or 0 at the level's
/// set-up.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub(crate) struct Naming {
    last: Option<usize>,
    name: Option<Name>,
    count: u8,
}

/// The shared names the routine gives by kind, by their place in the list.
mod shared {
    pub(super) const OWN_RADAR: u8 = 6;
    pub(super) const RADAR: u8 = 7;
    /// Engines 0, 3, 6 and 9.
    pub(super) const SLOW_ENGINE: u8 = 8;
    /// Engines 1, 4, 7 and 10.
    pub(super) const MEDIUM_ENGINE: u8 = 9;
    /// Engines 2, 5, 8 and 11, of power 4.
    pub(super) const FAST_ENGINE: u8 = 10;
    /// The Omnigen engine, engine 12, of power 8, which every era shares.
    pub(super) const OMNIGEN_ENGINE: u8 = 36;
    pub(super) const SHEEP_WITH_ENERGY: u8 = 11;
    pub(super) const SHEEP: u8 = 12;
    /// A sheep whose blackness is neither white nor black: a fleece on its way to black.
    pub(super) const DARKENING_SHEEP: u8 = 13;
    /// A black sheep, whose blackness is 32,767.
    pub(super) const BLACK_SHEEP: u8 = 14;
    /// A boulder.
    pub(super) const BOULDER: u8 = 15;
    /// The crystal, which no level places.
    pub(super) const CRYSTAL: u8 = 16;
    pub(super) const MACHINE: u8 = 30;
    pub(super) const RECEIVER: u8 = 31;
    pub(super) const TRANSMITTER: u8 = 32;
    pub(super) const OWN_TANK: u8 = 33;
    pub(super) const TANK: u8 = 34;
    /// The turret's own name, BOSS FLOSS, which the game never shows.
    #[expect(
        dead_code,
        reason = "the bit that would pick it lies past the holder's record and is always 0"
    )]
    pub(super) const TURRET: u8 = 35;
    /// The crates and barrels: the second-to-last name, RESOURCE BLOCK.
    pub(super) const RESOURCE_BLOCK: u8 = 44;
    /// The last name, UNKNOWN OBJECT, which the turret's pieces show.
    pub(super) const UNKNOWN_OBJECT: u8 = 45;
}

impl World {
    /// Once a frame: the name to draw over the map this frame, if any.
    ///
    /// The name of the object the pointer's last step left under the crane shows from the
    /// 41st frame it stays there. A sheep's name is worked out afresh every frame, since its
    /// fleece changes. A frame with no object, or with no step before it as in a pause,
    /// starts the count again.
    pub fn name_frame(&mut self) -> Option<Name> {
        let now = self.local.pointer.named.take();
        let mut naming = self.local.naming;
        naming.last = now;
        if let Some(object) = now.and_then(ObjectNumber::new) {
            if self.name_changes(object) || self.local.naming.last != now {
                naming.name = self.name_of(object);
            }
            if self.local.naming.last != now {
                naming.count = 0;
            }
        }
        let shown = match (naming.name, now) {
            (Some(name), Some(_)) if naming.count >= FRAMES_BEFORE => Some(name),
            (_, Some(_)) => {
                naming.count += 1;
                None
            }
            (_, None) => None,
        };
        self.local.naming = naming;
        shown
    }

    /// The name of `object` by its kind, `None` for one with none.
    ///
    /// - A part: wheels and engines by their number, a weapon by its era's list of seven,
    ///   or from the shared list for the Persuader Beam to the Pinball Gun, and a radar dish
    ///   by whether it is the keyboard player's.
    /// - A tank by whether it is the keyboard player's.
    /// - A boulder, the crystal, and a sheep by its fleece and energy, each unless a trigger
    ///   has marked it.
    /// - The part-o-matic's pieces, a transmitter, a crate or barrel (RESOURCE BLOCK), a
    ///   receiver and its pieces, and a pickup by its type.
    /// - The turret's pieces show UNKNOWN OBJECT. The original picks BOSS FLOSS, the
    ///   turret's own name, by a bit it reads past the end of the holder's record, which is
    ///   always 0, so that name never shows.
    #[must_use]
    pub fn name_of(&self, object: ObjectNumber) -> Option<Name> {
        let object = self.sim.objects.get(object.index())?;
        let shared = match object.kind {
            Kind::Part(part) => {
                let number = part.number();
                return match part.kind() {
                    PartKind::Wheels => WHEELS.get(usize::from(number)).copied().map(Name::Shared),
                    PartKind::Engine => match number {
                        0..=11 => Some(Name::Shared(match number % 3 {
                            0 => shared::SLOW_ENGINE,
                            1 => shared::MEDIUM_ENGINE,
                            _ => shared::FAST_ENGINE,
                        })),
                        12 => Some(Name::Shared(shared::OMNIGEN_ENGINE)),
                        _ => None,
                    },
                    PartKind::Weapon => weapon_name(number),
                    PartKind::Radar if number == LOCAL_PLAYER.raw() => Some(Name::Shared(shared::OWN_RADAR)),
                    PartKind::Radar => Some(Name::Shared(shared::RADAR)),
                };
            }
            Kind::Tank => match object.owner.filter(|owner| *owner != NO_OWNER)? {
                LOCAL_PLAYER => shared::OWN_TANK,
                _ => shared::TANK,
            },
            Kind::Boulder(boulder) if boulder.byte_0 == 0 => match boulder.number {
                0 => shared::BOULDER,
                1 => shared::CRYSTAL,
                _ => return None,
            },
            Kind::Sheep(sheep) if sheep.byte_0 == 0 => match sheep.blackness {
                Sheep::BLACK => shared::BLACK_SHEEP,
                0 if sheep.energy == 0 => shared::SHEEP,
                0 => shared::SHEEP_WITH_ENERGY,
                _ => shared::DARKENING_SHEEP,
            },
            Kind::Machine(_) | Kind::Hopper | Kind::Ring | Kind::Funnel => shared::MACHINE,
            Kind::Transmitter(_) => shared::TRANSMITTER,
            Kind::Crate => shared::RESOURCE_BLOCK,
            Kind::Receiver(_) | Kind::ReceiverPiece(_) => shared::RECEIVER,
            Kind::Pickup(pickup) => PICKUPS[pickup.kind.index()?]?,
            Kind::TurretHolder(_) | Kind::TurretBase | Kind::TurretMiddle | Kind::TurretTop(_) => {
                shared::UNKNOWN_OBJECT
            }
            _ => return None,
        };
        Some(Name::Shared(shared))
    }

    /// Whether `object`'s name is worked out again on every frame it is under the pointer:
    /// a sheep no trigger has marked.
    #[must_use]
    pub(crate) fn name_changes(&self, object: ObjectNumber) -> bool {
        self.sim
            .objects
            .get(object.index())
            .is_some_and(|object| matches!(object.kind, Kind::Sheep(sheep) if sheep.byte_0 == 0))
    }
}

/// The name of weapon `number`.
fn weapon_name(number: u8) -> Option<Name> {
    if SHARED_WEAPONS.contains(&number) {
        return Some(Name::Shared(
            FIRST_SHARED_WEAPON + (number - SHARED_WEAPONS.start()),
        ));
    }
    WEAPONS.iter().zip(0..).find_map(|(weapons, era)| {
        let index = weapons.iter().position(|listed| listed.raw() == number)?;
        Some(Name::Weapon {
            era,
            index: u8::try_from(index).ok()?,
        })
    })
}
