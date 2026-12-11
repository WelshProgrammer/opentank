//! The points for what is destroyed and the pop-ups that show them.

use tt_formats::Fixed;
use tt_formats::objects::ObjectClass;

use super::World;

/// The points for each thing destroyed, by its kind: a tank part, a tank, a boulder, a sheep
/// or the carrier, and a part-o-matic.
mod rate {
    pub(super) const PART: u32 = 500;
    pub(super) const TANK: u32 = 100;
    pub(super) const BOULDER_OR_SHEEP_OR_CARRIER: u32 = 100;
    pub(super) const MACHINE: u32 = 1_000;
}

/// The slots for pop-ups.
pub const POP_UPS: usize = 99;

/// The last frame of a pop-up that is shown. Frames 0 and 9 of its ten never are.
const LAST_FRAME: u8 = 8;

/// The explosion a pop-up shows, by the sheet its frames come from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Explosion {
    /// Sort 0, frames of 32 by 32: a boulder, a sheep or the carrier.
    Small,
    /// Sort 1, frames of 64 by 64: a tank.
    Medium,
    /// Sort 2, frames of 96 by 96: a tank part and a part-o-matic.
    Large,
}

impl Explosion {
    /// The side of a frame in pixels.
    #[must_use]
    pub fn side(self) -> u16 {
        match self {
            Self::Small => 32,
            Self::Medium => 64,
            Self::Large => 96,
        }
    }

    /// Where frame `frame` is on the sheet: ten in a row, or for the large sort five in each
    /// of two rows.
    #[must_use]
    pub fn frame_at(self, frame: u8) -> (u16, u16) {
        let (side, frame) = (self.side(), u16::from(frame));
        match self {
            Self::Large => (frame % 5 * side, frame / 5 * side),
            _ => (frame * side, 0),
        }
    }
}

/// A small explosion over the map with points written on it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct PopUp {
    pub explosion: Explosion,
    /// The frame shown, 0 to 8.
    pub frame: u8,
    /// The world x and z it stands at.
    pub at: (Fixed, Fixed),
    /// The points, which are drawn as decimal text, with a minus sign first when they are
    /// below 0.
    pub points: i32,
}

/// The points for `count` at `rate`, kept to 16 bits.
fn points(count: u32, rate: u32) -> u16 {
    let [low, high, ..] = count.wrapping_mul(rate).to_le_bytes();
    u16::from_le_bytes([low, high])
}

impl World {
    /// The pop-ups in use, in the order of their slots.
    pub fn pop_ups(&self) -> impl Iterator<Item = &PopUp> {
        self.local.pop_ups.iter().flatten()
    }

    /// Moves every pop-up on by a frame, as drawing a frame of the game does, and frees one
    /// past its last frame. The caller draws what is left, so frames 1 to 8 are seen.
    pub fn advance_pop_ups(&mut self) {
        for slot in &mut self.local.pop_ups {
            *slot = slot
                .filter(|pop_up| pop_up.frame < LAST_FRAME)
                .map(|pop_up| PopUp {
                    frame: pop_up.frame + 1,
                    ..pop_up
                });
        }
    }

    /// Scores the object at `index`: `count` times the points for its kind, kept to 16 bits,
    /// go on the total, and a pop-up shows them over the object when a slot is free. Only a
    /// part, a tank, a boulder, a sheep, a carrier and a part-o-matic score.
    pub(super) fn award(&mut self, index: usize, count: u32) {
        let (rate, explosion) = match self.kind_of(index) {
            ObjectClass::TankPart => (rate::PART, Explosion::Large),
            ObjectClass::Tank => (rate::TANK, Explosion::Medium),
            ObjectClass::BoulderOrSheep | ObjectClass::Carrier => {
                (rate::BOULDER_OR_SHEEP_OR_CARRIER, Explosion::Small)
            }
            ObjectClass::Machine => (rate::MACHINE, Explosion::Large),
            _ => return,
        };
        let points = points(count, rate);
        self.sim.score = self.sim.score.wrapping_add(u32::from(points));
        let [x, _, z] = self.sim.objects[index].world.translation().map(Fixed);
        if let Some(slot) = self.local.pop_ups.iter_mut().find(|slot| slot.is_none()) {
            *slot = Some(PopUp {
                explosion,
                frame: 0,
                at: (x, z),
                points: i32::from(points),
            });
        }
    }

    /// [`TriggerAction::AddScore`](tt_formats::level::TriggerAction::AddScore): `points`,
    /// which may be negative, go on the total, wrapping. With `shown`, a pop-up of the
    /// medium explosion shows them at (`x`, `z`) in whole map points when a slot is free.
    pub(super) fn add_score(&mut self, points: i32, shown: bool, (x, z): (u32, u32)) {
        self.sim.score = self.sim.score.wrapping_add(points.cast_unsigned());
        if !shown {
            return;
        }
        let place = |whole: u32| Fixed(whole.cast_signed().wrapping_shl(16));
        if let Some(slot) = self.local.pop_ups.iter_mut().find(|slot| slot.is_none()) {
            *slot = Some(PopUp {
                explosion: Explosion::Medium,
                frame: 0,
                at: (place(x), place(z)),
                points,
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Explosion, points};

    #[test]
    fn points_are_a_count_times_a_rate_kept_to_16_bits() {
        assert_eq!(points(3, 250), 750);
        assert_eq!(points(4, 20_000), 14_464, "80,000 less 65,536");
        assert_eq!(points(1, 0), 0);
    }

    #[test]
    fn the_large_frames_are_in_two_rows_of_five() {
        assert_eq!(Explosion::Small.frame_at(9), (288, 0));
        assert_eq!(Explosion::Medium.frame_at(9), (576, 0));
        assert_eq!(Explosion::Large.frame_at(4), (384, 0));
        assert_eq!(Explosion::Large.frame_at(7), (192, 96));
    }
}
