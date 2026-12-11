//! The object tables: ten pack items of fixed-size records that say how tough each object type
//! is and how each wheel, engine, weapon and projectile behaves.
//!
//! The game reads each table whole into a fixed array, so a table has one right size and every
//! parser here rejects any other. Tables 0 to 6 are loaded at each level's set-up. Angles count
//! 4,096 to a full turn.

mod numbers;

use std::convert::Infallible;

pub use numbers::{
    Band, EngineNumber, ObjectClass, Part, PartError, PartKind, Projectile, ProjectileNumber, SurfaceNumber,
    TypeNumber, Weapon, WeaponNumber, WheelNumber, radar_type_number,
};

use crate::bytes::WrongSize;
use crate::era::EraSet;
use crate::fixed::Fixed;
use crate::kali::{Chunk, PackItem};
use crate::parse::Parse;
use crate::raw::Unknown;
use crate::record::{self, Fields, Record, Table};

/// The hit points of every object type.
pub type HitPointTable = Table<TypeNumber, HitPoints>;

/// The armour of every object type.
pub type ArmourTable = Table<TypeNumber, Armour>;

/// The mass of every object type.
pub type MassTable = Table<TypeNumber, Mass>;

/// The wheel table.
pub type WheelTable = Table<WheelNumber, Wheel>;

/// The engine table.
pub type EngineTable = Table<EngineNumber, Engine>;

/// The weapon table.
pub type WeaponTable = Table<WeaponNumber, WeaponRecord>;

/// The fire envelope of each weapon, table 7 of the loader.
pub type FireEnvelopeTable = Table<WeaponNumber, FireEnvelope>;

/// The projectile table.
pub type ProjectileTable = Table<ProjectileNumber, ProjectileRecord>;

/// The surface table, table 9 of the loader.
pub type SurfaceTable = Table<SurfaceNumber, Surface>;

impl PackItem<'_> for HitPointTable {
    const CHUNK: Chunk = Chunk::HitPoints;
}

impl PackItem<'_> for ArmourTable {
    const CHUNK: Chunk = Chunk::Armour;
}

impl PackItem<'_> for MassTable {
    const CHUNK: Chunk = Chunk::Mass;
}

impl PackItem<'_> for WheelTable {
    const CHUNK: Chunk = Chunk::Wheels;
}

impl PackItem<'_> for EngineTable {
    const CHUNK: Chunk = Chunk::Engines;
}

impl PackItem<'_> for WeaponTable {
    const CHUNK: Chunk = Chunk::Weapons;
}

impl PackItem<'_> for FireEnvelopeTable {
    const CHUNK: Chunk = Chunk::FireEnvelopes;
}

impl PackItem<'_> for ProjectileTable {
    const CHUNK: Chunk = Chunk::Projectiles;
}

impl PackItem<'_> for SurfaceTable {
    const CHUNK: Chunk = Chunk::Surfaces;
}

/// The hit points of an object type, which the object creators copy into the new object.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct HitPoints(pub i16);

impl Record for HitPoints {
    const NAME: &'static str = "hit point table";
    type Bytes = [u8; 2];
    type Error = Infallible;

    fn read(bytes: &Self::Bytes) -> Result<Self, Infallible> {
        Ok(Self(i16::from_le_bytes(*bytes)))
    }
}

/// The armour of an object type: two values every new object of the type takes,
/// [`Armour::resistance`] and the value that holds [`Armour::class`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Armour(pub [u32; 2]);

impl Armour {
    const RESISTANCE_AT: usize = 0;
    const CLASS_AT: usize = 4;

    /// The first value, which comes off every entry of the armour table's row before a hit is
    /// scaled. It is 0 for every type on the retail disc.
    #[must_use]
    pub fn resistance(self) -> u32 {
        self.0[0]
    }

    /// The armour class, the row of the armour table a hit is scaled by: the low byte of the
    /// second value.
    #[must_use]
    pub fn class(self) -> u8 {
        let [class, ..] = self.0[1].to_le_bytes();
        class
    }
}

impl Record for Armour {
    const NAME: &'static str = "armour table";
    type Bytes = [u8; 8];
    type Error = Infallible;

    fn read(bytes: &Self::Bytes) -> Result<Self, Infallible> {
        Ok(Self([
            bytes.u32_at::<{ Self::RESISTANCE_AT }>(),
            bytes.u32_at::<{ Self::CLASS_AT }>(),
        ]))
    }
}

/// The mass of an object type.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Mass(pub Fixed);

impl Record for Mass {
    const NAME: &'static str = "mass table";
    type Bytes = [u8; 4];
    type Error = Infallible;

