//! Where the map view looks from, for a view position.

use tt_formats::Fixed;
use tt_formats::level::MapPoint;
use tt_formats::tiles::SQUARE_WIDTH;
use tt_map::{Map, ScreenPoint};
use tt_models::Eye;

use crate::picture;

/// The width of a square in pixels: two map points apart along the map's diagonal.
const SQUARE_PIXELS: i32 = {
    assert!(SQUARE_WIDTH == 48);
    48
};

/// Half the width of a square: how far a map point along x moves a pixel to the right.
const ACROSS_STEP: i32 = SQUARE_PIXELS / 2;

/// Rows between a point at height 0 and one at the greatest height: 186.
const HEIGHT_ROWS: i32 = MapPoint::MAX_HEIGHT as i32 * ScreenPoint::HEIGHT_STEP as i32;

/// How far the eye stands back from the point it looks at along x and along z: 10 map points.
const BACK: i32 = 10 * Fixed::ONE.0;

/// The eye's height, about 7.99, which the original works out from the sine table.
pub(crate) const HEIGHT: Fixed = Fixed(523_808);

/// A count of pixels as map points in 16.16, the way the original works it out: the count over
/// 48 rounded to a single-precision float, then that float times 65,536 rounded to a whole
/// number, to nearest with ties to even both times.
fn map_points(pixels: i32) -> i32 {
    const UNIT: f64 = 65_536.0;
    #[expect(
        clippy::cast_possible_truncation,
        reason = "rounding to a single-precision float, then to a whole number, is the rule"
    )]
    let points = {
        let share = (f64::from(pixels) / f64::from(SQUARE_PIXELS)) as f32;
        (f64::from(share) * UNIT).round_ties_even() as i32
    };
    points
}

/// The eye of the map view at `view`, the map pixel in the picture's top left corner.
///
/// The eye stands 10 map points further along x and along z than the point of height 0 seen
/// in the middle of the picture, at a height of 523,808. The middle is the map pixel `view`
/// plus 320 and 240. With n the points along a side of the map, a = its x − 24 × (n − 1) and
/// b = 2 × (its y − 186), that point is x = (a + b) / 48 and z = (b − a) / 48 map points.
///
/// The view matrix puts that point about 5 rows above the place the tiles give a point of
/// height 0.
#[must_use]
pub fn eye(view: ScreenPoint, map: &Map) -> Eye {
    let middle_x = i32::from(view.x) + i32::from(picture::WIDTH / 2);
    let middle_y = i32::from(view.y) + i32::from(picture::HEIGHT / 2);
    let side_steps = i32::from(map.height().saturating_sub(1));
    let a = middle_x - ACROSS_STEP * side_steps;
    let b = 2 * (middle_y - HEIGHT_ROWS);
    Eye {
        x: Fixed(map_points(a + b).wrapping_add(BACK)),
        y: HEIGHT,
        z: Fixed(map_points(b - a).wrapping_add(BACK)),
    }
}

/// The world x and z of the listener the sound routines take for the map view at `view`:
/// the point of height 0 seen in the middle of the picture, which the eye
/// stands 10 map points behind along x and along z.
#[must_use]
pub fn listener(view: ScreenPoint, map: &Map) -> (Fixed, Fixed) {
    let eye = eye(view, map);
    (
        Fixed(eye.x.0.wrapping_sub(BACK)),
        Fixed(eye.z.0.wrapping_sub(BACK)),
    )
}

#[cfg(test)]
mod tests {
    use tt_formats::level::Terrain;

    use super::*;

    fn flat(side: u8) -> Map {
        let points = vec![0; usize::from(side) * usize::from(side)];
        Map::plain(&Terrain::new(side, side, &points, [0, 2, 4, 8, 14]).unwrap()).unwrap()
    }

    #[test]
    fn pixels_become_map_points_through_two_roundings() {
        assert_eq!(map_points(0), 0);
        assert_eq!(map_points(48), 65_536);
        assert_eq!(map_points(-96), -131_072);
        assert_eq!(map_points(24), 32_768);
        assert_eq!(map_points(1), 1_365);
        assert_eq!(map_points(-1), -1_365);
        assert_eq!(
            map_points(100_001),
            136_534_704,
            "the float keeps 24 bits of 2,083.354"
        );
    }

    /// On a side of 5 the map pixel (96, 234) gives a = 0 and b = 96, the point (2, 2).
    #[test]
    fn the_eye_stands_ten_points_back_from_the_middle_of_the_picture() {
        let map = flat(5);
        let view = ScreenPoint {
            x: 96 - 320,
            y: 234 - 240,
        };
        assert_eq!(
            eye(view, &map),
            Eye {
                x: Fixed(12 * 65_536),
                y: Fixed(523_808),
                z: Fixed(12 * 65_536),
            }
        );
        let right = ScreenPoint {
            x: view.x + 48,
            ..view
        };
        assert_eq!(eye(right, &map).x, Fixed(13 * 65_536));
        assert_eq!(eye(right, &map).z, Fixed(11 * 65_536));
        let down = ScreenPoint {
            y: view.y + 24,
            ..view
        };
        assert_eq!(eye(down, &map).x, Fixed(13 * 65_536));
        assert_eq!(eye(down, &map).z, Fixed(13 * 65_536));
    }

    #[test]
    fn a_longer_side_moves_the_eye_along_the_diagonal() {
        let view = ScreenPoint { x: 0, y: 0 };
        let (short, long) = (eye(view, &flat(5)), eye(view, &flat(7)));
        assert_eq!(long.x.0 - short.x.0, -65_536);
        assert_eq!(long.z.0 - short.z.0, 65_536);
        assert_eq!(long.y, short.y);
    }
}
