//! The object bits of the square table, which the route search brings up to date before
//! it looks at a record.

use tt_formats::Fixed;
use tt_formats::player::Player;

use super::{HUMAN_PLAYER, World};
use crate::drive::{SIDE, Standing};
use crate::object::{Flags, Kind, Object};

/// What the two tests of the square table read of `object`: its kind, whether it is
/// [`Flags::LOADED_BY_TANKS`], and a value of its own: a projectile's number and owner,
/// the trigger mark of a boulder or a sheep, or the state of a gate. Any other kind gives
/// zeros.
pub(super) fn standing(object: &Object) -> Standing {
    let (record_value, shot_owner) = match object.kind {
        Kind::Shot(shot) => (u32::from(shot.number.get()), shot.owner()),
        Kind::Boulder(boulder) => (u32::from(boulder.byte_0), Player::new(0)),
        Kind::Sheep(sheep) => (u32::from(sheep.byte_0), Player::new(0)),
        Kind::GateHolder(gate) => (u32::from(gate.bits.bits()), Player::new(0)),
        _ => (0, Player::new(0)),
    };
    Standing {
        kind: object.kind.class(),
        loaded_by_tanks: object.flags.contains(Flags::LOADED_BY_TANKS),
        record_value,
        shot_owner,
    }
}

/// The map square a coordinate lies in, cut toward 0, or `None` off the table.
fn square(coordinate: i32) -> Option<u8> {
    let whole = coordinate / Fixed::ONE.0;
    u8::try_from(whole)
        .ok()
        .filter(|whole| usize::from(*whole) < SIDE)
}

impl World {
    /// Marks the squares under the objects that stand in a tank's way.
    ///
    /// The object marks of every square are cleared first. An object counts when it has no
    /// parent, it [`Flags::HITS`], and it has no model or one that is shown. Its marks go
    /// into every square its box covers. Every player but the one at the keyboard counts
    /// as away, as the route search takes it. An object whose box reaches off the table
    /// marks nothing, where the original writes outside the row.
    pub(super) fn mark_objects(&mut self) {
        let away = |player: Player| player != HUMAN_PLAYER;
        let squares = &mut self.sim.driving.squares;
        squares.clear_objects();
        let counted = self.sim.objects.iter().filter(|object| {
            let shown = object.model.is_none() || !object.hidden;
            !object.gone && object.parent.is_none() && object.flags.contains(Flags::HITS) && shown
        });
        for object in counted {
            let bits = standing(object).bits(object.hit_bits.bits(), away);
            let [x, _, z] = object.pose.position.map(|part| part.0);
            let corner = |axis: usize, at: i32, bound: [Fixed; 3]| square(at.wrapping_add(bound[axis].0));
            let (lowest, highest) = (object.bounds.lowest, object.bounds.highest);
            let from = corner(0, x, lowest).zip(corner(2, z, lowest));
            let to = corner(0, x, highest).zip(corner(2, z, highest));
            if let (Some(from), Some(to)) = (from, to) {
                squares.add_object(bits, from, to);
            }
        }
    }
}
