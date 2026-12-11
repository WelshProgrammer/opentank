//! The numbers of the model animations: a group, one of the four eras or the shared set, and
//! a place within it. The number is group × 4,096 + place.
//!
//! The names of the places from 9 up in each era, and from 6 to 12 in the shared group, are
//! the weapons whose firing animation each is taken to be: a weapon's type number is its
//! model at rest and the run that starts at or beside it is its firing animation. Only
//! `stone_age::HOMING_ROCKS` is checked against a weapon record; the rest are read from the
//! runs of models. A weapon starts these through the two animation numbers of its record.

use tt_formats::era::{EraNumber, EraSet};

/// The group of a model animation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Group {
    /// Group 0.
    StoneAge = 0,
    /// Group 1.
    Medieval = 1,
    /// Group 2.
    Modern = 2,
    /// Group 3.
    Future = 3,
    /// Group 4, the animations every era shares.
    Shared = 4,
}

/// The animations of one group.
const GROUP_SIZE: u16 = 4_096;

/// The number of a model animation. Weapon records carry raw numbers, so any `u16` is one;
/// a number of a group above 4 names no animation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub struct AnimationNumber(u16);

impl AnimationNumber {
    /// The animation at `place` in `group`.
    #[must_use]
    pub const fn new(group: Group, place: u16) -> Self {
        Self(group as u16 * GROUP_SIZE + place)
    }

    /// The number as the original stores it.
    #[must_use]
    pub const fn get(self) -> u16 {
        self.0
    }
}

impl From<u16> for AnimationNumber {
    fn from(number: u16) -> Self {
        Self(number)
    }
}

const fn stone_age(place: u16) -> AnimationNumber {
    AnimationNumber::new(Group::StoneAge, place)
}

const fn medieval(place: u16) -> AnimationNumber {
    AnimationNumber::new(Group::Medieval, place)
}

const fn modern(place: u16) -> AnimationNumber {
    AnimationNumber::new(Group::Modern, place)
}

const fn future(place: u16) -> AnimationNumber {
    AnimationNumber::new(Group::Future, place)
}

const fn shared(place: u16) -> AnimationNumber {
    AnimationNumber::new(Group::Shared, place)
}

/// The crane's flyer flapping, by the era: place 0 of the first three eras. The future flyer
/// has none.
#[must_use]
pub const fn flyer(era: EraNumber) -> Option<AnimationNumber> {
    match era.set() {
        Some(EraSet::StoneAge) => Some(stone_age(0)),
        Some(EraSet::Medieval) => Some(medieval(0)),
        Some(EraSet::Modern) => Some(modern(0)),
        _ => None,
    }
}

/// The model over a destroyed part-o-matic's funnel, by the era: stone age 4, medieval 1,
/// modern 1 and future 0.
#[must_use]
pub const fn funnel_wreck(era: EraNumber) -> Option<AnimationNumber> {
    match era.set() {
        Some(EraSet::StoneAge) => Some(stone_age(4)),
        Some(EraSet::Medieval) => Some(medieval(1)),
        Some(EraSet::Modern) => Some(modern(1)),
        Some(EraSet::Future) => Some(future(0)),
        _ => None,
    }
}

/// The transmitter at rest, its idle animation, replayed while it is fast, by its
/// era: stone age 1, medieval 2, modern 2 and future 1.
#[must_use]
pub const fn transmitter_rests(era: EraNumber) -> Option<AnimationNumber> {
    match era.set() {
        Some(EraSet::StoneAge) => Some(stone_age(1)),
        Some(EraSet::Medieval) => Some(medieval(2)),
        Some(EraSet::Modern) => Some(modern(2)),
        Some(EraSet::Future) => Some(future(1)),
        _ => None,
    }
}

/// The transmitter fastened by
/// [`TriggerAction::OpenObject`](tt_formats::level::TriggerAction::OpenObject), unfolding from
/// its crate, by its era: stone age 2, medieval 3, modern 3 and future 2.
#[must_use]
pub const fn transmitter_fastens(era: EraNumber) -> Option<AnimationNumber> {
    match era.set() {
        Some(EraSet::StoneAge) => Some(stone_age(2)),
        Some(EraSet::Medieval) => Some(medieval(3)),
        Some(EraSet::Modern) => Some(modern(3)),
        Some(EraSet::Future) => Some(future(2)),
        _ => None,
    }
}

