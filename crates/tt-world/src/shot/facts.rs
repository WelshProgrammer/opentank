//! What a projectile's number fixes before anything happens to it: how its maker builds it,
//! what the set-up table sets on it and what the ground does to it.

use tt_formats::objects::Projectile;
use tt_formats::player::Player;
use tt_maths::TurnOrder;

use crate::animation::{AnimationNumber, modern, shared};
use crate::effect::picture;
use crate::object::{Flags, Side};

/// How a projectile is made. Each number has a maker of its own that calls one of these.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Make {
    /// With the model of its type.
    Model,
    /// With no model and a cube for a box.
    Cube,
    /// With no model and a slab for a box.
    Slab,
}

/// The scorch mark a projectile leaves where it comes down: its life is a random number
/// below `spread` plus `least`, and `size` is its size.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Scorch {
    /// One more than the most the random number adds to the life.
    pub spread: u16,
    /// The shortest life, in steps.
    pub least: u16,
    /// The mark's size.
    pub size: i32,
}

impl Scorch {
    /// A mark of 15 to 44 steps.
    pub const SMALL: Self = Self {
        spread: 30,
        least: 15,
        size: 39_321,
    };
    /// A mark of 30 to 89 steps.
    pub const MIDDLING: Self = Self {
        spread: 60,
        least: 30,
        size: 58_982,
    };
    /// A mark of 45 to 134 steps.
    pub const LARGE: Self = Self {
        spread: 90,
        least: 45,
        size: 78_643,
    };
}

/// What a projectile does when the ground test finds it below the ground.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Landing {
    /// It leaves a scorch mark.
    pub scorch: Option<Scorch>,
    /// It is landed.
    pub lands: bool,
    /// It is landed with a sound.
    pub sounds: bool,
    /// It is destroyed.
    pub ends: bool,
}

impl Landing {
    /// Destroyed where it is, which is what the ground does to a projectile with no landing
    /// of its own.
    const ENDS: Self = Self {
        scorch: None,
        lands: false,
        sounds: false,
        ends: true,
    };

    /// Landed and left to lie.
    const LANDS: Self = Self {
        scorch: None,
        lands: true,
        sounds: false,
        ends: false,
    };

    /// Landed with a sound and left to lie.
    const LANDS_WITH_A_SOUND: Self = Self {
        sounds: true,
        ..Self::LANDS
    };

    /// Destroyed where it is, leaving `scorch`.
    const fn scorches(scorch: Scorch) -> Self {
        Self {
            scorch: Some(scorch),
            ..Self::ENDS
        }
    }

    /// Landed and destroyed, leaving `scorch` when there is one.
    const fn lands_and_ends(scorch: Option<Scorch>) -> Self {
        Self {
            scorch,
            lands: true,
            sounds: false,
            ends: true,
        }
    }
}

/// What a projectile's number sets on a new shot, from a table in the executable.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Setup {
    /// The flags to set, which are set before the others are cleared.
    pub set: Flags,
    /// The flags to clear.
    pub clear: Flags,
    /// Whether the shot starts in the air.
    pub aloft: bool,
    /// The side.
    pub side: Side,
}

/// What a projectile's number fixes: one row for each of the 61.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Facts {
    /// How its maker builds it.
    pub make: Make,
    /// The picture animation its maker starts on it, which also shows the frames. The maker
    /// of the Incendiary Cannon's shot takes one of two, and its one caller picks 19.
    pub picture: Option<u8>,
    /// The animation its maker starts on it. The maker of the
    /// [`Projectile::IncendiaryFragment`] also gives it the added flags 24,584.
    pub animation: Option<AnimationNumber>,
    /// The turn order its maker gives it, where it gives one.
    pub turn_order: Option<TurnOrder>,
    /// What the ground does to it.
    pub landing: Landing,
    /// Its record of the set-up table.
    pub setup: Setup,
}

const F6: Flags = Flags::LIMITED;
const F7: Flags = Flags::TUMBLES;
const F8: Flags = Flags::NO_SLOPE_PUSH;
const F11: Flags = Flags::TILTS;
const F13: Flags = Flags::MOVED_ON_CHANGE;
const F15: Flags = Flags::DRAGGED;
const F18: Flags = Flags::INVULNERABLE;
const F19: Flags = Flags::STAYS_ALOFT;
const F21: Flags = Flags::NO_GRAVITY;
const F30: Flags = Flags::STOPS_WHEN_SLOW;
const NONE: Flags = Flags::empty();

