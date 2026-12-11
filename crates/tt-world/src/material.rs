//! Material animations: a scale, and for a few a shift, that an object's world matrix takes
//! while one runs.
//!
//! The 21 animations are records of a table in the executable and their 87 frames the
//! matrices of another, four of which the game builds at start-up. An object keeps the
//! animation's number, a count and the frame.

#[cfg(test)]
mod tests;

use tt_formats::Fixed;
use tt_maths::Matrix;

/// One of the records of the table of animations.
struct Record {
    /// How many frames it has.
    frames: u8,
    /// How many steps a frame lasts.
    delay: u8,
    /// Whether it starts again after its last frame.
    repeats: bool,
    /// The frame multiplies the turn of the object's own matrix from the left and its shift
    /// is left out.
    turn_only: bool,
}

const fn record(frames: u8, delay: u8, repeats: bool) -> Record {
    Record {
        frames,
        delay,
        repeats,
        turn_only: false,
    }
}

/// The delay of the animations that hold one size.
const HELD: u8 = 32;

const RECORDS: [Record; 21] = [
    record(4, 1, true),
    record(9, 2, true),
    record(6, 1, false),
    Record {
        turn_only: true,
        ..record(3, 1, false)
    },
    record(7, 1, true),
    record(2, 1, true),
    record(2, 1, true),
    record(7, 1, false),
    record(18, 1, false),
    record(18, 1, false),
    record(1, HELD, true),
    record(1, HELD, false),
    record(1, HELD, true),
    record(1, HELD, true),
    record(1, HELD, true),
    record(1, HELD, true),
    record(1, HELD, true),
    record(1, HELD, true),
    record(1, HELD, true),
    record(1, HELD, true),
    record(1, HELD, true),
];

/// The first frame of animation `number`: the frames of the animations before it.
fn first_frame(number: u8) -> u8 {
    RECORDS[..usize::from(number)]
        .iter()
        .map(|record| record.frames)
        .sum()
}

/// A frame: the scale along x, y and z and the shift, in 16.16.
#[derive(Clone, Copy)]
struct Frame {
    scale: [i32; 3],
    shift: [i32; 3],
}

const fn scaled(x: i32, y: i32, z: i32) -> Frame {
    Frame {
        scale: [x, y, z],
        shift: [0; 3],
    }
}

const fn even(scale: i32) -> Frame {
    scaled(scale, scale, scale)
}

const fn shifted(frame: Frame, x: i32, z: i32) -> Frame {
    Frame {
        scale: frame.scale,
        shift: [x, 0, z],
    }
}