/// The transmitter loosened by
/// [`TriggerAction::CloseObject`](tt_formats::level::TriggerAction::CloseObject), folding into
/// its crate, by its era: stone age 3, medieval 4, modern 4 and future 3.
#[must_use]
pub const fn transmitter_loosens(era: EraNumber) -> Option<AnimationNumber> {
    match era.set() {
        Some(EraSet::StoneAge) => Some(stone_age(3)),
        Some(EraSet::Medieval) => Some(medieval(4)),
        Some(EraSet::Modern) => Some(modern(4)),
        Some(EraSet::Future) => Some(future(3)),
        _ => None,
    }
}

/// A receiver's petals spreading low, by the era 0 to 4: medieval 5 for the first two,
/// modern 5, future 4 and shared 0.
#[must_use]
pub const fn petals_open(era: EraNumber) -> Option<AnimationNumber> {
    match era.set() {
        Some(EraSet::StoneAge | EraSet::Medieval) => Some(medieval(5)),
        Some(EraSet::Modern) => Some(modern(5)),
        Some(EraSet::Future) => Some(future(4)),
        Some(EraSet::Shared) => Some(shared(0)),
        _ => None,
    }
}

/// A receiver's petals shutting tall, by the era 0 to 4: medieval 6 for the first two,
/// modern 6, future 5 and shared 1.
#[must_use]
pub const fn petals_close(era: EraNumber) -> Option<AnimationNumber> {
    match era.set() {
        Some(EraSet::StoneAge | EraSet::Medieval) => Some(medieval(6)),
        Some(EraSet::Modern) => Some(modern(6)),
        Some(EraSet::Future) => Some(future(5)),
        Some(EraSet::Shared) => Some(shared(1)),
        _ => None,
    }
}

/// Each piece of the petals a blown-up receiver throws, by the era 1 to 4: medieval 7, modern 7,
/// future 6 and shared 2. Era 0 has none.
#[must_use]
pub const fn receiver_pieces(era: EraNumber) -> Option<AnimationNumber> {
    match era.set() {
        Some(EraSet::Medieval) => Some(medieval(7)),
        Some(EraSet::Modern) => Some(modern(7)),
        Some(EraSet::Future) => Some(future(6)),
        Some(EraSet::Shared) => Some(shared(2)),
        _ => None,
    }
}

/// What stands on the base of a blown-up receiver, by the era 1 to 4: medieval 8, modern 8,
/// future 7 and shared 3. Era 0 has none.
#[must_use]
pub const fn receiver_wreck(era: EraNumber) -> Option<AnimationNumber> {
    match era.set() {
        Some(EraSet::Medieval) => Some(medieval(8)),
        Some(EraSet::Modern) => Some(modern(8)),
        Some(EraSet::Future) => Some(future(7)),
        Some(EraSet::Shared) => Some(shared(3)),
        _ => None,
    }
}

/// Wheels `number` turning: wheels 0 to 3 are stone age 5 to 8, 4 to 7 medieval 9 to 12,
/// 9 to 13 modern 9 to 13, 16 to 20 future 8 to 12, and 21 and 22 shared 4 and 5. Wheels 8,
/// 14, 15 and any above 22 have none.
#[must_use]
pub fn wheels(number: u8) -> Option<AnimationNumber> {
    let number = u16::from(number);
    match number {
        0..=3 => Some(stone_age(5 + number)),
        4..=7 => Some(medieval(9 + number - 4)),
        9..=13 => Some(modern(number)),
        16..=20 => Some(future(8 + number - 16)),
        21 | 22 => Some(shared(4 + number - 21)),
        _ => None,
    }
}

/// The firing animations of the stone age group.
pub mod stone_age {
    use super::{AnimationNumber, stone_age};

    /// Place 9 (9): the stone age Catapult fires, models 20 to 30 and then 17 to 20.
    pub const CATAPULT: AnimationNumber = stone_age(9);
    /// Place 10 (10): the Lava Thrower fires, models 31 to 36.
    pub const LAVA_THROWER: AnimationNumber = stone_age(10);
    /// Place 11 (11): the Homing Rocks fires, models 38 to 42 and then 38.
    pub const HOMING_ROCKS: AnimationNumber = stone_age(11);
    /// Place 12 (12): the Stalag Blaster fires, models 11 to 16.
    pub const STALAG_BLASTER: AnimationNumber = stone_age(12);
    /// Place 13 (13): the Ice Blaster fires, models 49 to 53.
    pub const ICE_BLASTER: AnimationNumber = stone_age(13);
    /// Place 14 (14): the Rock Cannon fires, models 43 to 48.
    pub const ROCK_CANNON: AnimationNumber = stone_age(14);
}

