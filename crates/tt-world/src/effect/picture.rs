//! The numbers of the 95 picture animations. Every number some maker starts has a name;
//! the ones no maker starts keep a number-based name.

use tt_formats::pickup::PickupType;

/// The heat haze over a fire (0).
pub const HEAT_HAZE: u8 = 0;
/// A fire, repeating (1).
pub const FIRE: u8 = 1;
/// 8 frames after the fire's, repeating (2). Nothing starts it.
pub const PICTURE_2: u8 = 2;

/// Explosion `n`, 0 to 10, is 3 + `n` (3 to 13); none past 255.
#[must_use]
pub const fn explosion(n: u8) -> Option<u8> {
    n.checked_add(3)
}

/// Nothing starts it (14).
pub const PICTURE_14: u8 = 14;
/// Nothing starts it (15).
pub const PICTURE_15: u8 = 15;
/// Nothing starts it (16).
pub const PICTURE_16: u8 = 16;
/// The shot of the Blast Cannon (17).
pub const BLAST_SHOT: u8 = 17;
/// The shot of the Lava Thrower (18).
pub const LAVA_SHOT: u8 = 18;
/// The shot of the Incendiary Cannon (19).
pub const INCENDIARY_SHELL: u8 = 19;
/// The one the maker of the Incendiary Cannon's shot picks for an argument other than 8; its one
/// caller passes 8, so it never shows (20).
pub const PICTURE_20: u8 = 20;
/// The shot of the Grenade Launcher (21).
pub const GRENADE: u8 = 21;
/// Nothing starts it (22).
pub const PICTURE_22: u8 = 22;

/// A drop of liquid `liquid`, 0 to 6, is 23 + `liquid` (23 to 29); none past 255.
#[must_use]
pub const fn drop(liquid: u8) -> Option<u8> {
    liquid.checked_add(23)
}

/// A splash of liquid `liquid`, 0 to 6, is 30 + `liquid` (30 to 36); none past 255.
#[must_use]
pub const fn splash(liquid: u8) -> Option<u8> {
    liquid.checked_add(30)
}

/// Smoke 0: 8 frames of 1 step (37).
pub const QUICK_SMOKE: u8 = 37;
/// Smoke 1: 8 frames of 2 steps (38).
pub const SLOW_SMOKE: u8 = 38;
/// Nothing starts it (39).
pub const PICTURE_39: u8 = 39;

/// One frame of sort 12, model 679, for `n` 0 to 7, a random number from a weapon's launcher:
/// 40 + `n` (40 to 47). What it shows is not known.
#[must_use]
pub const fn sort_12(n: u8) -> Option<u8> {
    if n < 8 { Some(40 + n) } else { None }
}

/// The frames of 40 to 47 as one run (48). Nothing starts it.
pub const PICTURE_48: u8 = 48;
/// The mine a level lays (49).
pub const MINE: u8 = 49;
/// The mine a level lays for one player, seen only by its owner (50).
pub const LAID_SHOT: u8 = 50;
/// What terrain sprite type 78 plays now and then (51).
pub const BURST: u8 = 51;
/// What terrain sprite type 88 plays while a crane's flyer is over it (52).
pub const STIR: u8 = 52;
/// What terrain sprite type 112 plays for good (53).
pub const TURN: u8 = 53;
/// Every spark, and what the Hunter Killer fires at its target (54).
pub const SPARK: u8 = 54;
/// The spent cases of the Heavy Machine Gun: 56 eight times in ten (a draw modulo 10 of 7 or less),
/// 55 otherwise.
pub const CASES: [u8; 2] = [55, 56];
/// A single frame; nothing starts it (57).
pub const PICTURE_57: u8 = 57;
/// A single frame; nothing starts it (58).
pub const PICTURE_58: u8 = 58;
/// A single frame; nothing starts it (59).
pub const PICTURE_59: u8 = 59;
/// A single frame; nothing starts it (60).
pub const PICTURE_60: u8 = 60;
/// A single frame; nothing starts it (61).
pub const PICTURE_61: u8 = 61;
/// A single frame; nothing starts it (62).
pub const PICTURE_62: u8 = 62;
/// The first of the four, 63 to 66, one of which each of the five pieces the Grenade
/// Launcher's shot ends in takes at random.
pub const GRENADE_PIECES: u8 = 63;
/// The second effect that follows a bomb, model 891 (67).
pub const FOLLOWER: u8 = 67;
/// The effect at the muzzle of the Blast Cannon, model 470 (68).
pub const FLASH: u8 = 68;
/// The eight pieces the Persuader Beam's shot ends in, model 574 (69).
pub const SPRAY_PIECES: u8 = 69;
/// The shot of the ABC Cannon (70).
pub const ABC_SHOT: u8 = 70;
/// The shot of the Vortex Cannon (71).
pub const VORTEX_SHOT: u8 = 71;

/// A pickup of type `kind` turning: 72 to 77 for types 0 to 5, 94 for type 6 and 78 to 82
/// for types 7 to 11. A type above 11 has none.
#[must_use]
pub const fn pickup(kind: PickupType) -> Option<u8> {
    let kind = kind.raw();
    match kind {
        0..=5 => Some(72 + kind),
        6 => Some(94),
        7..=11 => Some(71 + kind),
        _ => None,
    }
}

/// A switch of `kind`, 0 to 4, off or `on`: 83 + 2 × `kind` + `on` (83 to 92). Off blinks
/// over 2 frames and on is 1 frame. A kind above 4 has none.
#[must_use]
pub fn switch(kind: u8, on: bool) -> Option<u8> {
    if kind < 5 {
        Some(83 + 2 * kind + u8::from(on))
    } else {
        None
    }
}

/// What a destroyed sheep leaves (93).
pub const DEAD_SHEEP: u8 = 93;
