//! The explosions and the two smokes an effect can be.

use super::picture;

/// Explosion `n`, 0 to 10: sort 3, model 623 + `n` and picture animation 3 + `n`, 8 frames from
/// frame 142 + 8 × `n` (3 frames for 3, which shifts the frames after it). What each looks like is
/// not known. The ones most used: 7 at projectile ends, 0 when a part is destroyed, 1 with the
/// explosion sound, 2 the puffs behind flying pieces, 6 over a receiver's wreck, and 10 from a hit
/// of the Lightning Rod's shot and the Electro Beam's shot.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Explosion(pub u8);

impl Explosion {
    /// How many explosions there are.
    pub const COUNT: u8 = 11;
}

/// One of the two smokes, sort 4.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Smoke {
    /// Smoke 0: model 634 and picture animation 37, 8 frames of 1 step. It comes from
    /// engines 3 to 5, the turret's top and a few shots.
    Quick,
    /// Smoke 1: model 635 and picture animation 38, 8 frames of 2 steps. The common one,
    /// from muzzles, burning and impacts.
    Slow,
}

impl Smoke {
    /// The smoke's number, which picks its model.
    #[must_use]
    pub const fn number(self) -> u8 {
        match self {
            Self::Quick => 0,
            Self::Slow => 1,
        }
    }

    /// The smoke's picture animation.
    #[must_use]
    pub const fn picture(self) -> u8 {
        match self {
            Self::Quick => picture::QUICK_SMOKE,
            Self::Slow => picture::SLOW_SMOKE,
        }
    }
}
