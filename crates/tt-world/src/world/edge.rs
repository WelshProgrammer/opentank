//! The map's edge: the test of whether a box has crossed it and the push back inside.

use tt_formats::Fixed;
use tt_formats::trig::TrigTable;

use super::World;
use crate::hit;
use crate::object::{Flags, Kind, Pose};

/// The y an object's box may not reach: 1,024 map points.
const CEILING: i32 = 67_108_864;

/// Which side of the map a box has crossed along one axis.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Crossed {
    Low,
    High,
}

/// The side a box from `least` to `greatest` about `at` has crossed on an axis that runs
/// from 0 to `far`: the low side when its least is below 0, and otherwise the high side
/// when its greatest is at or past `far`.
fn crossed(at: i32, least: i32, greatest: i32, far: i32) -> Option<Crossed> {
    if at.wrapping_add(least) < 0 {
        Some(Crossed::Low)
    } else if at.wrapping_add(greatest) >= far {
        Some(Crossed::High)
    } else {
        None
    }
}

impl World {
    /// Holds a [`Flags::HELD_IN_MAP`] object at `index` inside the map, unless it has a
    /// parent or is [`Flags::ANCHORED`].
    ///
    /// The box may not pass x or z of 0 or the map's far side less one square, or y of 0 or
    /// [`CEILING`]. A box that crosses a side is moved back flush with it and its velocity
    /// is stopped against the wall ([`hit::against_wall`]). The object is marked
    /// [`Flags::TOUCHED`] and [`Flags::AT_EDGE`], though a carrier is not marked touched.
    pub(super) fn hold_in_map(&mut self, index: usize, trig: &TrigTable) {
        let object = &self.sim.objects[index];
        if object.parent.is_some()
            || object.flags.contains(Flags::ANCHORED)
            || !object.flags.contains(Flags::HELD_IN_MAP)
        {
            return;
        }
        let far = |squares: u8| i32::from(squares) * Fixed::ONE.0 - Fixed::ONE.0;
        let limits = [far(self.sim.map.width()), CEILING, far(self.sim.map.height())];
        let world = object.world.translation();
        let mut position = object.pose.position;
        let mut normal = [0; 3];
        for axis in 0..position.len() {
            let (least, greatest) = (object.bounds.lowest[axis].0, object.bounds.highest[axis].0);
            match crossed(world[axis], least, greatest, limits[axis]) {
                Some(Crossed::Low) => {
                    position[axis] = Fixed(least.wrapping_neg());
                    normal[axis] = 1;
                }
                Some(Crossed::High) => {
                    position[axis] = Fixed(limits[axis].wrapping_sub(greatest));
                    normal[axis] = -1;
                }
                None => {}
            }
        }
        if normal == [0; 3] {
            return;
        }
        let pose = Pose {
            position,
            ..object.pose
        };
        let velocity = hit::against_wall(object.velocity.map(|part| part.0), normal, object.weight.0, trig);
        self.place(index, pose, trig);
        let object = &mut self.sim.objects[index];
        object.velocity = velocity.map(Fixed);
        object.flags.insert(Flags::TOUCHED | Flags::AT_EDGE);
        if object.kind == Kind::Carrier {
            object.flags.remove(Flags::TOUCHED);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_box_crosses_the_low_side_before_the_high_one() {
        assert_eq!(crossed(100, -101, 50, 1_000), Some(Crossed::Low));
        assert_eq!(crossed(100, -100, 50, 1_000), None);
        assert_eq!(crossed(950, -10, 50, 1_000), Some(Crossed::High));
        assert_eq!(crossed(949, -10, 50, 1_000), None);
        assert_eq!(crossed(5, -10, 2_000, 1_000), Some(Crossed::Low));
    }
}