/// The frames in the order of their numbers, an animation's after the one before it. Those of
/// animations 4, 7, 8 and 9 are the values the original works out at start-up.
const FRAMES: [Frame; 87] = [
    even(Fixed::ONE.0),
    scaled(72_089, Fixed::ONE.0, 52_428),
    even(Fixed::ONE.0),
    scaled(58_982, Fixed::ONE.0, 78_643),
    even(Fixed::ONE.0),
    scaled(63_897, 67_174, 63_897),
    scaled(62_259, 68_812, 62_259),
    scaled(60_620, 70_451, 60_620),
    scaled(58_982, 72_089, 58_982),
    scaled(58_982, 72_089, 58_982),
    scaled(60_620, 70_451, 60_620),
    scaled(62_259, 68_812, 62_259),
    scaled(63_897, 67_174, 63_897),
    even(Fixed::ONE.0),
    shifted(scaled(68_812, Fixed::ONE.0, 62_259), 0, -6_553),
    shifted(scaled(72_089, Fixed::ONE.0, 58_982), 0, -13_107),
    shifted(scaled(75_366, Fixed::ONE.0, 58_982), 0, -6_553),
    scaled(72_089, Fixed::ONE.0, 58_982),
    shifted(scaled(68_812, Fixed::ONE.0, 62_259), 0, 3_276),
    scaled(Fixed::ONE.0, 42_598, Fixed::ONE.0),
    shifted(scaled(Fixed::ONE.0, 55_705, Fixed::ONE.0), 0, Fixed::ONE.0),
    shifted(scaled(Fixed::ONE.0, 62_259, Fixed::ONE.0), 0, Fixed::ONE.0),
    even(49_152),
    even(56_066),
    even(61_880),
    even(65_115),
    even(65_180),
    even(62_068),
    even(56_338),
    shifted(even(Fixed::ONE.0), -1_638, 1_638),
    shifted(even(Fixed::ONE.0), 1_638, -1_638),
    shifted(even(Fixed::ONE.0), -3_276, 3_276),
    shifted(even(Fixed::ONE.0), 3_276, -3_276),
    even(655),
    even(11_578),
    even(22_500),
    even(33_423),
    even(44_346),
    even(55_268),
    even(66_191),
    even(655),
    even(4_296),
    even(7_937),
    even(11_578),
    even(15_219),
    even(18_859),
    even(22_500),
    even(26_141),
    even(29_782),
    even(33_423),
    even(37_064),
    even(40_705),
    even(44_346),
    even(47_987),
    even(51_627),
    even(55_268),
    even(58_909),
    even(62_550),
    even(66_191),
    even(62_550),
    even(58_909),
    even(55_268),
    even(51_627),
    even(47_987),
    even(44_346),
    even(40_705),
    even(37_064),
    even(33_423),
    even(29_782),
    even(26_141),
    even(22_500),
    even(18_859),
    even(15_219),
    even(11_578),
    even(7_937),
    even(4_296),
    even(Fixed::ONE.0 / 2),
    even(Fixed::ONE.0),
    even(2 * Fixed::ONE.0),
    even(3 * Fixed::ONE.0),
    even(4 * Fixed::ONE.0),
    even(5 * Fixed::ONE.0),
    even(6 * Fixed::ONE.0),
    even(7 * Fixed::ONE.0),
    even(8 * Fixed::ONE.0),
    even(9 * Fixed::ONE.0),
    even(10 * Fixed::ONE.0),
];

/// The number of a material animation, named for what its frames do because most have
/// several users. Weapon records carry raw numbers, so any `u8` is one; one of 21 or more
/// starts nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct MaterialNumber(u8);

impl MaterialNumber {
    /// Animation 0, repeating: wider in x and narrower in z, then the reverse. The modern
    /// engines run it.
    pub const WOBBLES: Self = Self(0);
    /// Animation 1, repeating: up to 1.1 tall and 0.9 wide and back. The medieval engines run
    /// it.
    pub const STRETCHES: Self = Self(1);
    /// Animation 2, once: wider in x, narrower in z and moved back, then forward. The
    /// [`Cannon`](tt_formats::objects::Weapon::Cannon) and the
    /// [`HeapLauncher`](tt_formats::objects::Weapon::HeapLauncher) start it at every shot;
    /// that it is a recoil is inferred.
    pub const RECOILS: Self = Self(2);
    /// Animation 3, once and on the turn alone: squashed to 0.65 high and back, the hopper
    /// taking something in.
    pub const SWALLOWS: Self = Self(3);
    /// Animation 4, repeating: 0.75 to 1.0 on every axis, a magnet switched on.
    pub const PULSES: Self = Self(4);
    /// Animation 5, repeating: shifted 1,638 each way. A mine with a tank within 1.25 of its
    /// radius runs it, and so does the turret's top piece with a tank near.
    pub const SHAKES: Self = Self(5);
    /// Animation 6, repeating: shifted 3,276 each way. The stone age engines run it, and so
    /// do an armed mine and a weak [`Bomb`](tt_formats::objects::Projectile::Bomb).
    pub const SHAKES_HARD: Self = Self(6);
    /// Animation 7, once: 0.01 to 1.01 over 7 frames, a crane growing back.
    pub const GROWS_BACK: Self = Self(7);
    /// Animation 8, once: 0.01 to 0.95 over 18 frames, a gate's halves closing.
    pub const GROWS: Self = Self(8);
    /// Animation 9, once: 1.01 to 0.07 over 18 frames, a gate's halves opening.
    pub const SHRINKS: Self = Self(9);
    /// Animation 10, repeating: held at half size.
    pub const HELD_AT_HALF: Self = Self(10);

