//! The records of [`Array::Gates`](tt_formats::level::Array::Gates): a gate of five objects.

use tt_formats::level::Placed;
use tt_formats::objects::ObjectClass;

use super::{Error, Maker, Record};
use crate::object::{Flags, HitBits, Kind, Object, Pose};

impl Maker<'_> {
    /// A gate of the record's kind at its x and z, turned by the y angle of its turn.
    ///
    /// The towers are plain pieces of the tower types for the kind and the numbers 1 and 0,
    /// and the halves of the fence of the fence types for the numbers 0 and 1. Each takes the
    /// weight and strength of its type and is nobody's. The world makes the holder and places
    /// the five ([`crate::World::make_gate`]).
    pub(super) fn gate(&mut self, record: Record, placed: &Placed) -> Result<(), Error> {
        let kind = placed.kind;
        let piece = |class: ObjectClass, number: u8, flags: Flags, hit_bits: HitBits, kind_of: Kind| {
            let made = self.plain_piece(record, class.type_number(kind, number), kind_of, flags)?;
            Ok::<_, Error>(Object { hit_bits, ..made })
        };
        let filed = Object::new(Kind::GateTower, Pose::NEW).hit_bits;
        let tower = |number: u8| {
            piece(
                ObjectClass::GateTower,
                number,
                Flags::GATE_TOWER,
                filed,
                Kind::GateTower,
            )
        };
        let towers = [tower(1)?, tower(0)?];
        let half = |number: u8| {
            let hit_bits = filed - HitBits::FILED;
            piece(
                ObjectClass::GateFence,
                number,
                Flags::GATE_FENCE,
                hit_bits,
                Kind::GateFence(None),
            )
        };
        let halves = [half(0)?, half(1)?];
        let [x, _, z] = placed.placement.position;
        let [_, angle, _] = placed.placement.turn.angles;
        let made = self
            .world
            .make_gate((x, z, angle), kind, towers, halves, self.tables.trig);
        made.map(drop).ok_or(Error::Full { record })
    }
}
