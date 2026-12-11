//! The numbers that name the game's objects: type numbers, the numbers of the parts a tank is
//! built from, and the object classes.
//!
//! Every kind of object has a type number from 0 to 981, which the game works out from a
//! class, a kind and a number. The type number indexes the hit point, armour and mass tables
//! and names the object's model.

use crate::era::EraSet;
use crate::raw::{OutOfRange, Unknown, number, raw_enum};
use crate::record::Key;

number! {
    /// The number of an object type, which is also the number of its model.
    pub struct TypeNumber(u16), 982, "object type"
}

number! {
    /// The number of a set of wheels, tracks or a hover base.
    pub struct WheelNumber(u8), 25, "wheel"
}

number! {
    /// The number of an engine.
    pub struct EngineNumber(u8), 14, "engine"
}

number! {
    /// The number of a weapon.
    pub struct WeaponNumber(u8), 80, "weapon"
}

number! {
    /// The number of a projectile.
    pub struct ProjectileNumber(u8), 61, "projectile"
}

number! {
    /// The number of a surface. Surfaces 0 to 4 are the five height bands of a level.
    pub struct SurfaceNumber(u8), 7, "surface"
}

number! {
    /// One of the five height bands of a level's terrain, lowest first. The band of a square
    /// picks its tiles, how well each set of wheels crosses it and its surface.
    pub struct Band(u8), 5, "height band"
}

impl From<Band> for SurfaceNumber {
    fn from(band: Band) -> Self {
        Self(band.0)
    }
}

/// What the game's tables hold for a part with no object type.
const NO_TYPE: u16 = 65_535;

/// The type number of each set of wheels, as the game's table has it.
const WHEEL_TYPES: [u16; WheelNumber::COUNT] = [
    0, 2, 4, 6, 134, 136, 138, 140, 142, 283, 285, 287, 289, 291, 293, 422, 423, 425, 427, 429, 431, 559,
    561, 563, 564,
];

/// The type number of each engine, as the game's table has it.
const ENGINE_TYPES: [u16; EngineNumber::COUNT] = [
    8, 9, 10, 143, 144, 145, 294, 295, 296, 433, 434, 435, 565, NO_TYPE,
];

/// The weapons that have a type number, as the game's table has them: weapon number, then type.
const WEAPONS_WITH_TYPES: [(u8, u16); 35] = [
    (1, 11),
    (2, 20),
    (3, 31),
    (4, 37),
    (7, 38),
    (8, 43),
    (9, 49),
    (16, 146),
    (18, 163),
    (19, 158),
    (20, 159),
    (21, 157),
    (22, 172),
    (27, 183),
    (32, 297),
    (34, 298),
    (36, 301),
    (37, 306),
    (38, 313),
    (39, 314),
    (41, 321),
    (48, 436),
    (50, 437),
    (51, 442),
    (52, 448),
    (54, 452),
    (55, 457),
    (59, 464),
    (64, 834),
    (65, 839),
    (66, 854),
    (67, 862),
    (68, 867),
    (69, 872),
    (70, 876),
];

/// The type number of a radar dish for each set its owner's era can be.
const RADAR_TYPES: [u16; EraSet::ALL.len()] = [60, 199, 337, 475, 566];

/// The first type number past each model set. Types from there to 981 have no model.
const MODEL_SET_ENDS: [(EraSet, u16); EraSet::ALL.len()] = [
    (EraSet::StoneAge, 134),
    (EraSet::Medieval, 283),
    (EraSet::Modern, 422),
    (EraSet::Future, 559),
    (EraSet::Shared, 980),
];

impl TypeNumber {
    /// The model set the type's model is in. The type numbers count through the four era sets
    /// and then the shared set; the last two types lie beyond the models.
    #[must_use]
    pub fn model_set(self) -> Option<EraSet> {
        self.model().map(|(set, _)| set)
    }

    /// The type's model as the set it is in and its place within the set, from 0. The type
    /// number is the model number: the game's table holds the models of the four era
    /// sets and then of the shared set in one run.
    #[must_use]
    pub fn model(self) -> Option<(EraSet, usize)> {
        let mut first = 0;
        for (set, end) in MODEL_SET_ENDS {
            if self.0 < end {
                return Some((set, usize::from(self.0 - first)));
            }
            first = end;
        }
        None
    }

    fn from_table(entry: u16) -> Option<Self> {
        Self::try_from(entry).ok()
    }
}

