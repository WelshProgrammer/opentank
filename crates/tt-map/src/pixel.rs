//! The pixel of the map's plane that shows a position in the world.

use tt_formats::level::{MapPoint, Position};
use tt_formats::tiles::SQUARE_WIDTH;
use tt_maths::{rounded, single};

use crate::height::HEIGHT_UNIT;
use crate::project::ScreenPoint;

/// Pixels across for each map point along z less each along x: half the width of a square.
const ACROSS_STEP: i32 = {
    assert!(SQUARE_WIDTH == 48);
    24
};

/// Rows down for each map point along x or z.
const DOWN_STEP: i32 = ACROSS_STEP / 2;

/// Rows up for each unit of height.
const HEIGHT_STEP: i32 = ScreenPoint::HEIGHT_STEP as i32;

/// Rows between a point at height 0 and one at the greatest height: 186.
const HEIGHT_ROWS: i32 = MapPoint::MAX_HEIGHT as i32 * HEIGHT_STEP;

/// One unit of the fixed point the routine works in.
const UNIT: i32 = tt_formats::Fixed::ONE.0;

/// The pixel of the map's plane that shows `position`, as the original works it out
/// for a map `side` points along a side.
///
/// With x, y and z the position in 16.16, every product rounded to a single-precision float
/// and then to a whole number, and every division by 65,536 rounded towards 0:
///
/// - the column is 24 × (side − 1) less 24 × (z − x) / 65,536;
/// - h is y × c × 65,536, with c the single-precision float nearest 1 / 12,612, which is the
///   height in ground levels as 16.16;
/// - the row is 186 plus (12 × (x + z) − 6 × h) / 65,536.
///
/// Both are kept to 16 bits. A map point is 24 pixels across and 12 down, and each ground
/// level 6 up, as the tiles have them.
#[must_use]
pub fn map_pixel(position: Position, side: u8) -> ScreenPoint {
    #[expect(
        clippy::cast_precision_loss,
        reason = "the original's constant is the single-precision float nearest 1 / 12,612"
    )]
    const LEVELS_PER_UNIT: f32 = 1.0 / HEIGHT_UNIT.0 as f32;
    let [x, y, z] = position.map(|value| value.0);
    let across = rounded(f64::from(ACROSS_STEP) * single(z.wrapping_sub(x))) / UNIT;
    let levels = rounded(single(y) * f64::from(LEVELS_PER_UNIT) * f64::from(UNIT));
    let down = rounded(f64::from(DOWN_STEP) * single(x.wrapping_add(z)));
    let up = rounded(single(HEIGHT_STEP.wrapping_mul(levels)));
    let column = ACROSS_STEP * (i32::from(side) - 1) - across;
    let row = HEIGHT_ROWS + down.wrapping_sub(up) / UNIT;
    let [x, y] = [column, row].map(|value| {
        let [low, high, ..] = value.to_le_bytes();
        i16::from_le_bytes([low, high])
    });
    ScreenPoint { x, y }
}

#[cfg(test)]
mod tests {
    use tt_formats::Fixed;

    use super::*;

    const ONE: i32 = UNIT;

    fn pixel(position: [i32; 3], side: u8) -> (i16, i16) {
        let pixel = map_pixel(position.map(Fixed), side);
        (pixel.x, pixel.y)
    }

    #[test]
    fn a_map_point_is_24_pixels_across_and_12_down() {
        assert_eq!(pixel([0, 0, 0], 9), (192, 186));
        assert_eq!(pixel([4 * ONE, 0, 4 * ONE], 9), (192, 282));
        assert_eq!(pixel([5 * ONE, 0, 4 * ONE], 9), (216, 294));
        assert_eq!(pixel([4 * ONE, 0, 5 * ONE], 9), (168, 294));
        assert_eq!(pixel([4 * ONE, 0, 4 * ONE], 128), (3_048, 282));
        assert_eq!(pixel([127 * ONE, 0, 0], 128), (6_096, 1_710));
        assert_eq!(pixel([ONE / 2, 0, ONE / 2], 9), (192, 198));
        assert_eq!(pixel([ONE / 4, 0, 0], 9), (198, 189));
    }

    #[test]
    fn a_ground_level_is_6_rows_up() {
        let level = HEIGHT_UNIT.0;
        assert_eq!(pixel([4 * ONE, level, 4 * ONE], 9), (192, 276));
        assert_eq!(pixel([4 * ONE, 31 * level, 4 * ONE], 9), (192, 96));
        assert_eq!(pixel([4 * ONE, -level, 4 * ONE], 9), (192, 288));
        assert_eq!(pixel([4 * ONE, 42_479, 4 * ONE], 9), (192, 261), "20.2 rows up");
        assert_eq!(
            pixel([4 * ONE + ONE / 2, 42_479, 4 * ONE + ONE / 2], 9),
            (192, 273)
        );
    }

    #[test]
    fn a_part_of_a_pixel_is_dropped_towards_0() {
        assert_eq!(pixel([0, 0, 2_730], 9), (192, 186), "24 × 2,730 is 65,520");
        assert_eq!(pixel([0, 0, 2_731], 9), (191, 186));
        assert_eq!(
            pixel([2_730, 0, 0], 9),
            (192, 186),
            "towards 0 from below as well"
        );
        assert_eq!(pixel([2_731, 0, 0], 9), (193, 186));
        assert_eq!(pixel([0, 0, 5_461], 9), (191, 186), "12 × 5,461 is 65,532");
        assert_eq!(pixel([0, 0, 5_462], 9), (190, 187));
        assert_eq!(pixel([0, 2_101, 0], 9), (192, 186), "6 × 10,918 is 65,508");
        assert_eq!(pixel([0, 2_102, 0], 9), (192, 185), "6 × 10,923 is 65,538");
        assert_eq!(pixel([-ONE, 0, -ONE], 9), (192, 162));
    }
}