/// The firing animations of the medieval group.
pub mod medieval {
    use super::{AnimationNumber, medieval};

    /// Place 13 (4,109): the Ballista fires, models 157 and then 153 to 157.
    pub const BALLISTA: AnimationNumber = medieval(13);
    /// Place 14 (4,110): the Small Cannon fires.
    pub const SMALL_CANNON: AnimationNumber = medieval(14);
    /// Place 15 (4,111): the Large Cannon fires.
    pub const LARGE_CANNON: AnimationNumber = medieval(15);
    /// Place 16 (4,112): the Flechette Gun fires.
    pub const FLECHETTE_GUN: AnimationNumber = medieval(16);
    /// Place 17 (4,113): the Lightning Rod fires.
    pub const LIGHTNING_ROD: AnimationNumber = medieval(17);
    /// Place 18 (4,114): the medieval Catapult fires.
    pub const CATAPULT: AnimationNumber = medieval(18);
}

/// The firing animations of the modern group, and the pieces of the Incendiary Cannon's shot.
pub mod modern {
    use super::{AnimationNumber, modern};

    /// Place 14 (8,206): the Machine Gun fires, models 299 and 300 and ending on 298.
    pub const MACHINE_GUN: AnimationNumber = modern(14);
    /// Place 15 (8,207): models 307 to 313, straight after the cannon's model 306. The run
    /// ends on the incendiary cannon's 313, so this is the least sure of the weapon matches.
    pub const CANNON: AnimationNumber = modern(15);
    /// Place 16 (8,208): the
    /// [`IncendiaryFragment`](tt_formats::objects::Projectile::IncendiaryFragment), each of the
    /// eight pieces the Incendiary Cannon's shot breaks into, models 331 to 334 over and over.
    pub const INCENDIARY_PIECE: AnimationNumber = modern(16);
    /// Place 17 (8,209): the Heap Launcher fires.
    pub const HEAP_LAUNCHER: AnimationNumber = modern(17);
    /// Place 18 (8,210): the Grenade Launcher fires.
    pub const GRENADE_LAUNCHER: AnimationNumber = modern(18);
    /// Place 19 (8,211): the Heavy Machine Gun fires.
    pub const HEAVY_MACHINE_GUN: AnimationNumber = modern(19);
}

/// The firing animations of the future group.
pub mod future {
    use super::{AnimationNumber, future};

    /// Place 13 (12,301): the Twin Autocannon fires.
    pub const TWIN_AUTOCANNON: AnimationNumber = future(13);
    /// Place 14 (12,302): the Plasma Cannon fires.
    pub const PLASMA_CANNON: AnimationNumber = future(14);
    /// Place 15 (12,303): the Ripple Rocket fires.
    pub const RIPPLE_ROCKET: AnimationNumber = future(15);
    /// Place 16 (12,304): the Blast Cannon fires.
    pub const BLAST_CANNON: AnimationNumber = future(16);
    /// Place 17 (12,305): models 549 to 551 over and over, three one-face models with no
    /// picture. What starts it is not known.
    pub const FUTURE_17: AnimationNumber = future(17);
    /// Place 18 (12,306): the Ripper fires.
    pub const RIPPER: AnimationNumber = future(18);
    /// Place 19 (12,307): the Electro Beam fires.
    pub const ELECTRO_BEAM: AnimationNumber = future(19);
}

/// The fixed animations of the shared group.
pub mod shared {
    use super::{AnimationNumber, shared};