impl WheelNumber {
    /// The wheels' object type.
    #[must_use]
    pub fn type_number(self) -> Option<TypeNumber> {
        TypeNumber::from_table(WHEEL_TYPES[self.index()])
    }
}

impl EngineNumber {
    /// The engine's object type. The last engine of the table has none.
    #[must_use]
    pub fn type_number(self) -> Option<TypeNumber> {
        TypeNumber::from_table(ENGINE_TYPES[self.index()])
    }
}

impl WeaponNumber {
    /// The weapon's object type. 35 of the 80 weapons have one.
    #[must_use]
    pub fn type_number(self) -> Option<TypeNumber> {
        let (_, entry) = WEAPONS_WITH_TYPES.iter().find(|(weapon, _)| *weapon == self.0)?;
        TypeNumber::from_table(*entry)
    }
}

/// The object type of a radar dish whose owner's era picks `set`.
#[must_use]
pub fn radar_type_number(set: EraSet) -> Option<TypeNumber> {
    TypeNumber::from_table(RADAR_TYPES[set.index()])
}

raw_enum! {
    /// A weapon the game names: 35 of the 80 weapon numbers, the ones with an object type, a
    /// firing routine and a name. Each takes the name the game shows for it, with its era in
    /// front where two eras share one. Weapons 64 to 70 are in the set every era shares.
    pub enum Weapon(u8) as "named weapon" {
        /// The stone age Stalag Blaster (weapon 1), which lobs its shot.
        StalagBlaster = 1,
        /// The stone age Catapult (weapon 2), which lobs its shot.
        StoneAgeCatapult = 2,
        /// The stone age Lava Thrower (weapon 3), which shoots straight.
        LavaThrower = 3,
        /// The stone age Flamethrower (weapon 4): its shot and a burst of flame. Once the flame
        /// thrower cheat is made it drops the Lava Thrower's shot as well.
        StoneAgeFlamethrower = 4,
        /// The stone age Homing Rocks (weapon 7), thrown unaimed with the tank's speed.
        HomingRocks = 7,
        /// The stone age Rock Cannon (weapon 8).
        RockCannon = 8,
        /// The stone age Ice Blaster (weapon 9), which lobs up to seven shots in a fan.
        IceBlaster = 9,
        /// The medieval Small Cannon (weapon 16).
        SmallCannon = 16,
        /// The medieval Large Cannon (weapon 18), which shakes the ground under its tank.
        LargeCannon = 18,
        /// The medieval Flamethrower (weapon 19): its shot and a burst of flame.
        MedievalFlamethrower = 19,
        /// The medieval Flechette Gun (weapon 20).
        FlechetteGun = 20,
        /// The medieval Ballista (weapon 21), which lobs its shot.
        Ballista = 21,
        /// The medieval Catapult (weapon 22), which lobs two shots, one from each side.
        MedievalCatapult = 22,
        /// The medieval Lightning Rod (weapon 27), with sparks round the rod while it fires.
        LightningRod = 27,
        /// The modern Flamethrower (weapon 32): its shot and a burst of flame.
        ModernFlamethrower = 32,
        /// The modern Machine Gun (weapon 34), whose barrels take turns.
        MachineGun = 34,
        /// The modern Grenade Launcher (weapon 36), which lobs four shots.
        GrenadeLauncher = 36,
        /// The modern Cannon (weapon 37).
        Cannon = 37,
        /// The modern Incendiary Cannon (weapon 38), which lobs its shot.
        IncendiaryCannon = 38,
        /// The modern Heap Launcher (weapon 39), which shakes the ground under its tank.
        HeapLauncher = 39,
        /// The modern Heavy Machine Gun (weapon 41), which throws out a spent case half the time.
        HeavyMachineGun = 41,
        /// The future Flamethrower (weapon 48): its shot and a burst of flame.
        FutureFlamethrower = 48,
        /// The future Ripper (weapon 50).
        Ripper = 50,
        /// The future Blast Cannon (weapon 51).
        BlastCannon = 51,
        /// The future Twin Autocannon (weapon 52), whose barrels take turns.
        TwinAutocannon = 52,
        /// The future Plasma Cannon (weapon 54).
        PlasmaCannon = 54,
        /// The future Ripple Rocket (weapon 55), whose three barrels take turns.
        RippleRocket = 55,
        /// The future Electro Beam (weapon 59).
        ElectroBeam = 59,
        /// The shared Persuader Beam (weapon 64), which the game's data spells PERSAUDER BEAM.
        PersuaderBeam = 64,
        /// The shared Hunter Killer (weapon 65), whose projectile circles its target and fires
        /// at it.
        HunterKiller = 65,
        /// The shared Roton (weapon 66).
        Roton = 66,
        /// The shared Vortex Cannon (weapon 67).
        VortexCannon = 67,
        /// The shared Rubber Dart Gun (weapon 68).
        RubberDartGun = 68,
        /// The shared ABC Cannon (weapon 69), which lobs up to five shots in a fan.
        AbcCannon = 69,
        /// The shared Pinball Gun (weapon 70), which lobs its shot.
        PinballGun = 70,
    }
}