impl Facts {
    /// The row of a projectile whose set-up record sets `set` and clears `clear`, with what
    /// most rows share: made with its model, no animation and no turn order of its maker's,
    /// in the air, on nobody's side and destroyed by the ground.
    const fn new(set: Flags, clear: Flags) -> Self {
        Self {
            make: Make::Model,
            picture: None,
            animation: None,
            turn_order: None,
            landing: Landing::ENDS,
            setup: Setup {
                set,
                clear,
                aloft: true,
                side: Side::Nobody,
            },
        }
    }

    /// The row of a projectile whose set-up record is zeros: no flags, on the ground and on
    /// the side of player 0.
    const UNSET: Self = Self {
        setup: Setup {
            set: NONE,
            clear: NONE,
            aloft: false,
            side: Side::Player(Player::new(0)),
        },
        ..Self::new(NONE, NONE)
    };

    /// On anyone's side.
    const fn anyones(self) -> Self {
        Self {
            setup: Setup {
                side: Side::Anyone,
                ..self.setup
            },
            ..self
        }
    }

    const fn made(self, make: Make) -> Self {
        Self { make, ..self }
    }

    const fn picture(self, picture: u8) -> Self {
        Self {
            picture: Some(picture),
            ..self
        }
    }

    const fn animation(self, animation: AnimationNumber) -> Self {
        Self {
            animation: Some(animation),
            ..self
        }
    }

    const fn turned(self, order: TurnOrder) -> Self {
        Self {
            turn_order: Some(order),
            ..self
        }
    }

    const fn landing(self, landing: Landing) -> Self {
        Self { landing, ..self }
    }

