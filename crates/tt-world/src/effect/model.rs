//! The models the world's effects are made of, outside the ones each sort of effect takes
//! for itself.

use tt_formats::pickup::PickupType;

/// The type of the Stalag Blaster's shot, thrown as three pieces at its end (54).
pub const STALAG_PIECE: u16 = 54;
/// The type of the stone age Catapult's shot, thrown as pieces at its end (55).
pub const CATAPULT_PIECE: u16 = 55;
/// The puff of engines 0 to 2, also the type of the Rock Cannon's shot (59).
pub const ENGINE_PUFF: u16 = 59;
/// The seven pieces the medieval Catapult's shot ends in (196).
pub const CATAPULT_PIECES: u16 = 196;
/// The five pieces the Grenade Launcher's shot ends in (328).
pub const GRENADE_PIECE: u16 = 328;
/// The eight pieces the Persuader Beam's shot ends in (574).
pub const SPRAY_PIECE: u16 = 574;
/// Over the machine, a [`Freeze`](tt_formats::pickup::PickupType::Freeze) pickup in the
/// part-o-matic (677).
pub const FREEZE: u16 = 677;
/// The two effects that follow a bomb (685 and 891).
pub const BOMB_FOLLOWERS: [u16; 2] = [685, 891];
/// The first frame of the flamethrowers' flame, shared model animation 13 (822).
pub const FLAME: u16 = 822;
/// Over a waiting tank's radar dish (892).
pub const WAITING: u16 = 892;
/// The dust a turning tank on wheels of class 1 to 4 throws up (893).
pub const DUST: u16 = 893;
/// The dust a turning tank on wheels of class 0 throws up (894).
pub const DUST_CLASS_0: u16 = 894;
/// A scorch mark: 896, or 897 by a random number (896 and 897).
pub const SCORCH: u16 = 896;
/// What a destroyed sheep leaves (975).
pub const DEAD_SHEEP: u16 = 975;
/// The trail of the Ripple Rocket's shot for one step, and the pieces of the Blast Cannon's shot
/// and the Electro Beam's shot ending; also the type of the shot of the turret's main gun (978).
/// That it shows a flame is inferred.
pub const TRAIL_FLAME: u16 = 978;
/// Each effect of the pointer's range ring (979).
pub const RING: u16 = 979;

/// A pickup of type `kind`'s own model: 880 to 885 for types 0 to 5, 886 for types 6 and 7
/// and 887 to 890 for types 8 to 11. A type above 11 has none.
#[must_use]
pub fn pickup(kind: PickupType) -> Option<u16> {
    let kind = u16::from(kind.raw());
    match kind {
        0..=5 => Some(880 + kind),
        6 | 7 => Some(886),
        8..=11 => Some(879 + kind),
        _ => None,
    }
}
