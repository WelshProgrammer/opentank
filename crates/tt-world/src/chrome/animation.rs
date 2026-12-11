//! The chrome animations and what an instance keeps of one.

use tt_formats::Fixed;
use tt_maths::rounded;

/// One frame of a chrome animation: the share of the model's faces the re-texturing
/// covers, as a percentage, and the drawing passes the frame lasts. A frame of 0 or 1
/// steps lasts one pass.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Frame {
    percent: u16,
    steps: u8,
}

const fn frames<const N: usize>(frames: [(u16, u8); N]) -> [Frame; N] {
    let mut made = [Frame { percent: 0, steps: 0 }; N];
    let mut frame = 0;
    while frame < N {
        made[frame] = Frame {
            percent: frames[frame].0,
            steps: frames[frame].1,
        };
        frame += 1;
    }
    made
}

/// One of the six chrome animations, by number, in the table the original sets up. Each
/// leaves the re-texturing on at its end, over the faces its last frame covers. Animations 3
/// and 4, which nothing starts, are kept so each animation keeps its number and its place in
/// a saved game.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum ChromeAnimation {
    /// Animation 0: the chrome spreads over the model in nine frames.
    Spread,
    /// Animation 1: the chrome drains off the model in eight frames. Its ninth frame is
    /// never written and stays as the allocator's zeros: it covers nothing for one pass.
    Drain,
    /// Animation 2: the chrome blinks on and off and ends on.
    Blink,
    /// Animation 3: the chrome blinks off and on and ends off. Nothing starts it.
    BlinkOff,
    /// Animation 4: a faster blink. The one test that would start it can never pass.
    QuickBlink,
    /// Animation 5: every face at once.
    Whole,
}

impl ChromeAnimation {
    const SPREAD: [Frame; 9] = frames([
        (0, 1),
        (12, 1),
        (24, 1),
        (36, 1),
        (48, 1),
        (60, 1),
        (72, 1),
        (84, 1),
        (100, 1),
    ]);
    const DRAIN: [Frame; 9] = frames([
        (100, 1),
        (84, 1),
        (72, 1),
        (60, 1),
        (48, 1),
        (36, 1),
        (24, 1),
        (0, 1),
        (0, 0),
    ]);
    const BLINK: [Frame; 7] = frames([(100, 2), (0, 2), (100, 2), (0, 2), (100, 4), (0, 4), (100, 1)]);
    const BLINK_OFF: [Frame; 7] = frames([(0, 2), (100, 2), (0, 2), (100, 2), (0, 4), (100, 4), (0, 2)]);
    const QUICK_BLINK: [Frame; 7] = frames([(100, 1), (0, 1), (100, 1), (0, 1), (100, 2), (0, 2), (100, 1)]);
    const WHOLE: [Frame; 1] = frames([(100, 1)]);

    fn frames(self) -> &'static [Frame] {
        match self {
            Self::Spread => &Self::SPREAD,
            Self::Drain => &Self::DRAIN,
            Self::Blink => &Self::BLINK,
            Self::BlinkOff => &Self::BLINK_OFF,
            Self::QuickBlink => &Self::QUICK_BLINK,
            Self::Whole => &Self::WHOLE,
        }
    }
}

/// How many faces of a model of `faces` faces `percent` covers: about the count × the
/// percentage / 100, rounded towards 0.
///
/// The share is rounded to 16.16 ([`rounded`]) before it multiplies the count, and the count
/// in 16.16 wraps from 32,768 faces, as the original's does.
#[must_use]
#[expect(clippy::cast_possible_truncation, reason = "N is stored as 16 bits")]
pub fn faces_covered(faces: usize, percent: u16) -> u16 {
    const HUNDREDTH: f32 = 1.525_878_9e-7;
    let unit = f64::from(Fixed::ONE.0);
    let whole = |value: u16| f64::from((u32::from(value) << Fixed::FRACTION_BITS).cast_signed());
    let share = rounded(whole(percent) * f64::from(HUNDREDTH) * unit);
    let count = whole(u16::try_from(faces).unwrap_or(u16::MAX));
    let covered = rounded(f64::from(share) * count / unit);
    let n = if covered < 0 {
        covered
            .wrapping_neg()
            .wrapping_shr(Fixed::FRACTION_BITS)
            .wrapping_neg()
    } else {
        covered >> Fixed::FRACTION_BITS
    };
    n.cast_unsigned() as u16
}

/// Where an instance is in its chrome animation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
enum Running {
    /// The animation, its frame and the passes the frame has left.
    Frame {
        animation: ChromeAnimation,
        frame: u8,
        steps: u8,
    },
    /// The last animation has ended.
    Ended,
}

/// The re-texturing of an instance: whether it is on, how many faces it covers, and the
/// chrome animation that sets that count.
///
/// A new instance covers no faces and sits at the first frame of animation 0 with no passes
/// left, so one that is only switched on runs animation 0.
///
/// The original leaves these as they were when an instance is freed, and the next owner of
/// that instance finds them. Here every new instance starts afresh.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub struct Retexture {
    on: bool,
    faces: u16,
    running: Running,
}

impl Default for Retexture {
    fn default() -> Self {
        Self {
            on: false,
            faces: 0,
            running: Running::Frame {
                animation: ChromeAnimation::Spread,
                frame: 0,
                steps: 0,
            },
        }
    }
}

impl Retexture {
    /// How many faces the re-texturing covers, counted from the end of the model's face
    /// list, or `None` while it is off.
    #[must_use]
    pub fn covered(&self) -> Option<u16> {
        self.on.then_some(self.faces)
    }

    /// Whether the last animation has ended.
    #[must_use]
    pub fn has_ended(&self) -> bool {
        self.running == Running::Ended
    }

    /// Switches the re-texturing on or off and touches nothing else.
    pub(crate) fn set(&mut self, on: bool) {
        self.on = on;
    }

    /// Starts `animation` on an instance whose model has `faces` faces: switches the
    /// re-texturing on at the animation's first frame.
    pub(crate) fn start(&mut self, animation: ChromeAnimation, faces: usize) {
        let first = animation.frames()[0];
        self.running = Running::Frame {
            animation,
            frame: 0,
            steps: first.steps,
        };
        self.on = true;
        self.faces = faces_covered(faces, first.percent);
    }

    /// One drawing pass of an instance whose model has `faces` faces, which acts while the
    /// re-texturing is on and an animation runs.
    ///
    /// A frame with more than one pass left loses one. Otherwise the next frame starts, and
    /// after the last frame the animation ends with the faces that frame covered.
    pub(crate) fn step(&mut self, faces: usize) {
        let Running::Frame {
            animation,
            frame,
            steps,
        } = self.running
        else {
            return;
        };
        if !self.on {
            return;
        }
        if steps > 1 {
            self.running = Running::Frame {
                animation,
                frame,
                steps: steps - 1,
            };
            return;
        }
        let next = frame.saturating_add(1);
        match animation.frames().get(usize::from(next)) {
            Some(shown) => {
                self.running = Running::Frame {
                    animation,
                    frame: next,
                    steps: shown.steps,
                };
                self.faces = faces_covered(faces, shown.percent);
            }
            None => self.running = Running::Ended,
        }
    }
}