impl Weapon {
    /// The weapon's number.
    #[must_use]
    pub const fn number(self) -> WeaponNumber {
        WeaponNumber(self.raw())
    }
}

impl TryFrom<WeaponNumber> for Weapon {
    type Error = Unknown;

    /// The named weapon of `number`, which 45 of the 80 numbers do not have.
    fn try_from(number: WeaponNumber) -> Result<Self, Unknown> {
        Self::try_from(number.0)
    }
}

impl From<Weapon> for WeaponNumber {
    fn from(weapon: Weapon) -> Self {
        weapon.number()
    }
}

raw_enum! {
    /// A projectile, by its number: all 61. One that a single weapon fires takes that weapon's
    /// name, so [`Projectile::Ballista`] is what [`Weapon::Ballista`] throws. The 19 with no
    /// object type and nothing that makes them keep their numbers.
    pub enum Projectile(u8) as "projectile" {
        /// Projectile 0, which has no object type and nothing that makes it.
        Projectile0 = 0,
        /// The stone age Stalag Blaster's shot (projectile 1): lobbed, it points along its
        /// flight and ends in three tumbling pieces.
        StalagBlaster = 1,
        /// The stone age Catapult's shot (projectile 2): lobbed, it puffs explosions and ends in
        /// five pieces.
        StoneAgeCatapult = 2,
        /// The stone age Lava Thrower's shot (projectile 3), which the stone age Flamethrower
        /// drops too once its cheat is made: it leaves heat hazes and ends in smoke and an
        /// explosion.
        LavaThrower = 3,
        /// The stone age Flamethrower's flame (projectile 4): it has no model, sets what it
        /// hits burning and ends in six heat hazes.
        StoneAgeFlamethrower = 4,
        /// Projectile 5, which has no object type and nothing that makes it.
        Projectile5 = 5,
        /// Projectile 6, which has no object type and nothing that makes it.
        Projectile6 = 6,
        /// The stone age Homing Rocks' shot (projectile 7), which homes on its target for 80
        /// steps.
        HomingRocks = 7,
        /// The stone age Rock Cannon's shot (projectile 8), whose hit leaves a bouncing copy of
        /// its model.
        RockCannon = 8,
        /// The stone age Ice Blaster's shot (projectile 9), which freezes what it hits for 60
        /// steps.
        IceBlaster = 9,
        /// Projectile 10, which has no object type and nothing that makes it. Each hit counts
        /// down the hits it takes, and once they run out it lives 50 steps more.
        Projectile10 = 10,
        /// The medieval Small Cannon's shot (projectile 11).
        SmallCannon = 11,
        /// Projectile 12, which has no object type and nothing that makes it.
        Projectile12 = 12,
        /// The medieval Large Cannon's shot (projectile 13), which ends in an explosion, three
        /// more thrown out and a shake.
        LargeCannon = 13,
        /// The medieval Flamethrower's flame (projectile 14), as the stone age one.
        MedievalFlamethrower = 14,
        /// The medieval Flechette Gun's shot (projectile 15), which spins as it flies. Its hit
        /// throws a spark back.
        FlechetteGun = 15,
        /// The medieval Ballista's shot (projectile 16): lobbed, it leaves a trail of copies of
        /// its model.
        Ballista = 16,
        /// The medieval Catapult's shot (projectile 17): it smokes, sets itself alight as it
        /// falls and ends in seven pieces.
        MedievalCatapult = 17,
        /// Projectile 18, which has no object type and nothing that makes it.
        Projectile18 = 18,
        /// Projectile 19, which has no object type and nothing that makes it. Its hit adds 12
        /// steps to a tank's wait, does no harm and does not end it.
        Projectile19 = 19,
        /// Projectile 20, which has no object type and nothing that makes it.
        Projectile20 = 20,
        /// Projectile 21, which has no object type and nothing that makes it.
        Projectile21 = 21,
        /// The medieval Lightning Rod's shot (projectile 22): it has no model, its hit adds 60
        /// steps to a tank's wait and its end draws a bolt from the rod.
        LightningRod = 22,
        /// The modern Flamethrower's flame (projectile 23), as the stone age one.
        ModernFlamethrower = 23,
        /// Projectile 24, which has no object type and nothing that makes it.
        Projectile24 = 24,
        /// The modern Machine Gun's shot (projectile 25).
        MachineGun = 25,
        /// Projectile 26, which has no object type and nothing that makes it.
        Projectile26 = 26,
        /// The modern Grenade Launcher's shot (projectile 27): lobbed, it ends in five pieces
        /// that run out along the ground.
        GrenadeLauncher = 27,
        /// The modern Cannon's shot (projectile 28).
        Cannon = 28,
        /// The modern Incendiary Cannon's shot (projectile 29): lobbed, it breaks into up to
        /// eight of [`Projectile::IncendiaryFragment`].
        IncendiaryCannon = 29,
        /// A piece of the Incendiary Cannon's shot (projectile 30), which smokes as it falls.
        IncendiaryFragment = 30,
        /// The modern Heap Launcher's shot (projectile 31), which ends in an explosion and a
        /// shake.
        HeapLauncher = 31,
        /// Projectile 32, which has no object type and nothing that makes it.
        Projectile32 = 32,
        /// The modern Heavy Machine Gun's shot (projectile 33).
        HeavyMachineGun = 33,
        /// The future Flamethrower's flame (projectile 34), as the stone age one.
        FutureFlamethrower = 34,
        /// Projectile 35, which has no object type and nothing that makes it.
        Projectile35 = 35,
        /// The future Ripper's shot (projectile 36): it leaves a helix of sparks and goes on
        /// through anything but a part-o-matic.
        Ripper = 36,
        /// The future Blast Cannon's shot (projectile 37), which ends in a shake and 36 pieces
        /// thrown out all round it.
        BlastCannon = 37,
        /// The future Twin Autocannon's shot (projectile 38).
        TwinAutocannon = 38,
        /// Projectile 39, which has no object type and nothing that makes it.
        Projectile39 = 39,
        /// The future Plasma Cannon's shot (projectile 40), which ends in an explosion raised
        /// above it.
        PlasmaCannon = 40,
        /// The future Ripple Rocket's shot (projectile 41), which speeds up along its nose with
        /// a flame at its tail.
        RippleRocket = 41,
        /// Projectile 42, which has no object type and nothing that makes it.
        Projectile42 = 42,
        /// Projectile 43, which has no object type and nothing that makes it.
        Projectile43 = 43,
        /// Projectile 44, which has no object type and nothing that makes it.
        Projectile44 = 44,
        /// The future Electro Beam's shot (projectile 45): it has no model and flies in a ring
        /// and a trail of sparks.
        ElectroBeam = 45,
        /// The shared Rubber Dart Gun's shot (projectile 46), which sticks to the part it hits
        /// and blinks and smokes through its last 20 steps.
        RubberDartGun = 46,
        /// The shared ABC Cannon's shot (projectile 47), which is lobbed.
        AbcCannon = 47,
        /// Projectile 48, which has no object type and nothing that makes it.
        Projectile48 = 48,
        /// A mine a level lays (projectile 49): it arms when a tank comes within its blast
        /// radius and goes off once its count has run.
        Mine = 49,
        /// A mine a level lays for one player (projectile 50): hidden from every other player,
        /// it ends on the next thing it meets once it has hung from a crane, and one a level
        /// lays starts as if it had. The game gives it no name; this one is from what it does.
        HiddenMine = 50,
        /// A bomb a level lays (projectile 51): once it has hung from a crane it burns itself
        /// away and blows up. The game gives it no name; this one is from what it does.
        Bomb = 51,
        /// The shared Pinball Gun's shot (projectile 52): lobbed, its hit does harm and it
        /// bounces on.
        PinballGun = 52,
        /// The shared Persuader Beam's shot (projectile 53), which a sheep sneezes too: it
        /// leaves a trail of sparks, sneezes on a sheep it hits and adds 80 steps to a tank's
        /// wait.
        PersuaderBeam = 53,
        /// Projectile 54, which has no object type and nothing that makes it.
        Projectile54 = 54,
        /// What the shared Hunter Killer sends out (projectile 55): it circles its target for
        /// 160 steps, fires ten of [`Projectile::HunterKillerShot`] and flies home.
        HunterKiller = 55,
        /// What the Hunter Killer (projectile 55) fires at its target (projectile 56).
        HunterKillerShot = 56,
        /// The shared Roton's shot (projectile 57), which flies at its target spinning and
        /// turns a tank it hits.
        Roton = 57,
        /// The shared Vortex Cannon's shot (projectile 58), which draws bolts to the tanks
        /// within 8 map points and flattens a tank it hits.
        VortexCannon = 58,
        /// The shot of the turret's main gun (projectile 59).
        TurretMainShot = 59,
        /// The shot of the turret's six side guns (projectile 60), which runs along the ground
        /// at the keyboard player's nearest tank. Its model is a sheep's.
        TurretSideShot = 60,
    }
}

