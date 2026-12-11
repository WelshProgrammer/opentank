//! The records of [`Array::TransmittersAndReceivers`]: a transmitter, or with the receiver byte set
//! a receiver.
//!
//! [`Array::TransmittersAndReceivers`]: tt_formats::level::Array::TransmittersAndReceivers

use tt_formats::level::TransmitterOrReceiver;
use tt_formats::objects::ObjectClass;

use super::{Error, Maker, Record, Single, weigh};
use crate::object::{Flags, Kind, Object, Pose, ReceiverPiece, Side};

impl Maker<'_> {
    /// A transmitter, one object. Its flags are the maker's with the [`Flags::FLOATS`] the
    /// loader adds, and its record holds the level's era. With `starts_closed` set it is
    /// closed ([`World::close_object`]). Otherwise the loader opens it, which does nothing to
    /// a new transmitter.
    ///
    /// [`World::close_object`]: crate::World::close_object
    pub(super) fn transmitter(
        &mut self,
        record: Record,
        placed: &TransmitterOrReceiver,
    ) -> Result<(), Error> {
        let kind = Kind::Transmitter(crate::object::Transmitter {
            era: placed.era,
            loose: false,
        });
        let made = self.single(
            record,
            Single {
                kind,
                type_number: ObjectClass::Transmitter.type_number(placed.era.raw(), 0),
                flags: Flags::TRANSMITTER,
                side: Side::Nobody,
                placement: placed.placement,
            },
        )?;
        if placed.starts_closed != 0 {
            self.world.close_object(made.index(), self.tables);
        }
        Ok(())
    }

    /// A receiver, made for the era of the record.
    ///
    /// Each piece is a plain piece of its class's type for the era, with a new object's flags
    /// less [`Flags::INVULNERABLE`], nobody's side, and the weight and strength of its type.
    /// The holder stands where the record says, with the [`Flags::FLOATS`] the loader adds.
    /// It starts closed, as its maker leaves it, and is opened ([`World::open_object`]) when
    /// `starts_closed` is 0.
    ///
    /// [`World::open_object`]: crate::World::open_object
    pub(super) fn receiver(&mut self, record: Record, placed: &TransmitterOrReceiver) -> Result<(), Error> {
        let era = placed.era;
        let piece = |class: ObjectClass, which: ReceiverPiece| -> Result<Object, Error> {
            let number = class.type_number(era.raw(), 0).ok_or(Error::NoType { record })?;
            let bounds = self.bounds(record, number)?;
            let mut object = Object {
                type_number: Some(number),
                model: Some(number),
                flags: Flags::NEW - Flags::INVULNERABLE,
                side: Side::Nobody,
                bounds,
                model_bounds: bounds,
                ..Object::new(Kind::ReceiverPiece(which), Pose::NEW)
            };
            weigh(&mut object, self.tables);
            Ok(object)
        };
        let pieces = [
            piece(ObjectClass::ReceiverBase, ReceiverPiece::Base)?,
            piece(ObjectClass::ReceiverPetals, ReceiverPiece::Petals)?,
            piece(ObjectClass::ReceiverCore, ReceiverPiece::Core)?,
        ];
        let pose = Pose::from(placed.placement);
        let holder = self.world.make_receiver(era, pose, pieces, self.tables.trig);
        let holder = holder.ok_or(Error::Full { record })?;
        if placed.starts_closed == 0 {
            self.world.open_object(holder.index(), self.tables.trig);
        }
        Ok(())
    }
}