    fn read(bytes: &Self::Bytes) -> Result<Self, Infallible> {
        Ok(Self(Fixed::from_le_bytes(*bytes)))
    }
}

bitflags::bitflags! {
    /// The flag bits of a set of wheels.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
    pub struct WheelFlags: u32 {
        /// The wheels run on the ground. Only the hover bases, wheels 14, 20 and 24, lack it.
        /// They take the hovering mover, keep the tank in the air when fitted (its
        /// `STAYS_ALOFT` flag) and take their x and z angles from the velocity.
        const GROUNDED = 1;
        /// The tank floats (its `FLOATS` flag is set when the wheels are fitted), and its mover
        /// keeps gaining speed in a liquid off the ground. Set with [`Self::GROUNDED`] on wheels
        /// 3, 8, 13, 19 and 23.
        const AMPHIBIOUS = 1 << 1;
        const _ = !0;
    }
}

/// One set of wheels, tracks or a hover base.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub struct Wheel {
    /// Flag bits.
    pub flags: WheelFlags,
    /// The wheels' speed.
    pub speed: Fixed,
    /// What the speed is multiplied by on each terrain band, lowest band first. A
    /// multiplier of 0 means the wheels cannot cross that band.
    pub band_multipliers: [Fixed; Band::COUNT],
    /// Twelve bytes no code is known to read.
    pub unread: [u8; Wheel::UNREAD_BYTES],
}

impl Wheel {
    /// Bytes at the end of the record that no code is known to read.
    pub const UNREAD_BYTES: usize = 12;

    const FLAGS_AT: usize = 0;
    const SPEED_AT: usize = 4;
    const BAND_0_AT: usize = 8;
    const BAND_1_AT: usize = 12;
    const BAND_2_AT: usize = 16;
    const BAND_3_AT: usize = 20;
    const BAND_4_AT: usize = 24;
    const UNREAD_AT: usize = 28;
}

impl Record for Wheel {
    const NAME: &'static str = "wheel table";
    type Bytes = [u8; 40];
    type Error = Infallible;

    fn read(bytes: &Self::Bytes) -> Result<Self, Infallible> {
        Ok(Self {
            flags: WheelFlags::from_bits_retain(bytes.u32_at::<{ Self::FLAGS_AT }>()),
            speed: bytes.fixed_at::<{ Self::SPEED_AT }>(),
            band_multipliers: [
                bytes.fixed_at::<{ Self::BAND_0_AT }>(),
                bytes.fixed_at::<{ Self::BAND_1_AT }>(),
                bytes.fixed_at::<{ Self::BAND_2_AT }>(),
                bytes.fixed_at::<{ Self::BAND_3_AT }>(),
                bytes.fixed_at::<{ Self::BAND_4_AT }>(),
            ],
            unread: bytes.bytes_at::<{ Self::UNREAD_AT }, { Self::UNREAD_BYTES }>(),
        })
    }
}

/// A point an engine's exhaust comes from: two triples of 16.16 values that the game scales
/// by the tank's dimensions to place an effect.
pub type ExhaustPoint = [Fixed; 6];

/// One engine. Only the exhaust points in use, their count and the power are read by the game;
/// the record's other bytes hold whatever the tool that wrote the file left there.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Engine {
    /// How much power the engine gives its tank. Fitting the engine adds this to the tank's
    /// total, which the game compares with the tank's weapon count.
    pub power: u8,
    /// The exhaust points in use. The record's count is cut to the four it has room for, since
    /// the table's last record holds no sensible values.
    pub exhaust_points: Vec<ExhaustPoint>,
}

impl Engine {
    /// Exhaust points an engine record has room for.
    pub const EXHAUST_POINTS: usize = 4;

    const EXHAUST_POINT_BYTES: usize = 24;
    const EXHAUST_POINTS_AT: usize = 0;
    const EXHAUST_COUNT_AT: usize = 96;
    const POWER_AT: usize = 100;
}

impl Record for Engine {
    const NAME: &'static str = "engine table";
    type Bytes = [u8; 104];
    type Error = Infallible;

