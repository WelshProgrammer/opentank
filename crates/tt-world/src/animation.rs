//! Model animations: an object is animated by changing its model from step to step. The
//! frames of the five groups, the four eras and the shared set, are five tables in the
//! executable, and an animation's record is found by its number.

mod frames;
mod numbers;
#[cfg(test)]
mod tests;

use frames::GROUPS;
pub use numbers::{
    AnimationNumber, Group, flyer, funnel_wreck, future, medieval, modern, petals_close, petals_open,
    receiver_pieces, receiver_wreck, shared, stone_age, transmitter_fastens, transmitter_loosens,
    transmitter_rests, wheels,
};

/// The group of an animation number is its top 4 bits and its place in the group the
/// other 12.
const GROUP_SHIFT: u32 = 12;
const PLACE_MASK: u16 = (1 << GROUP_SHIFT) - 1;

/// The steps a frame has left are held in 6 bits.
const LEFT_MASK: u8 = (1 << 6) - 1;

/// A stretch of frames: the models from `first` to `last` one at a time, up or down, each
/// shown for `steps` steps, and the stretch gone through `times` times.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Run {
    first: u16,
    last: u16,
    steps: u8,
    times: u8,
}

impl Run {
    fn models(self) -> u16 {
        self.first.abs_diff(self.last) + 1
    }

    fn frames(self) -> u16 {
        self.models() * u16::from(self.times)
    }

    fn model(self, frame: u16) -> u16 {
        let place = frame % self.models();
        if self.first <= self.last {
            self.first + place
        } else {
            self.first - place
        }
    }
}

/// One animation: its frames and whether it goes back to the first after the last.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Sequence {
    repeats: bool,
    runs: &'static [Run],
}

impl Sequence {
    fn of(number: AnimationNumber) -> Option<&'static Self> {
        let number = number.get();
        let group = GROUPS.get(usize::from(number >> GROUP_SHIFT))?;
        group.get(usize::from(number & PLACE_MASK))
    }

    fn frames(&self) -> u16 {
        self.runs.iter().map(|run| run.frames()).sum()
    }

    /// The model of frame `frame` and the steps it is shown for.
    fn frame(&self, frame: u16) -> Option<(u16, u8)> {
        let mut before = 0;
        self.runs.iter().find_map(|run| {
            let place = frame.checked_sub(before).filter(|&place| place < run.frames());
            before += run.frames();
            place.map(|place| (run.model(place), run.steps))
        })
    }
}

/// The model animation of an object: the animation, its frame, the steps the frame has left
/// and how many times the frame logic runs each step.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub struct Animation {
    number: Option<AnimationNumber>,
    frame: u8,
    left: u8,
    runs: u8,
}

impl Default for Animation {
    /// No animation, and one run of the frame logic a step, as a new object has it.
    fn default() -> Self {
        Self {
            number: None,
            frame: 0,
            left: 0,
            runs: 1,
        }
    }
}

impl Animation {
    /// The number of the animation that is running.
    #[must_use]
    pub fn number(self) -> Option<AnimationNumber> {
        self.number
    }

    /// The frame the animation is on.
    #[must_use]
    pub fn frame(self) -> u8 {
        self.frame
    }

    /// Puts the animation on frame `frame`.
    #[cfg(test)]
    pub(crate) fn set_frame(&mut self, frame: u8) {
        self.frame = frame;
    }

    /// Whether animation `number` is the one running.
    pub(crate) fn runs_number(self, number: AnimationNumber) -> bool {
        self.number == Some(number)
    }

    /// Sets how many times the frame logic runs each step, 0 to 3. At 0 the animation
    /// stays on its frame.
    pub(crate) fn set_runs(&mut self, runs: u8) {
        self.runs = runs.min(3);
    }

    /// Starts animation `number` and gives the model of its first frame. The runs each step
    /// are kept.
    ///
    /// A number that names no animation starts nothing. The original reads a number of a
    /// group above 4 as a pointer to the record.
    pub(crate) fn start(&mut self, number: AnimationNumber) -> Option<u16> {
        let (model, steps) = Sequence::of(number)?.frame(0)?;
        (self.number, self.frame, self.left) = (Some(number), 0, steps & LEFT_MASK);
        Some(model)
    }

    /// Stops the animation. The model stays as it is.
    pub(crate) fn stop(&mut self) {
        self.number = None;
    }

    /// One step: the frame logic as many times as the runs say. It gives the model of the
    /// last frame it moved to, if it moved.
    ///
    /// Each time, a frame with 2 or more steps left loses one. Otherwise the next frame is
    /// taken, with its steps and its model; after the last frame an animation that repeats
    /// takes the first again and any other stops with the last frame's model kept. So a frame
    /// of 0 steps or of 1 is shown for one.
    pub(crate) fn step(&mut self) -> Option<u16> {
        let mut shown = None;
        for _ in 0..self.runs {
            let Some(sequence) = self.number.and_then(Sequence::of) else {
                break;
            };
            if self.left >= 2 {
                self.left -= 1;
                continue;
            }
            let next = u16::from(self.frame) + 1;
            let next = if next < sequence.frames() {
                next
            } else if sequence.repeats {
                0
            } else {
                self.number = None;
                break;
            };
            let Some((model, steps)) = sequence.frame(next) else {
                break;
            };
            self.frame = u8::try_from(next).unwrap_or(u8::MAX);
            self.left = steps & LEFT_MASK;
            shown = Some(model);
        }
        shown
    }
}