/// Every projectile number has a member of [`Projectile`], at its own place in
/// [`Projectile::ALL`].
const _: () = {
    assert!(Projectile::ALL.len() == ProjectileNumber::COUNT);
    let mut number = 0;
    while number < Projectile::ALL.len() {
        assert!(Projectile::ALL[number].raw() as usize == number);
        number += 1;
    }
};

impl Projectile {
    /// The projectile's number.
    #[must_use]
    pub const fn number(self) -> ProjectileNumber {
        ProjectileNumber(self.raw())
    }
}

impl From<ProjectileNumber> for Projectile {
    fn from(number: ProjectileNumber) -> Self {
        Self::ALL[number.index()]
    }
}

impl From<Projectile> for ProjectileNumber {
    fn from(projectile: Projectile) -> Self {
        projectile.number()
    }
}

raw_enum! {
    /// The sort of part a tank is built from. A tank is a stack of at most one set of wheels,
    /// then engines, then weapons, with a radar dish on top.
    pub enum PartKind(u8) as "part kind" {
        /// Wheels, tracks or a hover base.
        Wheels = 0,
        /// An engine.
        Engine = 1,
        /// A weapon.
        Weapon = 2,
        /// A radar dish.
        Radar = 3,
    }
}

/// Why a kind byte and a number byte are not a part.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum PartError {
    /// The kind byte names no sort of part.
    #[error(transparent)]
    Kind(#[from] Unknown),
    /// The number is past the end of the kind's table.
    #[error(transparent)]
    Number(#[from] OutOfRange),
}

/// One part of a tank.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum Part {
    /// A set of wheels, tracks or a hover base.
    Wheels(WheelNumber),
    /// An engine.
    Engine(EngineNumber),
    /// A weapon.
    Weapon(WeaponNumber),
    /// A radar dish, with the number of the player it belongs to.
    Radar(u8),
}

