//! The light on a face: a level added to the shade row of its polygon.

use tt_formats::Fixed;
use tt_formats::model::Point;

use tt_maths::Matrix;

/// How much of the dot product of a normal and the light makes one level. The division rounds
/// down.
const LEVEL_UNIT: i32 = 67_108_864;

/// The highest level a lit face is given without being set to [`BRIGHTEST`].
const LIT_LIMIT: i32 = 30;

/// The level a lit face is given when its level comes out above [`LIT_LIMIT`].
const BRIGHTEST: i32 = 31;

/// The direction the light travels in, in world space.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Light([i32; 3]);

impl Light {
    /// The light the original sets: a vector of length 16,384 that points mostly downwards,
    /// once quartered.
    pub const GAME: Self = Self([-3_190, -14_193, -7_537]);

    /// A light from its x, y and z.
    #[must_use]
    pub const fn new(direction: [i32; 3]) -> Self {
        Self(direction)
    }

    /// The light's x, y and z.
    #[must_use]
    pub const fn direction(self) -> [i32; 3] {
        self.0
    }

    /// The light in the space of a model placed by `instance`, as the original works it out:
    /// each entry is the light times a column of the matrix, divided by 65,536 and rounded
    /// down. The sums wrap at 32 bits.
    pub(crate) fn in_model_space(self, instance: &Matrix) -> ModelLight {
        ModelLight(std::array::from_fn(|column| {
            let sum = instance
                .rows()
                .iter()
                .zip(self.0)
                .fold(0_i32, |sum, (row, light)| {
                    sum.wrapping_add(row[column].wrapping_mul(light))
                });
            sum.div_euclid(Fixed::ONE.0)
        }))
    }
}

/// A light brought into a model's space.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ModelLight([i32; 3]);

impl ModelLight {
    /// The level of a face with this normal, which is added to the first shade row and cut to
    /// a byte.
    ///
    /// A face turned towards the light gets `ambient` plus the dot product's negation divided
    /// by 67,108,864 and rounded down, and 31 when that comes out above 30. Any other face gets
    /// `ambient` with no limit. The dot product wraps at 32 bits and its negation does too, so
    /// a product of −2,147,483,648 takes 32 off.
    pub(crate) fn level(self, normal: Point, ambient: u8) -> i32 {
        let [x, y, z] = self.0;
        let dot = i32::from(normal.x)
            .wrapping_mul(x)
            .wrapping_add(i32::from(normal.y).wrapping_mul(y))
            .wrapping_add(i32::from(normal.z).wrapping_mul(z));
        if dot >= 0 {
            return i32::from(ambient);
        }
        let level = dot.wrapping_neg().div_euclid(LEVEL_UNIT) + i32::from(ambient);
        if level > LIT_LIMIT { BRIGHTEST } else { level }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn point(x: i16, y: i16, z: i16) -> Point {
        Point { x, y, z }
    }

    #[test]
    fn a_full_normal_facing_the_game_light_adds_seven() {
        let light = Light::GAME.in_model_space(&Matrix::IDENTITY);
        assert_eq!(light, ModelLight([-3_190, -14_193, -7_537]));
        assert_eq!(light.level(point(6_380, 28_385, 15_074), 17), 24);
        assert_eq!(light.level(point(-6_380, -28_385, -15_074), 17), 17);
        assert_eq!(light.level(point(0, 0, 0), 17), 17);
        assert_eq!(light.level(point(0, 4_729, 0), 17), 18);
        assert_eq!(light.level(point(0, 4_728, 0), 17), 17);
    }

    #[test]
    fn a_lit_level_stops_at_31_and_an_unlit_one_does_not() {
        let light = Light::GAME.in_model_space(&Matrix::IDENTITY);
        let facing = point(6_380, 28_385, 15_074);
        assert_eq!(light.level(facing, 23), 30);
        assert_eq!(light.level(facing, 24), 31);
        assert_eq!(light.level(facing, 255), 31);
        assert_eq!(light.level(point(0, -1, 0), 255), 255);
    }

    #[test]
    fn the_one_product_whose_negation_is_negative_takes_32_off() {
        let light = ModelLight([i32::MIN, 0, 0]);
        assert_eq!(light.level(point(1, 0, 0), 40), 8);
        assert_eq!(light.level(point(1, 0, 0), 100), 31);
    }

    #[test]
    fn the_light_turns_with_the_instance() {
        let quarter_turn = Matrix::new([
            [0, 0, Fixed::ONE.0, 0],
            [0, Fixed::ONE.0, 0, 0],
            [-Fixed::ONE.0, 0, 0, 0],
        ]);
        assert_eq!(
            Light::new([100, 200, 300]).in_model_space(&quarter_turn),
            ModelLight([-300, 200, 100])
        );
        let half = Matrix::new([
            [Fixed::ONE.0 / 2, 0, 0, 0],
            [0, Fixed::ONE.0 / 2, 0, 0],
            [0, 0, Fixed::ONE.0 / 2, 0],
        ]);
        assert_eq!(
            Light::new([-3, 3, 1]).in_model_space(&half),
            ModelLight([-2, 1, 0])
        );
    }
}
