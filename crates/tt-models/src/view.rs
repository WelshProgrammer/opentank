//! The view: a parallel projection from one fixed direction.

use tt_formats::Fixed;
use tt_maths::{Matrix, float_term};

use crate::surface::Surface;

/// The unit axes of the camera, which looks along (−10, −8.24, −10) with y up: the direction
/// of screen x, of screen y and of depth.
const CAMERA: [[i32; 3]; 3] = [
    [46_336, 0, -46_336],
    [-23_040, 56_576, -23_040],
    [39_936, 32_768, 39_936],
];

/// The scale of screen x, of screen y and of depth for the 736 × 552 surface, which shows
/// 21.68 by 16.26 world units.
const SCALE: [i32; 3] = [2_221_344, 2_220_336, 4_029_647];

/// What is added to the y entry of the screen y row once the view is worked out: 1.7.
const RAISE: i32 = 111_411;

/// The row of the view that gives screen y, and the column of a row that world y multiplies.
const Y: usize = 1;

/// Where the view looks from, in world units.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Eye {
    /// The x coordinate, in map points.
    pub x: Fixed,
    /// The height.
    pub y: Fixed,
    /// The z coordinate, in map points.
    pub z: Fixed,
}

/// The view matrix the original builds for `eye`, at the game's high resolution: from world
/// space to pixels of the 736 × 552 surface, with y counted up from the bottom row, and a depth
/// that grows towards the viewer. It is the camera matrix multiplied by a scaling matrix.
///
/// Each row of the camera's translation is minus the sum of three float terms, the eye's x, y
/// and z each times an entry of the row, so its last few units follow the float rounding of the
/// original. The scaling matrix puts the eye's ground point in the middle of the surface, and
/// 1.7 is added to the y entry of the screen y row at the end.
#[must_use]
pub fn view(eye: Eye) -> Matrix {
    let camera = Matrix::new(CAMERA.map(|[x, y, z]| {
        let sum = float_term(eye.x.0, x)
            .wrapping_add(float_term(eye.y.0, y))
            .wrapping_add(float_term(eye.z.0, z));
        [x, y, z, sum.wrapping_neg()]
    }));
    let middle = |size: u16| (i32::from(size) - 1) * (Fixed::ONE.0 / 2);
    let [sx, sy, sz] = SCALE;
    let scaling = Matrix::new([
        [sx, 0, 0, middle(Surface::GAME_WIDTH)],
        [0, sy, 0, middle(Surface::GAME_HEIGHT)],
        [0, 0, sz, 0],
    ]);
    let mut rows = *scaling.product(&camera).rows();
    rows[Y][Y] = rows[Y][Y].wrapping_add(RAISE);
    Matrix::new(rows)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_view_from_the_origin_is_the_fixed_turn_about_the_middle_of_the_surface() {
        assert_eq!(
            view(Eye::default()),
            Matrix::new([
                [1_570_537, 0, -1_570_537, 24_084_480],
                [-780_570, 2_028_144, -780_570, 18_055_168],
                [2_455_440, 2_014_720, 2_455_440, 0],
            ])
        );
    }

    #[test]
    fn the_eye_moves_the_translation_only() {
        let eye = Eye {
            x: Fixed(10 * Fixed::ONE.0),
            y: Fixed(523_808),
            z: Fixed(-3 * Fixed::ONE.0),
        };
        let moved = view(eye);
        let still = view(Eye::default());
        for (moved, still) in moved.rows().iter().zip(still.rows()) {
            assert_eq!(moved[..Matrix::TRANSLATION], still[..Matrix::TRANSLATION]);
        }
        // Row 0 of the camera moves by −(10 × 46,336 + 3 × 46,336) = −602,368, and the scale
        // multiplies that over 256 by 8,677.
        let [row, ..] = *moved.rows();
        assert_eq!(row[Matrix::TRANSLATION], 24_084_480 + 8_677 * (-602_368 / 256));
    }
}
