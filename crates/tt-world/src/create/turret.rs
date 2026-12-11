//! The records of [`Array::Turrets`](tt_formats::level::Array::Turrets): a holder with three pieces
//! stacked on it.

use tt_formats::level::Turret;
use tt_formats::objects::ObjectClass;

use super::{Error, Maker, Record};
use crate::object::{Flags, Kind, Object, Pose, TurretTop};

impl Maker<'_> {
    /// The four objects of a turret record.
    ///
    /// The three pieces are plain pieces with a new object's flags, nobody's side, and the
    /// weight and strength of their types. The top piece is hidden. The holder stands where
    /// the record says, at the record's height, with the record's turn.
    pub(super) fn turret(&mut self, record: Record, turret: &Turret) -> Result<(), Error> {
        let piece = |class: ObjectClass, kind: Kind| {
            self.plain_piece(
                record,
                class.type_number(0, 0),
                kind,
                Flags::NEW | Flags::INVULNERABLE,
            )
        };
        let top = Object {
            hidden: true,
            ..piece(ObjectClass::TurretTop, Kind::TurretTop(TurretTop::default()))?
        };
        let pieces = [
            piece(ObjectClass::TurretBase, Kind::TurretBase)?,
            piece(ObjectClass::TurretMiddle, Kind::TurretMiddle)?,
            top,
        ];
        let pose = Pose::from(turret.placement);
        let holder = self.world.make_turret(pose, pieces, self.tables.trig);
        holder.map(drop).ok_or(Error::Full { record })
    }
}
