//! The input of a step, which the step fills as it starts and the crane's steering, the
//! magnet's switch and the pointer then read.

#[cfg(test)]
mod tests;

bitflags::bitflags! {
    /// The buttons held, and which changed since the step before.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, serde::Serialize, serde::Deserialize)]
    pub struct Buttons: u8 {
        /// The first mouse button or F (scan code 33) is held, the act button.
        const ACT = 1 << 1;
        /// The second mouse button or G (scan code 34) is held. The step it goes down
        /// switches the crane's magnet.
        const MAGNET = 1 << 2;
        /// Ctrl is held, the target button.
        const TARGET = 1 << 3;
        /// Shift is held, the add button.
        const ADD = 1 << 4;
        /// [`Self::ACT`] has changed since the step before.
        const ACT_CHANGED = 1 << 5;
        /// [`Self::MAGNET`] has changed since the step before. Nothing reads it: the magnet's
        /// switch keeps its own copy to find the button going down.
        const UNUSED_6 = 1 << 6;
    }
}

impl Buttons {
    /// The bits that say what is held, which the edge bits are worked out from.
    pub const HELD: Self = Self::ACT.union(Self::MAGNET).union(Self::TARGET).union(Self::ADD);

    /// Whether the first button went down on this step. The pointer acts on it while the
    /// player's crane is not frozen.
    #[must_use]
    pub fn acts(self) -> bool {
        self.contains(Self::ACT | Self::ACT_CHANGED)
    }
}

/// A step's input.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, serde::Serialize, serde::Deserialize)]
pub struct Input {
    /// The mouse's movement since the last read, in counts across and down.
    pub counts: [i16; 2],
    /// The buttons.
    pub buttons: Buttons,
}

impl Input {
    /// The two pushes the crane's steering makes of the counts in its first step: a whole map
    /// point for each 8 counts, rounded down. The original multiplies each count by 8, the
    /// mouse multiplier its set-up leaves.
    #[must_use]
    pub fn pushes(&self) -> [i32; 2] {
        const MULTIPLIER: i32 = 8;
        const STEP: i32 = 64;
        const SCALE: i32 = 1_024;
        self.counts
            .map(|count| (i32::from(count) * MULTIPLIER).div_euclid(STEP) * STEP * SCALE)
    }
}

/// The buttons kept from the step before, from which the changes are worked out once the
/// input is filled and the step's key code taken.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, serde::Serialize, serde::Deserialize)]
pub struct Edges {
    last: Buttons,
}

impl Edges {
    /// One step with `held` down: the buttons held, with [`Buttons::ACT_CHANGED`] and
    /// [`Buttons::UNUSED_6`] set by what changed since the step before.
    pub fn step(&mut self, held: Buttons) -> Buttons {
        let held = held & Buttons::HELD;
        let changed = held ^ self.last;
        self.last = held;
        let mut buttons = held;
        buttons.set(Buttons::ACT_CHANGED, changed.contains(Buttons::ACT));
        buttons.set(Buttons::UNUSED_6, changed.contains(Buttons::MAGNET));
        buttons
    }
}