    fn read(bytes: &Self::Bytes) -> Result<Self, Infallible> {
        const VALUE_BYTES: usize = 4;
        let count = usize::from(bytes.u8_at::<{ Self::EXHAUST_COUNT_AT }>()).min(Self::EXHAUST_POINTS);
        let points: [u8; Self::EXHAUST_POINT_BYTES * Self::EXHAUST_POINTS] = bytes
            .bytes_at::<{ Self::EXHAUST_POINTS_AT }, { Self::EXHAUST_POINT_BYTES * Self::EXHAUST_POINTS }>();
        let (points, _) = points.as_chunks::<{ Self::EXHAUST_POINT_BYTES }>();
        let exhaust_points = points
            .iter()
            .take(count)
            .map(|point| {
                let (values, _) = point.as_chunks::<VALUE_BYTES>();
                let mut values = values.iter().copied().map(Fixed::from_le_bytes);
                std::array::from_fn(|_| values.next().unwrap_or(Fixed::ZERO))
            })
            .collect();
        Ok(Self {
            power: bytes.u8_at::<{ Self::POWER_AT }>(),
            exhaust_points,
        })
    }
}

bitflags::bitflags! {
    /// A weapon's flag bits.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
    pub struct WeaponFlags: u8 {
        /// The weapon's sound plays once at the start of a burst, where it would play at every
        /// shot. The stone age Catapult and the four Flamethrowers (weapons 2, 4, 19, 32 and
        /// 48) have it.
        const SOUND_PER_BURST = 1;
        /// The first animation number is used.
        const FIRST_ANIMATION = 1 << 1;
        /// The second animation number is used.
        const SECOND_ANIMATION = 1 << 2;
        /// A weapon with no target stays where it points. Without it the weapon swings back to
        /// the front.
        const HOLDS_AIM = 1 << 4;
        /// The first material animation number is used.
        const FIRST_MATERIAL = 1 << 5;
        /// The second material animation number is used.
        const SECOND_MATERIAL = 1 << 6;
        const _ = !0;
    }
}

/// The weapon table's record of one weapon.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct WeaponRecord {
    /// The shortest distance to a target the weapon fires at, in map points.
    pub shortest_range: Fixed,
    /// The longest distance to a target the weapon fires at, in map points.
    pub longest_range: Fixed,
    /// The weapon fires when the target is within this angle of its heading.
    pub aiming_arc: u16,
    /// The angle the weapon turns in one step.
    pub turning_rate: u16,
    /// The steepest climb to a target above the weapon that it fires at.
    pub steepest_climb: u16,
    /// Two model animation numbers: [`WeaponRecord::BURST`] starts when a burst starts, if
    /// [`WeaponFlags::FIRST_ANIMATION`] is set, and [`WeaponRecord::SHOT`] at every shot, if
    /// [`WeaponFlags::SECOND_ANIMATION`] is.
    pub animations: [u16; 2],
    /// Two material animation numbers, [`WeaponRecord::BURST`] started when a burst starts, if
    /// [`WeaponFlags::FIRST_MATERIAL`] is set, and [`WeaponRecord::SHOT`] at every shot, if
    /// [`WeaponFlags::SECOND_MATERIAL`] is.
    pub materials: [u8; 2],
    /// Added to the tank's weapon count when the weapon is fitted.
    pub load: u8,
    /// Flag bits.
    pub flags: WeaponFlags,
    /// The sample the weapon plays, or [`WeaponRecord::NO_SOUND`].
    pub sound_sample: u8,
    /// The number of the sound bank that sample is in.
    pub sound_bank: u8,
}

impl WeaponRecord {
    /// The sound sample number of a weapon with no sound.
    pub const NO_SOUND: u8 = 100;

    /// The index in [`WeaponRecord::animations`] and [`WeaponRecord::materials`] of the one
    /// started when a burst starts.
    pub const BURST: usize = 0;

    /// The index in [`WeaponRecord::animations`] and [`WeaponRecord::materials`] of the one
    /// started at every shot.
    pub const SHOT: usize = 1;

    const SHORTEST_RANGE_AT: usize = 0;
    const LONGEST_RANGE_AT: usize = 4;
    const AIMING_ARC_AT: usize = 8;
    const TURNING_RATE_AT: usize = 10;
    const STEEPEST_CLIMB_AT: usize = 12;
    const BURST_ANIMATION_AT: usize = 14;
    const SHOT_ANIMATION_AT: usize = 16;
    const BURST_MATERIAL_AT: usize = 18;
    const SHOT_MATERIAL_AT: usize = 19;
    const LOAD_AT: usize = 20;
    const FLAGS_AT: usize = 21;
    const SOUND_SAMPLE_AT: usize = 22;
    const SOUND_BANK_AT: usize = 23;

    /// The sound bank and the sample the weapon plays, or `None` when it has no sound.
    #[must_use]
    pub fn sound(&self) -> Option<(u8, u8)> {
        (self.sound_sample != Self::NO_SOUND).then_some((self.sound_bank, self.sound_sample))
    }
}

