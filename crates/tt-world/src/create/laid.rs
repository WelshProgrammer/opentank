//! The records of [`Array::LaidShots`]: shots left lying in the level.
//!
//! [`Array::LaidShots`]: tt_formats::level::Array::LaidShots

use tt_formats::level::Placed;
use tt_formats::objects::{Projectile, ProjectileNumber};
use tt_formats::player::Player;

use super::{Error, Maker, Record};
use crate::object::{Flags, Pose};

impl Maker<'_> {
    /// A shot lying in the level: a [`Projectile::Mine`], [`Projectile::HiddenMine`] or
    /// [`Projectile::Bomb`] by the record's number. Its kind is the owner of a Hidden Mine.
    /// The record's flags replace the ones the maker gave, and the shot is placed at the
    /// record's position, height as it is, and turn.
    ///
    /// For any other number the original places the object of the record before again. Here
    /// that record makes nothing and takes no number.
    pub(super) fn laid_shot(&mut self, record: Record, placed: &Placed) -> Result<(), Error> {
        let laid = |number: &ProjectileNumber| {
            matches!(
                Projectile::from(*number),
                Projectile::Mine | Projectile::HiddenMine | Projectile::Bomb
            )
        };
        let Some(number) = ProjectileNumber::new(placed.number).filter(laid) else {
            tt_formats::unknown_id!(
                tt_formats::report::Scope::Level,
                wanted "projectile",
                placed.number,
                key = record.index,
                stage = "laid by the level",
                record = ?record,
                kind = placed.kind
            );
            return Ok(());
        };
        let pose = Pose::from(placed.placement);
        let flags = Flags::from_bits_retain(placed.flags);
        let made = self
            .world
            .lay_shot(number, Player::new(placed.kind), Some((flags, pose)), self.tables);
        made.map(drop).ok_or(Error::Full { record })
    }
}