    /// Place 6 (16,390): the Persuader Beam fires, models 834 to 838. The name is
    /// the game's spelling.
    pub const PERSAUDER_BEAM: AnimationNumber = shared(6);
    /// Place 7 (16,391): the Hunter Killer fires.
    pub const HUNTER_KILLER: AnimationNumber = shared(7);
    /// Place 8 (16,392): the Roton fires.
    pub const ROTON: AnimationNumber = shared(8);
    /// Place 9 (16,393): the Vortex Cannon fires.
    pub const VORTEX_CANNON: AnimationNumber = shared(9);
    /// Place 10 (16,394): the Rubber Dart Gun fires.
    pub const RUBBER_DART_GUN: AnimationNumber = shared(10);
    /// Place 11 (16,395): the ABC Cannon fires.
    pub const ABC_CANNON: AnimationNumber = shared(11);
    /// Place 12 (16,396): the Pinball Gun fires.
    pub const PINBALL_GUN: AnimationNumber = shared(12);
    /// Place 13 (16,397): the flame the four flamethrowers' firing routines make, models
    /// 822 to 833.
    pub const FLAME: AnimationNumber = shared(13);
    /// Place 14 (16,398): the pointer's marker as it is made.
    pub const POINTER_MARKER: AnimationNumber = shared(14);
    /// Place 15 (16,399): the pointer over one of the player's own tanks.
    pub const SIGN_OWN_TANK: AnimationNumber = shared(15);
    /// Place 16 (16,400): the sign the marker's kind 2 stands for, model 664 held. No path of
    /// the pointer starts it, and what it is for is not known.
    pub const SHARED_16: AnimationNumber = shared(16);
    /// Place 17 (16,401): the pointer over ground the chosen tanks can be sent to.
    pub const SIGN_GROUND: AnimationNumber = shared(17);
    /// Place 18 (16,402): the pointer over something the chosen tanks get no order for.
    pub const SIGN_NO_ORDER: AnimationNumber = shared(18);
    /// Place 19 (16,403): the pointer over a target.
    pub const SIGN_TARGET: AnimationNumber = shared(19);
    /// Place 20 (16,404): the sign the marker's kind 6 stands for, the frames of place 21.
    /// No path of the pointer starts it, and what it is for is not known.
    pub const SHARED_20: AnimationNumber = shared(20);
    /// Place 21 (16,405): the pointer over an object tanks load.
    pub const SIGN_LOAD: AnimationNumber = shared(21);
    /// Place 22 (16,406): models 680 to 684 over and over, the bubble's model and the four
    /// after it. What starts it is not known.
    pub const SHARED_22: AnimationNumber = shared(22);
    /// Place 23 (16,407): a sheep turning to face a step and walking it.
    pub const SHEEP_WALKS: AnimationNumber = shared(23);
    /// Place 24 (16,408): a sheep on the part-o-matic's ring, and every
    /// [`TurretSideShot`](tt_formats::objects::Projectile::TurretSideShot).
    pub const SHEEP_RUNS: AnimationNumber = shared(24);
    /// Place 25 (16,409): a sheep dying.
    pub const SHEEP_DIES: AnimationNumber = shared(25);
    /// Place 26 (16,410): a sheep turning black.
    pub const SHEEP_TURNS_BLACK: AnimationNumber = shared(26);
    /// Place 27 (16,411): a sheep grazing.
    pub const SHEEP_GRAZES: AnimationNumber = shared(27);
    /// Place 28 (16,412): a sheep in water or the dip, or carried over lava or acid.
    pub const SHEEP_WADES: AnimationNumber = shared(28);
    /// Place 29 (16,413): a sheep about to sneeze.
    pub const SHEEP_SNIFFS: AnimationNumber = shared(29);
    /// Place 30 (16,414): a sheep panting: tired, in the air, in another liquid or carried
    /// over dry ground.
    pub const SHEEP_PANTS: AnimationNumber = shared(30);
    /// Place 31 (16,415): a sheep landed after the ring, or cured by the dip.
    pub const SHEEP_STANDS: AnimationNumber = shared(31);
    /// Place 32 (16,416): a sheep sneezed on.
    pub const SHEEP_SNEEZED_ON: AnimationNumber = shared(32);
    /// Place 33 (16,417): a sheep stepping to a direction 5 to 7 places on from its old one,
    /// or half the time to one 0 or 4 places on.
    pub const SHEEP_STEPS_ONE_WAY: AnimationNumber = shared(33);
    /// Place 34 (16,418): a sheep stepping to a direction 1 to 3 places on from its old one,
    /// or the other half of the time to one 0 or 4 places on.
    pub const SHEEP_STEPS_OTHER_WAY: AnimationNumber = shared(34);
    /// Place 35 (16,419): the turret's main gun firing; the shot leaves on model 946.
    pub const TURRET_FIRES: AnimationNumber = shared(35);
    /// Place 36 (16,420): the turret's top piece hit.
    pub const TURRET_HIT: AnimationNumber = shared(36);
    /// Place 37 (16,421): the turret's top piece on
    /// [`TriggerAction::OpenObject`](tt_formats::level::TriggerAction::OpenObject); it wakes
    /// on the last frame, model 941.
    pub const TURRET_WAKES: AnimationNumber = shared(37);
    /// Place 38 (16,422): the turret's middle piece on
    /// [`TriggerAction::OpenObject`](tt_formats::level::TriggerAction::OpenObject).
    pub const TURRET_MIDDLE_OPENS: AnimationNumber = shared(38);
}