impl Part {
    /// The part a kind byte and a number byte name, as a level and the era table hold them.
    ///
    /// # Errors
    ///
    /// [`PartError`] for a kind above 3 or a number past the end of the kind's table.
    pub fn new(kind: u8, number: u8) -> Result<Self, PartError> {
        Ok(match PartKind::try_from(kind)? {
            PartKind::Wheels => Self::Wheels(number.try_into()?),
            PartKind::Engine => Self::Engine(number.try_into()?),
            PartKind::Weapon => Self::Weapon(number.try_into()?),
            PartKind::Radar => Self::Radar(number),
        })
    }

    /// The part a 16-bit part code names, as a tank type holds it: the kind in the high byte and
    /// the number in the low.
    ///
    /// # Errors
    ///
    /// As [`Part::new`].
    pub fn from_code(code: u16) -> Result<Self, PartError> {
        let [number, kind] = code.to_le_bytes();
        Self::new(kind, number)
    }

    /// The sort of part.
    #[must_use]
    pub fn kind(self) -> PartKind {
        match self {
            Self::Wheels(_) => PartKind::Wheels,
            Self::Engine(_) => PartKind::Engine,
            Self::Weapon(_) => PartKind::Weapon,
            Self::Radar(_) => PartKind::Radar,
        }
    }

    /// The part's number within its kind. A radar's is its owner's player number.
    #[must_use]
    pub fn number(self) -> u8 {
        match self {
            Self::Wheels(wheels) => wheels.get(),
            Self::Engine(engine) => engine.get(),
            Self::Weapon(weapon) => weapon.get(),
            Self::Radar(player) => player,
        }
    }

