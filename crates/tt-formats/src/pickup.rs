//! The twelve types of pickup, as a level's pickups array and a part-o-matic's list give them.

use std::cmp::Ordering;
use std::hash::{Hash, Hasher};

/// A pickup's type, the byte that picks what the pickup does, which picture it turns in and
/// which type of class 20 it takes. The names are the game's own: its data names the twelve
/// pictures in type order.
///
/// A type past 11 has no name, no picture and no effect, but level data can still give one, so
/// [`PickupType::Other`] keeps it. The type compares, hashes and serialises as its byte.
#[derive(Debug, Clone, Copy)]
pub enum PickupType {
    /// Type 0: slows the tank that uses it.
    SlowDown,
    /// Type 1: repairs the tank, giving every part its full strength back.
    IncreaseTankHealth,
    /// Type 2: promotes the tank.
    GainExperience,
    /// Type 3: starts the frenzy of a part-o-matic, and does nothing to a tank.
    PartoFrenzy,
    /// Type 4: the power-up, which triples the tank's shots.
    TripleDamage,
    /// Type 5: in a part-o-matic, makes every enemy tank wait and flash. It does nothing to a
    /// tank.
    Freeze,
    /// Type 6: does nothing in the retail game. A part-o-matic uses it up with no effect, it
    /// does nothing to a tank, and no level places one. By its name it was to shield the
    /// part-o-matic.
    PartoShield,
    /// Type 7: shields every part of the tank.
    TankShield,
    /// Type 8: the tank gives up its attacks.
    Pacify,
    /// Type 9: in a part-o-matic, gives its pieces their strength back. It does nothing to a
    /// tank.
    PartoHealth,
    /// Type 10: demotes the tank.
    LoseExperience,
    /// Type 11: repairs as type 1 does, and ends slowing, the ceasefire and mud.
    RepairAll,
    /// A type past 11. [`From<u8>`] never puts a named type here.
    Other(u8),
}

impl PickupType {
    /// Every named type, in type order.
    pub const NAMED: [Self; 12] = [
        Self::SlowDown,
        Self::IncreaseTankHealth,
        Self::GainExperience,
        Self::PartoFrenzy,
        Self::TripleDamage,
        Self::Freeze,
        Self::PartoShield,
        Self::TankShield,
        Self::Pacify,
        Self::PartoHealth,
        Self::LoseExperience,
        Self::RepairAll,
    ];

    /// The type as the data gives it.
    #[must_use]
    pub const fn raw(self) -> u8 {
        match self {
            Self::SlowDown => 0,
            Self::IncreaseTankHealth => 1,
            Self::GainExperience => 2,
            Self::PartoFrenzy => 3,
            Self::TripleDamage => 4,
            Self::Freeze => 5,
            Self::PartoShield => 6,
            Self::TankShield => 7,
            Self::Pacify => 8,
            Self::PartoHealth => 9,
            Self::LoseExperience => 10,
            Self::RepairAll => 11,
            Self::Other(value) => value,
        }
    }

    /// The type as an index into a table of the named types, `None` past 11.
    #[must_use]
    pub fn index(self) -> Option<usize> {
        let index = usize::from(self.raw());
        (index < Self::NAMED.len()).then_some(index)
    }
}

impl From<u8> for PickupType {
    fn from(value: u8) -> Self {
        Self::NAMED
            .get(usize::from(value))
            .copied()
            .unwrap_or(Self::Other(value))
    }
}

impl From<PickupType> for u8 {
    fn from(kind: PickupType) -> Self {
        kind.raw()
    }
}

impl PartialEq for PickupType {
    fn eq(&self, other: &Self) -> bool {
        self.raw() == other.raw()
    }
}

impl Eq for PickupType {}

impl PartialOrd for PickupType {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for PickupType {
    fn cmp(&self, other: &Self) -> Ordering {
        self.raw().cmp(&other.raw())
    }
}

impl Hash for PickupType {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.raw().hash(state);
    }
}

impl serde::Serialize for PickupType {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_u8(self.raw())
    }
}

impl<'de> serde::Deserialize<'de> for PickupType {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        u8::deserialize(deserializer).map(Self::from)
    }
}

#[cfg(test)]
mod tests {
    use std::hash::BuildHasher;

    use super::PickupType;

    #[test]
    fn every_byte_is_kept_and_only_types_past_11_are_other() {
        for value in 0..=u8::MAX {
            let kind = PickupType::from(value);
            assert_eq!(kind.raw(), value);
            assert_eq!(matches!(kind, PickupType::Other(_)), value > 11, "type {value}");
            assert_eq!(kind.index(), (value <= 11).then_some(usize::from(value)));
        }
        let named: Vec<u8> = PickupType::NAMED.into_iter().map(PickupType::raw).collect();
        assert_eq!(named, (0..=11).collect::<Vec<u8>>());
        assert_eq!(PickupType::Other(9), PickupType::PartoHealth);
    }

    #[test]
    fn a_type_saves_and_hashes_as_its_byte() {
        let hasher = std::hash::BuildHasherDefault::<std::hash::DefaultHasher>::default();
        for value in [0, 6, 11, 12, 255] {
            let kind = PickupType::from(value);
            assert_eq!(
                postcard::to_stdvec(&kind).unwrap(),
                postcard::to_stdvec(&value).unwrap()
            );
            assert_eq!(postcard::from_bytes::<PickupType>(&[value]), Ok(kind));
            assert_eq!(hasher.hash_one(kind), hasher.hash_one(value));
        }
    }
}
