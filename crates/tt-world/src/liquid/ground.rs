//! The terrain squares the water loader leaves with no ground under a liquid.

use tt_formats::level::{GridPosition, Water};
use tt_formats::liquid::Liquid;
use tt_map::Map;

/// Marks the squares of `map` that `water`'s liquids leave with no ground, as the loader does
/// while it fills each system's first pool, the systems in the order of the file.
///
/// Each cell point gives the four squares it is a corner of no ground, or gives them their
/// ground back for acid, the one liquid the ground shows through. Then each step
/// round the pool's edge ring, the last from the last point back to the first, gives one
/// square its ground back by the step's direction, through a table in the executable. A
/// later system's marks stand over an earlier one's. A new map has every square's ground, as
/// the freeing of the last level's water leaves it.
pub(crate) fn mark_ground(water: &Water, map: &mut Map) {
    for pool in water.systems.iter().filter_map(|system| system.first()) {
        let none = pool.liquid != Liquid::Acid;
        for point in &pool.cells {
            let (x, z) = (i32::from(point.x), i32::from(point.y));
            for (square_x, square_z) in [(x, z), (x - 1, z), (x, z - 1), (x - 1, z - 1)] {
                map.set_no_ground(square_x, square_z, none);
            }
        }
        let next = pool.edges.iter().cycle().skip(1);
        for (from, to) in pool.edges.iter().zip(next) {
            if let Some((x, z)) = square_cleared(*from, *to) {
                map.set_no_ground(x, z, false);
            }
        }
    }
}

/// The square a step of the edge ring from `from` to `to` gives its ground back, by the
/// direction of the step: none for a step towards −z or +x, or to a point that is not one of
/// the eight round `from`.
fn square_cleared(from: GridPosition, to: GridPosition) -> Option<(i32, i32)> {
    let (x, z) = (i32::from(from.x), i32::from(from.y));
    match (i32::from(to.x) - x, i32::from(to.y) - z) {
        (-1, 0 | -1) => Some((x - 1, z - 1)),
        (1, -1) => Some((x, z - 1)),
        (1, 1) => Some((x, z)),
        (0 | -1, 1) => Some((x - 1, z)),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(x: u16, y: u16) -> GridPosition {
        GridPosition { x, y }
    }

    #[test]
    fn each_direction_of_a_step_gives_back_the_square_of_the_table() {
        let from = at(10, 20);
        let cases = [
            ((9, 20), Some((9, 19))),
            ((9, 19), Some((9, 19))),
            ((10, 19), None),
            ((11, 19), Some((10, 19))),
            ((11, 20), None),
            ((11, 21), Some((10, 20))),
            ((10, 21), Some((9, 20))),
            ((9, 21), Some((9, 20))),
            ((12, 20), None),
            ((10, 20), None),
        ];
        for ((x, y), square) in cases {
            assert_eq!(square_cleared(from, at(x, y)), square, "a step to ({x}, {y})");
        }
    }
}
