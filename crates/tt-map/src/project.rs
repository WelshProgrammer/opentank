//! The fixed screen position of every map point, as the original works it out when a
//! level loads.

use tt_formats::level::MapPoint;
use tt_formats::tiles::SQUARE_WIDTH;

use crate::map::Map;

/// A position on the plane the map is drawn on, in pixels: x to the right and y down. The
/// leftmost square of a map starts at x 0, and a point at the greatest height at the top of
/// the map is at y 0.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, serde::Serialize, serde::Deserialize)]
pub struct ScreenPoint {
    /// Pixels to the right.
    pub x: i16,
    /// Pixels down.
    pub y: i16,
}

impl ScreenPoint {
    /// Rows a point moves up the screen for each unit of its height.
    pub const HEIGHT_STEP: i16 = 6;
}

/// Half the width of a square, in pixels: how far a step along x moves a point to the right
/// and a step along z moves it to the left.
const ACROSS_STEP: i16 = {
    assert!(SQUARE_WIDTH == 48);
    24
};

/// Rows down for each step along x or z: a quarter of the width of a square.
const DOWN_STEP: i16 = ACROSS_STEP / 2;

/// Rows between a point at height 0 and one at the greatest height, 186.
const HEIGHT_ROWS: i16 = MapPoint::MAX_HEIGHT as i16 * ScreenPoint::HEIGHT_STEP;

/// Steps from the first point of a grid's side to the last. A side has at most 128 points.
fn steps(points: u8) -> i16 {
    i16::from(points.saturating_sub(1))
}

/// The position of point (`x`, `z`) at `height` in a grid `rows` points long along z.
///
/// The view looks along the map's diagonal with two pixels across to each row down, and height
/// lifts a point straight up the screen. The last term of x puts the leftmost square, the one
/// at x 0 in the last row of squares, at 0. The position is the top left corner of the 48
/// columns the point's square is drawn in, so the point itself is 24 pixels to the right of
/// it.
fn place(x: u8, z: u8, height: u8, rows: u8) -> ScreenPoint {
    let (x, z, height) = (i16::from(x), i16::from(z), i16::from(height));
    ScreenPoint {
        x: (x - z - 1) * ACROSS_STEP + steps(rows) * ACROSS_STEP,
        y: (x + z) * DOWN_STEP + (i16::from(MapPoint::MAX_HEIGHT) - height) * ScreenPoint::HEIGHT_STEP,
    }
}

/// The width and height of the plane a grid of `columns` by `rows` points is drawn on.
pub(crate) fn extent(columns: u8, rows: u8) -> (i16, i16) {
    let steps = steps(columns) + steps(rows);
    (steps * ACROSS_STEP, steps * DOWN_STEP + HEIGHT_ROWS)
}

/// Gives every point of the level's grid its screen position, as the original does.
pub(crate) fn project(map: &mut Map) {
    let rows = map.height();
    for x in 0..map.width() {
        for z in 0..rows {
            let record = map.at_mut(usize::from(x), usize::from(z));
            record.set_screen(place(x, z, record.height(), rows));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::plain;

    const fn at(x: i16, y: i16) -> ScreenPoint {
        ScreenPoint { x, y }
    }

    #[test]
    fn a_step_along_x_goes_right_and_down_and_a_step_along_z_left_and_down() {
        let top = |x, z| place(x, z, 31, 127);
        assert_eq!(top(0, 0), at(3_000, 0));
        assert_eq!(top(1, 0), at(3_024, 12));
        assert_eq!(top(0, 1), at(2_976, 12));
        assert_eq!(top(1, 1), at(3_000, 24));
        assert_eq!(top(126, 0), at(6_024, 1_512));
        assert_eq!(top(0, 126), at(-24, 1_512));
        assert_eq!(top(126, 126), at(3_000, 3_024));
    }

    #[test]
    fn the_leftmost_square_starts_at_0_and_the_rightmost_ends_at_the_width() {
        assert_eq!(place(0, 125, 31, 127).x, 0);
        assert_eq!(place(125, 0, 31, 127).x + 48, extent(127, 127).0);
        assert_eq!(place(0, 2, 31, 4).x, 0);
        assert_eq!(place(7, 0, 31, 4).x + 48, extent(9, 4).0);
    }

    #[test]
    fn each_unit_of_height_below_31_puts_a_point_6_rows_lower() {
        assert_eq!(place(3, 2, 31, 4), at(72, 60));
        assert_eq!(place(3, 2, 30, 4), at(72, 66));
        assert_eq!(place(3, 2, 0, 4), at(72, 246));
        assert_eq!(place(127, 127, 0, 128).y, 3_234);
        assert_eq!(place(0, 0, u8::MAX, 128).y, -1_344);
    }

    #[test]
    fn a_map_is_48_pixels_wide_and_24_rows_high_for_each_square_of_a_side_and_186_rows_more() {
        assert_eq!(extent(127, 127), (6_048, 3_210));
        assert_eq!(extent(63, 63), (2_976, 1_674));
        assert_eq!(extent(128, 128), (6_096, 3_234));
        assert_eq!(extent(9, 4), (264, 318));
        assert_eq!(extent(1, 1), (0, 186));
        assert_eq!(extent(0, 0), (0, 186));
        assert_eq!(plain(5, 5, |_, _| 0).unwrap().screen_size(), (192, 282));
    }

    #[test]
    fn every_point_of_the_grid_gets_its_position_and_no_other_point_does() {
        let map = plain(3, 4, |x, z| x + z).unwrap();
        for (x, z) in [(0, 0), (2, 0), (0, 3), (2, 3), (1, 2)] {
            let record = map.record(usize::from(x), usize::from(z));
            assert_eq!(record.screen(), place(x, z, x + z, 4), "point ({x}, {z})");
        }
        assert_eq!(map.record(0, 3).screen(), at(-24, 204));
        assert_eq!(map.record(0, 3).bytes()[..4], [232, 255, 204, 0]);
        assert_eq!(map.record(2, 3).screen(), at(24, 216));
        assert_eq!(map.record(3, 0).screen(), ScreenPoint::default());
        assert_eq!(map.record(0, 4).screen(), ScreenPoint::default());
    }
}