    /// The animation that holds a model at `size` times its size, for 1 to 10: animations 11
    /// to 20, the ones a bubble's model takes. All but 11 repeat.
    #[must_use]
    pub fn held_at(size: i32) -> Option<Self> {
        const FIRST: u8 = 10;
        let size = u8::try_from(size).ok().filter(|size| (1..=10).contains(size))?;
        Some(Self(FIRST + size))
    }

    /// The number as the original stores it.
    #[must_use]
    pub const fn get(self) -> u8 {
        self.0
    }
}

impl From<u8> for MaterialNumber {
    fn from(number: u8) -> Self {
        Self(number)
    }
}

/// How a frame goes into an object's world matrix.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shown {
    /// The object's own matrix times the frame, so the scale and the shift act along the
    /// model's own axes.
    InModel(Matrix),
    /// The frame times the turn of the object's own matrix, with the own matrix's
    /// translation: animation 3 alone.
    TurnOnly(Matrix),
}

/// A material animation that runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
struct Running {
    number: u8,
    /// The steps the frame still has, counting this one.
    count: u8,
    frame: u8,
}

/// The material animation of an object. A new object has none.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, serde::Serialize, serde::Deserialize)]
pub struct Material(Option<Running>);

impl Material {
    /// How many animations there are.
    pub const ANIMATIONS: u8 = 21;

    /// Starts animation `number` at its first frame, whatever ran before. The original reads
    /// a number of 21 or more past its records; here it starts nothing and what ran goes on.
    pub fn start(&mut self, number: MaterialNumber) {
        let number = number.get();
        if let Some(record) = RECORDS.get(usize::from(number)) {
            self.0 = Some(Running {
                number,
                count: record.delay,
                frame: first_frame(number),
            });
        }
    }

    /// Stops the animation.
    pub fn stop(&mut self) {
        self.0 = None;
    }

    /// Whether one runs.
    #[must_use]
    pub fn runs(&self) -> bool {
        self.0.is_some()
    }

    /// The number of the animation that runs.
    #[must_use]
    pub fn number(&self) -> Option<MaterialNumber> {
        self.0.map(|running| MaterialNumber(running.number))
    }

    /// The number of the frame it is at, counted across every animation.
    #[must_use]
    pub fn frame(&self) -> Option<u8> {
        self.0.map(|running| running.frame)
    }

    /// One step. While the count is above 1 it drops by 1. Otherwise the frame moves on and the
    /// count starts again from the delay; after the last frame an animation that repeats
    /// starts again and any other stops.
    pub fn step(&mut self) {
        let Some(running) = &mut self.0 else {
            return;
        };
        let record = &RECORDS[usize::from(running.number)];
        if running.count > 1 {
            running.count -= 1;
            return;
        }
        let first = first_frame(running.number);
        let last = first + record.frames - 1;
        if running.frame < last {
            running.frame += 1;
            running.count = record.delay;
        } else if record.repeats {
            running.frame = first;
            running.count = record.delay;
        } else {
            self.0 = None;
        }
    }

    /// The matrix of the frame it is at and how it goes into the world matrix.
    #[must_use]
    pub fn shown(&self) -> Option<Shown> {
        let running = self.0?;
        let Frame {
            scale: [x, y, z],
            shift,
        } = FRAMES[usize::from(running.frame)];
        let matrix = Matrix::new([[x, 0, 0, shift[0]], [0, y, 0, shift[1]], [0, 0, z, shift[2]]]);
        Some(if RECORDS[usize::from(running.number)].turn_only {
            Shown::TurnOnly(matrix)
        } else {
            Shown::InModel(matrix)
        })
    }
}
