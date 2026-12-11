//! The seven liquids a pool can hold.

use crate::raw::raw_enum;

raw_enum! {
    /// What a pool is filled with. The type byte of a pool picks one of seven liquids, each with
    /// a texture for every era.
    ///
    /// The names are inferred: the game's splash animations are listed in this order, and the
    /// colours of five of the seven textures agree with it.
    #[derive(serde::Serialize, serde::Deserialize)]
    pub enum Liquid(u8) as "liquid" {
        /// Lava.
        Lava = 0,
        /// Water.
        Water = 1,
        /// Mud.
        Mud = 2,
        /// Acid.
        Acid = 3,
        /// Slime.
        Slime = 4,
        /// Oil.
        Oil = 5,
        /// Quicksand.
        Quicksand = 6,
    }
}

impl Liquid {
    /// How many liquids there are.
    pub const COUNT: usize = Self::ALL.len();

    /// The liquid's number as an index.
    #[must_use]
    pub fn index(self) -> usize {
        usize::from(self.raw())
    }
}