    /// The part's object type. A radar's depends on its owner's era, which
    /// [`radar_type_number`] takes, so a radar gives `None` here.
    #[must_use]
    pub fn type_number(self) -> Option<TypeNumber> {
        match self {
            Self::Wheels(wheels) => wheels.type_number(),
            Self::Engine(engine) => engine.type_number(),
            Self::Weapon(weapon) => weapon.type_number(),
            Self::Radar(_) => None,
        }
    }
}

/// How a class turns a kind and a number into a type number.
#[derive(Clone, Copy)]
enum Rule {
    /// The parts of a tank, by their own tables.
    TankPart,
    /// One type whatever the kind and the number.
    Always(u16),
    /// The kind indexes the list. Classes that go by era take an era number as the kind.
    ByKind(&'static [u16]),
    /// As [`Rule::ByKind`], with `step` added when the number is not 0.
    ByKindStepped(&'static [u16], i16),
    /// Only the kinds listed have a type.
    ByListedKind(&'static [(u8, u16)]),
    /// Only kind `kind` has types, and of it only the numbers listed.
    ByListedNumber { kind: u8, types: &'static [(u8, u16)] },
    /// No type: the object has no model.
    NoModel,
}

macro_rules! classes {
    ($($(#[$doc:meta])* $name:ident = $number:literal => $rule:expr,)+) => {
        raw_enum! {
            /// The class of an object, which the hit rules go by, and the first of the three
            /// numbers a type number is worked out from. Nothing makes an object of class 4 to 8,
            /// 12 or 18, and they have no member.
            pub enum ObjectClass(u8) as "object class" {
                $($(#[$doc])* $name = $number,)+
            }
        }

        impl ObjectClass {
            fn rule(self) -> Rule {
                match self {
                    $(Self::$name => $rule,)+
                }
            }
        }
    };
}

/// The object type of each projectile number that has one, from the game's table of 61
/// entries.
const PROJECTILE_TYPES: [(u8, u16); 36] = [
    (1, 54),
    (2, 55),
    (3, 56),
    (7, 57),
    (8, 59),
    (9, 58),
    (11, 193),
    (13, 194),
    (15, 195),
    (16, 197),
    (17, 196),
    (25, 327),
    (27, 328),
    (28, 329),
    (29, 330),
    (30, 331),
    (31, 335),
    (33, 336),
    (36, 469),
    (37, 470),
    (38, 471),
    (40, 472),
    (41, 473),
    (46, 573),
    (47, 574),
    (49, 655),
    (50, 657),
    (51, 686),
    (52, 567),
    (53, 568),
    (55, 569),
    (56, 570),
    (57, 571),
    (58, 572),
    (59, 978),
    (60, 726),
];

classes! {
    /// The parts a tank is built from (class 0).
    TankPart = 0 => Rule::TankPart,
    /// The projectiles, by projectile number (class 1).
    Projectile = 1 => Rule::ByListedKind(&PROJECTILE_TYPES),
    /// Class 2, taken to be the tank: always type 980, which lies past the models and whose
    /// record of the mass table a new tank starts its weight from.
    Tank = 2 => Rule::Always(980),
    /// The crane's magnet, by era (class 3).
    Magnet = 3 => Rule::ByKind(&[71, 200, 348, 486]),
    /// A boulder or a sheep (class 9): kind 0, with the numbers 0 (a boulder), 1 (the crystal,
    /// which no level places) and 4 (a sheep) only.
    BoulderOrSheep = 9 => Rule::ByListedNumber { kind: 0, types: &[(0, 575), (1, 576), (4, 593)] },
    /// The crane's flyer, by era (class 10).
    Flyer = 10 => Rule::ByKind(&[73, 201, 349, 487]),
    /// What the crane's magnet hangs from, with no model (class 11).
    Carrier = 11 => Rule::NoModel,
    /// A part-o-matic's holder, with no model, which holds its hopper, ring and funnel together
    /// (class 13): always type 981, which lies past the models.
    Machine = 13 => Rule::Always(981),
    /// The part-o-matic's hopper, by era (class 14).
    Hopper = 14 => Rule::ByKind(&[61, 214, 338, 476]),
    /// The part-o-matic's ring, by era (class 15).
    Ring = 15 => Rule::ByKind(&[62, 215, 339, 477]),
    /// The part-o-matic's funnel on its post, by era (class 16).
    Funnel = 16 => Rule::ByKind(&[63, 216, 340, 478]),
    /// The transmitter, kind 17, by era (class 17).
    Transmitter = 17 => Rule::ByKind(&[100, 240, 379, 513]),
    /// A drop of liquid (class 19): kind 7, numbered by the liquid.
    Drop = 19 => Rule::ByListedNumber {
        kind: 7,
        types: &[(0, 646), (1, 647), (2, 648), (3, 649), (4, 650), (5, 651), (6, 652)],
    },
    /// The pickups (class 20): twelve kinds, of which 6 and 7 share a type.
    Pickup = 20 => Rule::ByKind(&[880, 881, 882, 883, 884, 885, 886, 886, 887, 888, 889, 890]),
    /// A gate's tower, by era, one type lower when the number is not 0 (class 21).
    GateTower = 21 => Rule::ByKindStepped(&[67, 220, 344, 482], -1),
    /// What holds a gate together, with no model (class 22).
    GateHolder = 22 => Rule::NoModel,
    /// A half of a gate's fence, by era, one type higher when the number is not 0 (class 23).
    GateFence = 23 => Rule::ByKindStepped(&[68, 221, 345, 483], 1),
    /// A length of wall, by era, and its end piece one type higher when the number is not 0
    /// (class 24).
    Wall = 24 => Rule::ByKindStepped(&[64, 217, 341, 479], 1),
    /// A switch, by era, with a fifth kind for the shared set (class 25).
    Switch = 25 => Rule::ByKind(&[70, 223, 347, 485, 895]),
    /// What holds a bubble and the object in it, with no model (class 26).
    BubbleHolder = 26 => Rule::NoModel,
    /// The bubble's shell (class 27).
    Bubble = 27 => Rule::Always(680),
    /// The crates, six kinds (class 28).
    Crate = 28 => Rule::ByKind(&[691, 692, 693, 694, 695, 696]),
    /// Class 29, which nothing in the game makes: always type 72.
    Unused29 = 29 => Rule::Always(72),
    /// A receiver, the holder of its three pieces, with no model (class 30).
    Receiver = 30 => Rule::NoModel,
    /// Piece A of a receiver, the base, by era, with a fifth kind (class 31).
    ReceiverBase = 31 => Rule::ByKind(&[115, 255, 394, 528, 898]),
    /// Piece B of a receiver, the ring of petals, by era, with a fifth kind (class 32).
    ReceiverPetals = 32 => Rule::ByKind(&[116, 256, 395, 529, 899]),
    /// Piece C of a receiver, the core, by era, with a fifth kind (class 33).
    ReceiverCore = 33 => Rule::ByKind(&[126, 266, 405, 539, 909]),
    /// A turret, the game's Boss Floss: the holder of its three pieces, with no model (class 34).
    TurretHolder = 34 => Rule::NoModel,
    /// The bottom piece of the turret (class 35).
    TurretBase = 35 => Rule::Always(974),
    /// The turret's middle piece (class 36).
    TurretMiddle = 36 => Rule::Always(973),
    /// The turret's top piece (class 37).
    TurretTop = 37 => Rule::Always(942),
}

impl ObjectClass {
    /// The type number the game gives an object of this class with `kind` and `number`, or
    /// `None` where it gives 65,535 for no such object. A radar dish gives `None`: its type goes
    /// by its owner's era, which [`radar_type_number`] takes.
    #[must_use]
    pub fn type_number(self, kind: u8, number: u8) -> Option<TypeNumber> {
        let listed = |types: &[(u8, u16)], key: u8| {
            types
                .iter()
                .find(|(listed, _)| *listed == key)
                .map(|(_, kind)| *kind)
        };
        let entry = match self.rule() {
            Rule::TankPart => return Part::new(kind, number).ok()?.type_number(),
            Rule::Always(entry) => entry,
            Rule::ByKind(types) => *types.get(usize::from(kind))?,
            Rule::ByKindStepped(types, step) => {
                let entry = *types.get(usize::from(kind))?;
                entry.checked_add_signed(if number == 0 { 0 } else { step })?
            }
            Rule::ByListedKind(types) => listed(types, kind)?,
            Rule::ByListedNumber { kind: only, types } if kind == only => listed(types, number)?,
            Rule::ByListedNumber { .. } | Rule::NoModel => return None,
        };
        TypeNumber::from_table(entry)
    }
}
