//! The 95 picture animations, from a table in the executable.

/// One of the 95 picture animations: its first frame among the frames of the picture
/// sheets, how many frames it has, how many steps each is shown for, and whether it
/// starts again.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct PictureAnimation {
    pub first: u16,
    pub frames: u8,
    pub steps: u8,
    pub repeats: bool,
}

const fn once(first: u16, frames: u8, steps: u8) -> PictureAnimation {
    PictureAnimation {
        first,
        frames,
        steps,
        repeats: false,
    }
}

const fn again(first: u16, frames: u8, steps: u8) -> PictureAnimation {
    PictureAnimation {
        first,
        frames,
        steps,
        repeats: true,
    }
}

/// The animations by number.
const ANIMATIONS: [PictureAnimation; 95] = [
    once(0, 14, 1),
    again(126, 8, 1),
    again(134, 8, 1),
    once(142, 8, 1),
    once(150, 8, 1),
    once(158, 8, 1),
    once(166, 3, 1),
    once(169, 8, 1),
    once(177, 8, 1),
    once(185, 8, 1),
    once(193, 8, 1),
    once(201, 8, 1),
    once(209, 8, 1),
    once(217, 8, 1),
    again(241, 8, 1),
    once(249, 8, 2),
    again(257, 8, 1),
    again(298, 8, 1),
    again(265, 5, 1),
    again(270, 8, 2),
    again(278, 8, 1),
    again(286, 8, 1),
    again(294, 4, 1),
    once(70, 8, 2),
    once(78, 8, 2),
    once(86, 8, 2),
    once(94, 8, 2),
    once(102, 8, 2),
    once(110, 8, 2),
    once(118, 8, 2),
    once(14, 8, 1),
    once(22, 8, 1),
    once(30, 8, 1),
    once(38, 8, 1),
    once(46, 8, 1),
    once(54, 8, 1),
    once(62, 8, 1),
    once(225, 8, 1),
    once(233, 8, 2),
    once(306, 8, 1),
    once(314, 1, 1),
    once(315, 1, 1),
    once(316, 1, 1),
    once(317, 1, 1),
    once(318, 1, 1),
    once(319, 1, 1),
    once(320, 1, 1),
    once(321, 1, 1),
    once(314, 8, 1),
    again(361, 5, 1),
    again(366, 5, 1),
    once(371, 6, 1),
    once(377, 5, 3),
    again(382, 4, 2),
    once(386, 11, 1),
    again(397, 8, 1),
    again(405, 8, 1),
    once(413, 1, 1),
    once(414, 1, 1),
    once(415, 1, 1),
    once(416, 1, 1),
    once(417, 1, 1),
    once(418, 1, 1),
    again(419, 8, 1),
    again(427, 8, 1),
    again(435, 8, 1),
    again(443, 8, 1),
    again(451, 8, 1),
    once(459, 8, 1),
    once(467, 8, 3),
    again(475, 8, 1),
    again(483, 8, 1),
    again(491, 10, 1),
    again(501, 5, 1),
    again(506, 10, 2),
    again(516, 10, 2),
    again(526, 10, 2),
    again(536, 10, 1),
    again(556, 10, 1),
    again(566, 10, 1),
    again(576, 10, 1),
    again(586, 10, 2),
    again(596, 10, 2),
    again(606, 2, 3),
    again(608, 1, 1),
    again(609, 2, 3),
    again(611, 1, 1),
    again(612, 2, 3),
    again(614, 1, 1),
    again(615, 2, 3),
    again(617, 1, 1),
    again(618, 2, 3),
    again(620, 1, 1),
    once(621, 10, 1),
    again(546, 10, 2),
];

impl PictureAnimation {
    /// The animation numbered `number`, 0 to 94.
    #[must_use]
    pub fn of(number: u8) -> Option<Self> {
        ANIMATIONS.get(usize::from(number)).copied()
    }
}

/// Whether a model instance shows the frames of its owner's picture animation. A maker turns
/// it on for the instance it has just made, and only freeing the instance turns it off.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, serde::Serialize, serde::Deserialize)]
pub enum Frames {
    /// A running picture animation changes nothing drawn.
    #[default]
    Hidden,
    /// The instance draws the animation's frame.
    Shown,
}

impl Frames {
    /// The frame an instance draws while `animation` runs, among the frames of the picture
    /// sheets. `None` when hidden or with no animation.
    #[must_use]
    pub fn of(self, animation: Option<Picture>) -> Option<u16> {
        match self {
            Self::Hidden => None,
            Self::Shown => animation.and_then(Picture::shown),
        }
    }
}

/// The state of a running picture animation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub struct Picture {
    /// The animation's number.
    pub number: u8,
    /// The frame shown, counted from the animation's first.
    pub frame: u8,
    /// The steps the frame has left.
    pub steps_left: u8,
}

impl Picture {
    /// Starts animation `number` at its first frame.
    #[must_use]
    pub fn start(number: u8) -> Option<Self> {
        PictureAnimation::of(number).map(|animation| Self {
            number,
            frame: 0,
            steps_left: animation.steps,
        })
    }

    /// The frame shown, among the frames of the picture sheets.
    #[must_use]
    pub fn shown(self) -> Option<u16> {
        PictureAnimation::of(self.number).map(|animation| animation.first + u16::from(self.frame))
    }

    /// One step of the animation. After its last frame a repeating animation starts again
    /// and any other ends, giving `None`.
    #[must_use]
    pub fn step(self) -> Option<Self> {
        let animation = PictureAnimation::of(self.number)?;
        if self.steps_left > 1 {
            return Some(Self {
                steps_left: self.steps_left - 1,
                ..self
            });
        }
        let frame = if self.frame + 1 < animation.frames {
            self.frame + 1
        } else if animation.repeats {
            0
        } else {
            return None;
        };
        Some(Self {
            frame,
            steps_left: animation.steps,
            ..self
        })
    }
}
