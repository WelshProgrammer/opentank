//! Starting a sample at a place, the one way the world lists a sound for the sound layer.

use tt_formats::Fixed;

use super::World;
use crate::sound::{Impact, Sample, Sound};

impl World {
    /// Starts `sample` at the world x and z `at`, through the impact routine of `impact`
    /// when it has one.
    pub(super) fn sound_at(&mut self, sample: Sample, at: (Fixed, Fixed), impact: Option<Impact>) {
        self.local.sounds.push(Sound { sample, at, impact });
    }

    /// Starts `sample` at the world x and z of the object at `index`.
    pub(super) fn play(&mut self, sample: Sample, index: usize) {
        let [x, _, z] = self.sim.objects[index].world.translation();
        self.sound_at(sample, (Fixed(x), Fixed(z)), None);
    }

    /// Starts `sample` at the x and z of the object at `index`'s own position, which is
    /// within its parent when it has one.
    pub(super) fn play_placed(&mut self, sample: Sample, index: usize) {
        let [x, _, z] = self.sim.objects[index].pose.position;
        self.sound_at(sample, (x, z), None);
    }
}