impl Record for WeaponRecord {
    const NAME: &'static str = "weapon table";
    type Bytes = [u8; 24];
    type Error = Infallible;

    fn read(bytes: &Self::Bytes) -> Result<Self, Infallible> {
        Ok(Self {
            shortest_range: bytes.fixed_at::<{ Self::SHORTEST_RANGE_AT }>(),
            longest_range: bytes.fixed_at::<{ Self::LONGEST_RANGE_AT }>(),
            aiming_arc: bytes.u16_at::<{ Self::AIMING_ARC_AT }>(),
            turning_rate: bytes.u16_at::<{ Self::TURNING_RATE_AT }>(),
            steepest_climb: bytes.u16_at::<{ Self::STEEPEST_CLIMB_AT }>(),
            animations: [
                bytes.u16_at::<{ Self::BURST_ANIMATION_AT }>(),
                bytes.u16_at::<{ Self::SHOT_ANIMATION_AT }>(),
            ],
            materials: [
                bytes.u8_at::<{ Self::BURST_MATERIAL_AT }>(),
                bytes.u8_at::<{ Self::SHOT_MATERIAL_AT }>(),
            ],
            load: bytes.u8_at::<{ Self::LOAD_AT }>(),
            flags: WeaponFlags::from_bits_retain(bytes.u8_at::<{ Self::FLAGS_AT }>()),
            sound_sample: bytes.u8_at::<{ Self::SOUND_SAMPLE_AT }>(),
            sound_bank: bytes.u8_at::<{ Self::SOUND_BANK_AT }>(),
        })
    }
}

/// One step of a fire envelope.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct FireStep {
    /// Whether the weapon fires during the step.
    pub firing: bool,
    /// How long the step lasts, in game steps.
    pub length: u8,
}

/// The rhythm a weapon fires in: a cycle of steps that the game plays through. The table has
/// one for each weapon, at the weapon's number.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct FireEnvelope {
    /// The steps in use. The record's count is cut to the 22 it has room for, since the records
    /// of weapons the game never creates hold meaningless counts.
    pub steps: Vec<FireStep>,
}

impl FireEnvelope {
    /// Steps a fire envelope has room for.
    pub const STEPS: usize = 22;

    const STEP_BYTES: usize = 2;
    const STEPS_AT: usize = 0;
    const STEP_COUNT_AT: usize = 44;
}

impl Record for FireEnvelope {
    const NAME: &'static str = "fire envelope table";
    type Bytes = [u8; 48];
    type Error = Infallible;

    fn read(bytes: &Self::Bytes) -> Result<Self, Infallible> {
        let count = usize::from(bytes.u8_at::<{ Self::STEP_COUNT_AT }>()).min(Self::STEPS);
        let steps: [u8; Self::STEP_BYTES * Self::STEPS] =
            bytes.bytes_at::<{ Self::STEPS_AT }, { Self::STEP_BYTES * Self::STEPS }>();
        let (steps, _) = steps.as_chunks::<{ Self::STEP_BYTES }>();
        Ok(Self {
            steps: steps
                .iter()
                .take(count)
                .map(|&[firing, length]| FireStep {
                    firing: firing != 0,
                    length,
                })
                .collect(),
        })
    }
}

/// The projectile table's record of one projectile.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ProjectileRecord {
    /// A distance the game caps a measured distance at. It reads as the
    /// furthest the projectile moves in one step.
    pub step_limit: Fixed,
    /// The blast radius; 0 for none.
    pub blast_radius: Fixed,
    /// Seven damage values, one for each slot of a hit and column of the armour table. The game
    /// scales them by the projectile's multiplier, and the target's armour class picks the row.
    pub damage: [i16; ProjectileRecord::DAMAGE_VALUES],
    /// The record's last two bytes, 0 in every record of the retail table.
    pub last: u16,
}

impl ProjectileRecord {
    /// Damage values in a projectile record.
    pub const DAMAGE_VALUES: usize = 7;

    const DAMAGE_VALUE_BYTES: usize = 2;
    const STEP_LIMIT_AT: usize = 0;
    const BLAST_RADIUS_AT: usize = 4;
    const DAMAGE_AT: usize = 8;
    const LAST_AT: usize = 22;
}

impl Record for ProjectileRecord {
    const NAME: &'static str = "projectile table";
    type Bytes = [u8; 24];
    type Error = Infallible;

