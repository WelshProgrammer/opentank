//! Which release of the game a set of unpacked files is.

use tt_formats::hash::{Digest, hex};

/// A release of the game the engine supports.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Release {
    /// The retail CD-ROM, installer version 1.00.000.
    Retail,
}

/// The SHA-256 of the retail release's `tankdata.bin`.
const RETAIL_TANKDATA: &str = "65e90b5f90706821a297b86010d70d7eabf01b66109f24f3026b83b275ca9f6f";

impl Release {
    /// The release whose `tankdata.bin` has the SHA-256 `tankdata`, if it is a supported one.
    /// That file holds every graphic, table and level, so it decides what the engine plays.
    #[must_use]
    pub fn identify(tankdata: &Digest) -> Option<Self> {
        (hex(tankdata) == RETAIL_TANKDATA).then_some(Self::Retail)
    }

    /// The release's name, for messages.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Retail => "the retail CD-ROM",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_known_hash_is_a_release() {
        let retail: Vec<u8> = (0..32)
            .map(|byte| u8::from_str_radix(&RETAIL_TANKDATA[byte * 2..byte * 2 + 2], 16).unwrap())
            .collect();
        assert_eq!(
            Release::identify(&retail.try_into().unwrap()),
            Some(Release::Retail)
        );
        assert_eq!(Release::identify(&[0; 32]), None);
        assert_eq!(Release::Retail.name(), "the retail CD-ROM");
    }
}
