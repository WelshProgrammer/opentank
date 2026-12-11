//! The bolt of the Lightning Rod's shot and the Vortex Cannon's: a jagged run of stretches
//! from one place to another, which branches at one joint in four.

use tt_maths::over;

use crate::shot::Stretch;
use crate::world::World;

/// How far a joint may lie from the straight line on each axis, as what a random number is
/// multiplied by and what is then taken off: half a map point either way.
const JOINT: (i32, i32) = (2, 32_768);

/// How far the end of a branch may lie from its joint on each axis, in the same form: two
/// map points either way.
const BRANCH: (i32, i32) = (8, 131_072);

impl World {
    /// The stretches of the bolts made in the last step, in the order they were made. The
    /// original draws a strip along each as it makes it.
    #[must_use]
    pub fn bolts(&self) -> &[Stretch] {
        &self.local.bolts
    }

    /// A bolt of `stretches` stretches from `from` to `to`. Each stretch takes
    /// four random numbers and a branch three more, so the bolt's shape comes from the
    /// numbers the play itself draws on.
    pub(in crate::world) fn bolt(&mut self, from: [i32; 3], to: [i32; 3], stretches: u32) {
        self.stretch([from, from], to, stretches);
    }

    /// One stretch and what follows it. The joint lies a `left`th of the way from `from`
    /// to `end`, jittered on each axis, and the strip runs along `before`, `from` and the
    /// joint. One stretch in four branches: the rest of the bolt is made first, then a
    /// branch of half of `left` stretches to an end near the joint. The order of the
    /// random draws decides the shape, so it follows the original's.
    fn stretch(&mut self, [before, from]: [[i32; 3]; 2], end: [i32; 3], left: u32) {
        let Some(rest) = left.checked_sub(1) else {
            return;
        };
        let whole = i32::try_from(left << 16).unwrap_or(i32::MAX);
        let step = over([0, 1, 2].map(|axis| end[axis].wrapping_sub(from[axis])), whole);
        let joint = [0, 1, 2].map(|axis| {
            from[axis]
                .wrapping_add(step[axis])
                .wrapping_add(self.off_line(JOINT))
        });
        self.local.bolts.push(Stretch([before, from, joint]));
        let branches = self.sim.random.draw() & 3 == 3;
        self.stretch([from, joint], end, rest);
        if branches {
            let end = joint.map(|part| part.wrapping_add(self.off_line(BRANCH)));
            self.stretch([from, joint], end, left >> 1);
        }
    }

    fn off_line(&mut self, (times, less): (i32, i32)) -> i32 {
        self.sim.random.scaled(times, less)
    }
}