    fn read(bytes: &Self::Bytes) -> Result<Self, Infallible> {
        let damage: [u8; Self::DAMAGE_VALUE_BYTES * Self::DAMAGE_VALUES] =
            bytes.bytes_at::<{ Self::DAMAGE_AT }, { Self::DAMAGE_VALUE_BYTES * Self::DAMAGE_VALUES }>();
        let (damage, _) = damage.as_chunks::<{ Self::DAMAGE_VALUE_BYTES }>();
        let mut damage = damage.iter().copied().map(i16::from_le_bytes);
        Ok(Self {
            step_limit: bytes.fixed_at::<{ Self::STEP_LIMIT_AT }>(),
            blast_radius: bytes.fixed_at::<{ Self::BLAST_RADIUS_AT }>(),
            damage: std::array::from_fn(|_| damage.next().unwrap_or(0)),
            last: bytes.u16_at::<{ Self::LAST_AT }>(),
        })
    }
}

/// One surface: two shares of a speed, each of 65,536. The surface number of a map position
/// comes from the ground under it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Surface(pub [Fixed; 2]);

impl Surface {
    const FIRST_AT: usize = 0;
    const SECOND_AT: usize = 4;

    /// The share of its velocity the surface takes from an object on it each step.
    #[must_use]
    pub fn drag(&self) -> Fixed {
        self.0[0]
    }

    /// The share of its speed into the ground an object that lands on the surface comes
    /// back out with.
    #[must_use]
    pub fn give_back(&self) -> Fixed {
        self.0[1]
    }
}

impl Record for Surface {
    const NAME: &'static str = "surface table";
    type Bytes = [u8; 8];
    type Error = Infallible;

    fn read(bytes: &Self::Bytes) -> Result<Self, Infallible> {
        Ok(Self([
            bytes.fixed_at::<{ Self::FIRST_AT }>(),
            bytes.fixed_at::<{ Self::SECOND_AT }>(),
        ]))
    }
}

/// What is wrong with a record of the era table.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum EraRecordError {
    /// The kind and number name no part.
    #[error(transparent)]
    Part(#[from] PartError),
    /// The era number names no set.
    #[error(transparent)]
    Era(Unknown),
    /// The record's last byte is not 0.
    #[error("the record's last byte is {0}; it should be 0")]
    LastByte(u8),
}

/// One record of the era table: a part and the set it belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct EraRecord {
    /// The part.
    pub part: Part,
    /// The part's era, or the shared set for a part every era has.
    pub set: EraSet,
}

impl Record for EraRecord {
    const NAME: &'static str = "era table";
    type Bytes = [u8; 4];
    type Error = EraRecordError;

    fn read(&[kind, number, era, last]: &[u8; 4]) -> Result<Self, EraRecordError> {
        if last != 0 {
            return Err(EraRecordError::LastByte(last));
        }
        Ok(Self {
            part: Part::new(kind, number)?,
            set: era.try_into().map_err(EraRecordError::Era)?,
        })
    }
}

/// Why the era table could not be read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum ErasError {
    /// The table is not 119 records of 4 bytes.
    #[error(transparent)]
    Size(#[from] WrongSize),
    /// A record holds a value outside its set.
    #[error("record {index} of the era table: {source}")]
    Record {
        /// The record's position in the table.
        index: usize,
        /// What is wrong with it.
        source: EraRecordError,
    },
}

/// The era of each wheel, engine and weapon, table 8 of the loader.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Eras {
    records: Vec<EraRecord>,
}

impl Eras {
    /// Records in the era table: one for each wheel, engine and weapon the game creates, and a
    /// last record of zeros.
    pub const RECORDS: usize = 119;

    /// Every record, in table order.
    #[must_use]
    pub fn records(&self) -> &[EraRecord] {
        &self.records
    }

    /// The set a part belongs to, as the game finds it: the first record with the part's kind
    /// and number, and the shared set when the table has none. A radar dish gives `None`, since
    /// its era is its owner's.
    #[must_use]
    pub fn set_of(&self, part: Part) -> Option<EraSet> {
        if part.kind() == PartKind::Radar {
            return None;
        }
        let listed = self.records.iter().find(|record| record.part == part);
        Some(listed.map_or(EraSet::Shared, |record| record.set))
    }
}

impl PackItem<'_> for Eras {
    const CHUNK: Chunk = Chunk::Eras;
}

impl Parse<'_> for Eras {
    type Error = ErasError;

    fn parse(bytes: &[u8]) -> Result<Self, ErasError> {
        let records = record::split::<EraRecord>(bytes, Self::RECORDS)?;
        let records =
            record::try_read_all(records).map_err(|(index, source)| ErasError::Record { index, source })?;
        Ok(Self { records })
    }
}

#[cfg(test)]
mod tests;
