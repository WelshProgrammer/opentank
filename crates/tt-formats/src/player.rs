//! A player's number, as level data, orders and the objects of a level in play hold it.

use std::fmt;

/// A player's number. A level has up to four players, 0 to 3.
///
/// The byte that holds a player in level data and in play can hold any value, and two others
/// have meanings of their own: 4 is nobody's side, and 255 the owner of a tank no player owns.
/// So the type carries every byte, and compares, hashes, serialises and prints as the byte.
#[derive(
    Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, serde::Serialize, serde::Deserialize,
)]
#[serde(transparent)]
pub struct Player(u8);

impl Player {
    /// How many players a level can have.
    pub const COUNT: u8 = 4;

    /// The player with number `number`, which may be any byte.
    #[must_use]
    pub const fn new(number: u8) -> Self {
        Self(number)
    }

    /// The player's number.
    #[must_use]
    pub const fn raw(self) -> u8 {
        self.0
    }

    /// The player's number as an index.
    #[must_use]
    pub fn index(self) -> usize {
        usize::from(self.0)
    }

    /// Whether the number is one of the four players, 0 to 3.
    #[must_use]
    pub const fn is_player(self) -> bool {
        self.0 < Self::COUNT
    }
}

impl From<u8> for Player {
    fn from(number: u8) -> Self {
        Self(number)
    }
}

impl From<Player> for u8 {
    fn from(player: Player) -> Self {
        player.0
    }
}

impl fmt::Debug for Player {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(&self.0, formatter)
    }
}

impl fmt::Display for Player {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.0, formatter)
    }
}

#[cfg(test)]
mod tests {
    use std::hash::{DefaultHasher, Hash, Hasher};

    use super::*;
    use crate::StableHash;

    #[test]
    fn a_player_is_its_byte() {
        for number in [0, 3, 4, 255] {
            let player = Player::from(number);
            assert_eq!(player.raw(), number);
            assert_eq!(u8::from(player), number);
            assert_eq!(player.index(), usize::from(number));
            assert_eq!(player.is_player(), number < 4);
            assert_eq!(player.to_string(), number.to_string());
            assert_eq!(format!("{player:?}"), format!("{number:?}"));
            assert_eq!(player.stable_hash(), number.stable_hash());
            assert_eq!(Some(player).stable_hash(), Some(number).stable_hash());
            assert_eq!(
                vec![player, player].stable_hash(),
                vec![number, number].stable_hash()
            );
            let hash = |value: &dyn Fn(&mut DefaultHasher)| {
                let mut hasher = DefaultHasher::new();
                value(&mut hasher);
                hasher.finish()
            };
            assert_eq!(
                hash(&|hasher| player.hash(hasher)),
                hash(&|hasher| number.hash(hasher))
            );
        }
    }

    #[test]
    fn a_player_serialises_as_its_byte() {
        for number in [0, 2, 4, 255] {
            let bytes = postcard::to_stdvec(&Player::new(number)).expect("a player serialises");
            assert_eq!(bytes, postcard::to_stdvec(&number).expect("a byte serialises"));
            assert_eq!(postcard::from_bytes::<Player>(&bytes), Ok(Player::new(number)));
        }
    }
}