    /// The row of `projectile`.
    #[must_use]
    #[expect(
        clippy::match_same_arms,
        clippy::too_many_lines,
        reason = "one row for each projectile, in the order of their numbers"
    )]
    pub const fn of(projectile: Projectile) -> Self {
        use Landing as L;
        use Projectile as P;
        use TurnOrder::{Yxz, Zxy, Zyx};
        match projectile {
            P::Projectile0 => Self::new(F21, F6),
            P::StalagBlaster => Self::new(NONE, F6.union(F15))
                .turned(Zyx)
                .landing(L::lands_and_ends(Some(Scorch::SMALL))),
            P::StoneAgeCatapult => Self::new(F7, F6.union(F15)).landing(L::lands_and_ends(None)),
            P::LavaThrower => Self::new(NONE, F6)
                .picture(picture::LAVA_SHOT)
                .landing(L::lands_and_ends(Some(Scorch::MIDDLING))),
            P::StoneAgeFlamethrower => Self::new(F21, F6)
                .made(Make::Cube)
                .landing(L::lands_and_ends(None)),
            P::Projectile5 => Self::new(F6, F19.union(F21)),
            P::Projectile6 => Self::new(F21, F6),
            P::HomingRocks => Self::new(F6.union(F7), F11.union(F19)).landing(L::LANDS),
            P::RockCannon => Self::new(F7.union(F21), F6),
            P::IceBlaster => Self::new(NONE, F6.union(F15)).turned(Zyx),
            P::Projectile10 => Self::new(F6.union(F21), F15),
            P::SmallCannon => Self::new(NONE, F6).landing(L::lands_and_ends(Some(Scorch::SMALL))),
            P::Projectile12 => Self::new(NONE, F6),
            P::LargeCannon => Self::new(NONE, F6).landing(L::lands_and_ends(Some(Scorch::LARGE))),
            P::MedievalFlamethrower => Self::new(F21, F6.union(F15))
                .made(Make::Slab)
                .landing(L::lands_and_ends(None)),
            P::FlechetteGun => Self::new(F21, F6.union(F15)).turned(Yxz),
            P::Ballista => Self::new(NONE, F6.union(F15))
                .turned(Zyx)
                .landing(L::lands_and_ends(Some(Scorch::MIDDLING))),
            P::MedievalCatapult => {
                Self::new(F7, F6.union(F15)).landing(L::lands_and_ends(Some(Scorch::MIDDLING)))
            }
            P::Projectile18 => Self::new(NONE, F6),
            P::Projectile19 => Self::new(F21, F6),
            P::Projectile20 => Self::new(F21, F6),
            P::Projectile21 => Self::new(F21, F6.union(F15)),
            P::LightningRod => Self::new(F21, F6.union(F15))
                .made(Make::Cube)
                .landing(L::lands_and_ends(Some(Scorch::SMALL))),
            P::ModernFlamethrower => Self::new(F21, F6.union(F15))
                .made(Make::Slab)
                .landing(L::lands_and_ends(None)),
            P::Projectile24 => Self::UNSET,
            P::MachineGun => Self::new(F21, F6.union(F15)).turned(Zyx),
            P::Projectile26 => Self::new(NONE, F6),
            P::GrenadeLauncher => Self::new(F13.union(F30), F6.union(F15).union(F19))
                .anyones()
                .picture(picture::GRENADE)
                .landing(L::LANDS_WITH_A_SOUND),
            P::Cannon => Self::new(NONE, F6)
                .turned(Zyx)
                .landing(L::lands_and_ends(Some(Scorch::MIDDLING))),
            P::IncendiaryCannon => Self::new(F13.union(F15), F6.union(F19))
                .anyones()
                .picture(picture::INCENDIARY_SHELL)
                .landing(L::lands_and_ends(Some(Scorch::LARGE))),
            P::IncendiaryFragment => Self::new(F13.union(F15), F6.union(F19))
                .animation(modern::INCENDIARY_PIECE)
                .landing(L::scorches(Scorch::MIDDLING)),
            P::HeapLauncher => Self::new(NONE, F6)
                .turned(Zyx)
                .landing(L::lands_and_ends(Some(Scorch::MIDDLING))),
            P::Projectile32 => Self::UNSET,
            P::HeavyMachineGun => Self::new(F21, F6.union(F15)).turned(Zyx),
            P::FutureFlamethrower => Self::new(F21, F6.union(F15))
                .made(Make::Slab)
                .landing(L::lands_and_ends(None)),
            P::Projectile35 => Self::new(F21, F6),
            P::Ripper => Self::new(F21, F6.union(F18))
                .turned(Yxz)
                .landing(L::scorches(Scorch::MIDDLING)),
            P::BlastCannon => Self::new(F21, F6)
                .picture(picture::BLAST_SHOT)
                .landing(L::scorches(Scorch::MIDDLING)),
            P::TwinAutocannon => Self::new(F21, F6.union(F15)).turned(Yxz),
            P::Projectile39 => Self::new(F21, F6.union(F15)).anyones(),
            P::PlasmaCannon => Self::new(F21, F6)
                .turned(Zyx)
                .landing(L::lands_and_ends(Some(Scorch::MIDDLING))),
            P::RippleRocket => Self::new(F21, NONE)
                .turned(Zyx)
                .landing(L::scorches(Scorch::SMALL)),
            P::Projectile42 => Self::UNSET,
            P::Projectile43 => Self::UNSET,
            P::Projectile44 => Self::UNSET,
            P::ElectroBeam => Self::new(F21, NONE)
                .made(Make::Cube)
                .turned(Zyx)
                .landing(L::scorches(Scorch::MIDDLING)),
            P::RubberDartGun => Self::new(F13.union(F15), F6.union(F7).union(F11).union(F19)).turned(Zyx),
            P::AbcCannon => Self::new(F7.union(F13).union(F15), F6.union(F7).union(F11).union(F19))
                .picture(picture::ABC_SHOT)
                .landing(L::scorches(Scorch::SMALL)),
            P::Projectile48 => Self::UNSET,
            P::Mine => Self::new(F15.union(F21), F6.union(F19))
                .anyones()
                .picture(picture::MINE)
                .landing(L::LANDS),
            P::HiddenMine => Self::new(F8.union(F15), F6.union(F18).union(F19).union(F21))
                .picture(picture::LAID_SHOT)
                .landing(L::LANDS),
            P::Bomb => Self::new(F7.union(F15), F6.union(F11).union(F18).union(F19).union(F21))
                .anyones()
                .landing(L::LANDS),
            P::PinballGun => Self::new(F19, F6.union(F7).union(F11).union(F13).union(F21))
                .anyones()
                .landing(L::LANDS),
            P::PersuaderBeam => Self::new(F21, F6).made(Make::Cube),
            P::Projectile54 => Self::new(F21, F6),
            P::HunterKiller => Self::new(F21, F15.union(F30))
                .anyones()
                .turned(Yxz)
                .landing(L::LANDS_WITH_A_SOUND),
            P::HunterKillerShot => Self::new(F21, F6)
                .picture(picture::SPARK)
                .landing(L::scorches(Scorch::SMALL)),
            P::Roton => Self::new(F6.union(F19).union(F21), F7.union(F11)).turned(Zxy),
            P::VortexCannon => Self::new(F21, F6).picture(picture::VORTEX_SHOT),
            P::TurretMainShot => Self::new(F21, F6.union(F15)).turned(Zyx),
            P::TurretSideShot => Self::new(NONE, F6.union(F15).union(F19))
                .animation(shared::SHEEP_RUNS)
                .turned(Zyx)
                .landing(L::LANDS),
        }
    }
}
