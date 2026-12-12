//! A name the player types, as a save keeps it.

use serde::{Deserialize, Serialize};

use crate::typing::visible;

/// A name of up to `MOST` characters of 16 bits, none of them 0.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(try_from = "Vec<u16>", into = "Vec<u16>")]
pub(crate) struct Name<const MOST: usize>(Vec<u16>);

impl<const MOST: usize> Name<MOST> {
    /// The name of the characters of `text` up to its first 0, cut at `MOST`.
    pub(crate) fn of(text: &[u16]) -> Self {
        let characters = visible(text);
        Self(characters[..characters.len().min(MOST)].to_vec())
    }

    /// The characters.
    pub(crate) fn characters(&self) -> &[u16] {
        &self.0
    }
}

impl<const MOST: usize> TryFrom<Vec<u16>> for Name<MOST> {
    type Error = String;

    fn try_from(characters: Vec<u16>) -> Result<Self, String> {
        if characters.len() > MOST {
            Err(format!("a name of {} characters is too long", characters.len()))
        } else if characters.contains(&0) {
            Err("a name holds a character 0".to_owned())
        } else {
            Ok(Self(characters))
        }
    }
}

impl<const MOST: usize> From<Name<MOST>> for Vec<u16> {
    fn from(name: Name<MOST>) -> Self {
        name.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_holds_at_most_its_limit_and_no_0() {
        assert!(Name::<20>::try_from(vec![65; 20]).is_ok());
        assert!(Name::<20>::try_from(vec![65; 21]).is_err());
        assert!(Name::<21>::try_from(vec![65; 21]).is_ok());
        assert!(Name::<20>::try_from(vec![65, 0, 65]).is_err());
        assert_eq!(Name::<20>::of(&[66, 67, 0, 68]).characters(), [66, 67]);
        assert_eq!(Name::<2>::of(&[66, 67, 68]).characters(), [66, 67]);
        assert_eq!(Name::<20>::default().characters(), []);
    }
}
