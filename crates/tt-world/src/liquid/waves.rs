//! The heights of a wave preset, as the original tables them.

use tt_formats::Fixed;
use tt_formats::trig::{TURN, TrigTable};
use tt_formats::waves::WavePreset;
use tt_maths::float_term;

/// Degrees in a turn, which the presets count their angles in.
const DEGREES: i32 = 360;

/// The heights of one preset over one period along x and one along z, in rows of the
/// surface.
#[derive(Debug, Clone, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub struct WaveTable {
    x_period: u8,
    z_period: u8,
    heights: Vec<i32>,
}

/// The height of a wave of `amplitude` at `degrees`: the sine table's entry for the angle,
/// times the amplitude, in whole rows rounded towards 0. The entry is the angle × 4,096 / 360
/// rounded towards 0, one less for a negative angle, kept to its low 12 bits.
pub(super) fn height(trig: &TrigTable, degrees: i32, amplitude: Fixed) -> i32 {
    let turn = i64::try_from(TURN).unwrap_or(i64::MAX);
    let entry = i64::from(degrees) * turn / i64::from(DEGREES) - i64::from(degrees < 0);
    let entry = usize::try_from(entry.rem_euclid(turn)).unwrap_or(0);
    float_term(trig.sin(entry).0, amplitude.0) / Fixed::ONE.0
}

impl WaveTable {
    /// The table of `preset` at the angles it holds.
    ///
    /// With px and pz the periods, the entry for (i, j) is half the sum, rounded down, of the
    /// x wave's height at the x angle plus (px − 1 − i) × (360 / pz) degrees and the z wave's
    /// at the z angle plus (pz − 1 − j) × (360 / px), the divisions whole. The original steps
    /// the x wave by the z period's angle and the z wave by the x period's, and so does this.
    #[must_use]
    pub fn new(preset: &WavePreset, trig: &TrigTable) -> Self {
        let (x_period, z_period) = (preset.x_period.get(), preset.z_period.get());
        let (px, pz) = (i32::from(x_period), i32::from(z_period));
        let x_wave = |step: i32| {
            let degrees = i32::from(preset.x_angle) + step * (DEGREES / pz);
            height(trig, degrees, preset.x_amplitude)
        };
        let z_wave = |step: i32| {
            let degrees = i32::from(preset.z_angle) + step * (DEGREES / px);
            height(trig, degrees, preset.z_amplitude)
        };
        let heights = (0..px)
            .flat_map(|i| (0..pz).map(move |j| (i, j)))
            .map(|(i, j)| (x_wave(px - 1 - i) + z_wave(pz - 1 - j)).div_euclid(2))
            .collect();
        Self {
            x_period,
            z_period,
            heights,
        }
    }

    /// The height at the map point (`x`, `z`): the entry for x mod px and z mod pz.
    #[must_use]
    pub fn at(&self, x: u16, z: u16) -> i32 {
        let i = usize::from(x % u16::from(self.x_period));
        let j = usize::from(z % u16::from(self.z_period));
        self.heights[i * usize::from(self.z_period) + j]
    }
}
