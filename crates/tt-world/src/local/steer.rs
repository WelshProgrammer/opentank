//! Steering the crane from the keys and the mouse: the routine that turns what is held and
//! the pointer's pushes into a move order once a step.

#[cfg(test)]
mod tests;

use tt_formats::player::Player;
use tt_formats::trig::TrigTable;
use tt_maths::{BeforeTables, NO_HEADING, float_term_by_single, heading, length_2d, rounded};

use crate::object::ObjectNumber;
use crate::order::{Action, Order};

bitflags::bitflags! {
    /// The keys a step reads, as the key handler finds them at its start.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, serde::Serialize, serde::Deserialize)]
    pub struct Keys: u8 {
        /// The left arrow.
        const LEFT = 1 << 0;
        /// The right arrow.
        const RIGHT = 1 << 1;
        /// The up arrow.
        const UP = 1 << 2;
        /// The down arrow.
        const DOWN = 1 << 3;
    }
}

/// What the steering of a step reads: the direction code, as the key handler's poll left it
/// and its case for the step's code then added to it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Pressed {
    /// The direction code: the arrows' bits.
    pub code: Keys,
}

impl From<Keys> for Pressed {
    fn from(keys: Keys) -> Self {
        Self {
            code: direction_code(keys),
        }
    }
}

impl Pressed {
    /// Adds what the case of the step's code does: an arrow's bit goes into the direction
    /// code, whatever the poll found.
    #[must_use]
    pub fn with(mut self, added: Keys) -> Self {
        self.code |= added & Keys::all();
        self
    }
}

/// How much the speed grows in a step while a way is held, and the most it reaches.
const SPEED_STEP: i32 = 131_072;
const TOP_SPEED: i32 = 1_310_720;

/// The speed below which a crane left alone stops, and what the speed is multiplied by on
/// each step until then: the single-precision constant 0.5999908447265625.
const SLOWEST: i32 = 65_536;
const DECAY: f32 = 39_321.0 / 65_536.0;

/// What the pair's sum and difference are divided by, rounding down, to make the two numbers
/// of a move order.
const ORDER_UNIT: i32 = 128;

/// What a heading is taken from when there is none: 1,536 less the flyer's y angle.
const AHEAD: u16 = 1_536;

/// The direction code the key handler makes of the arrows: left, or right when left is up,
/// with up, or down when up is not held.
#[must_use]
pub fn direction_code(keys: Keys) -> Keys {
    let across = if keys.contains(Keys::LEFT) {
        Keys::LEFT
    } else if keys.contains(Keys::RIGHT) {
        Keys::RIGHT
    } else {
        Keys::empty()
    };
    let along = if keys.contains(Keys::UP) {
        Keys::UP
    } else if keys.contains(Keys::DOWN) {
        Keys::DOWN
    } else {
        Keys::empty()
    };
    across | along
}

/// The heading of a direction code, in eighths of a turn of 4,096, or `None` for no arrow
/// or a code the key handler's poll never makes. The case of a step's arrow code can add a
/// bit the poll did not set, which makes left with right, or up with down; for those the
/// steering keeps the heading it had and still counts the code as held.
#[must_use]
pub fn code_heading(code: Keys) -> Option<u16> {
    const EIGHTH: u16 = 512;
    const UP_LEFT: Keys = Keys::UP.union(Keys::LEFT);
    const UP_RIGHT: Keys = Keys::UP.union(Keys::RIGHT);
    const DOWN_LEFT: Keys = Keys::DOWN.union(Keys::LEFT);
    const DOWN_RIGHT: Keys = Keys::DOWN.union(Keys::RIGHT);
    Some(match code {
        Keys::RIGHT => 0,
        DOWN_RIGHT => EIGHTH,
        Keys::DOWN => 2 * EIGHTH,
        DOWN_LEFT => 3 * EIGHTH,
        Keys::LEFT => 4 * EIGHTH,
        UP_LEFT => 5 * EIGHTH,
        Keys::UP => 6 * EIGHTH,
        UP_RIGHT => 7 * EIGHTH,
        _ => return None,
    })
}

/// The pair made of a heading and a speed: the cosine and the sine of the heading's low 12
/// bits, each times the speed. It is (0, 0) for no heading and for a speed
/// of 0.
#[must_use]
pub fn pair(heading: u16, speed: i32, trig: &TrigTable) -> [i32; 2] {
    if heading == NO_HEADING || speed == 0 {
        return [0, 0];
    }
    let angle = usize::from(heading);
    [trig.cos(angle), trig.sin(angle)].map(|entry| float_term_by_single(entry.0, speed))
}

/// The steering's state, which lasts from step to step.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub struct Steering {
    speed: i32,
    pair: [i32; 2],
    heading: u16,
}

impl Default for Steering {
    fn default() -> Self {
        Self {
            speed: 0,
            pair: [0, 0],
            heading: NO_HEADING,
        }
    }
}

impl Steering {
    /// The speed the steering has built up.
    #[must_use]
    pub fn speed(&self) -> i32 {
        self.speed
    }

    /// The heading, as the last direction code with one set it.
    #[must_use]
    pub fn heading(&self) -> u16 {
        self.heading
    }

    /// One step of the steering: the two numbers of the move order to give, or `None` when
    /// both are 0.
    ///
    /// `push` is the pair of pushes made of the step's input
    /// ([`Input::pushes`](crate::local::input::Input::pushes)), `flyer_y_angle` the flyer's y
    /// angle, which a heading is taken from when there is none, and `before` what the heading
    /// reads for a length of 0 ([`tt_maths::heading`]).
    ///
    /// A direction code with any arrow counts as held, and one with a heading sets the
    /// heading; left with right, or up with down, leaves it as it was. While held the speed
    /// grows by 131,072 a step to 1,310,720 at most. Otherwise the pair is made at the larger
    /// of the speed and the push's length, and the speed is then multiplied by nearly 0.6;
    /// below 65,536 the state is cleared. The numbers are the pair's sum and its second part
    /// less its first, each over 128, rounded down.
    pub fn step(
        &mut self,
        pressed: impl Into<Pressed>,
        push: [i32; 2],
        flyer_y_angle: i16,
        trig: &TrigTable,
        before: BeforeTables,
    ) -> Option<[i32; 2]> {
        let code = pressed.into().code;
        if let Some(heading) = code_heading(code) {
            self.heading = heading;
        }
        let held = !code.is_empty();
        let pushed = [
            self.pair[0].wrapping_add(push[0]),
            self.pair[1].wrapping_add(push[1]),
        ];
        let speed = if held {
            self.speed = self.speed.saturating_add(SPEED_STEP).min(TOP_SPEED);
            self.speed
        } else {
            length_2d(push[0], push[1]).max(self.speed)
        };
        let pair = self.toward(push == [0, 0], pushed, speed, flyer_y_angle, trig, before);
        self.pair = pair;
        if !held {
            self.decay();
        }

        let [a, b] = pair;
        let numbers = [a.wrapping_add(b), b.wrapping_sub(a)].map(|sum| sum.div_euclid(ORDER_UNIT));
        (numbers != [0, 0]).then_some(numbers)
    }

    /// The pair of a step in which the heading is kept: along the heading when nothing
    /// pushes, and along the old pair plus the push otherwise, which becomes the heading.
    fn toward(
        &mut self,
        no_push: bool,
        pushed: [i32; 2],
        speed: i32,
        flyer_y_angle: i16,
        trig: &TrigTable,
        before: BeforeTables,
    ) -> [i32; 2] {
        if no_push {
            if self.heading == NO_HEADING {
                self.heading = AHEAD.wrapping_sub(flyer_y_angle.cast_unsigned());
            }
        } else {
            self.heading = heading(pushed[0], pushed[1], speed, trig, before);
        }
        pair(self.heading, speed, trig)
    }

    /// The speed falls to nearly six tenths, and everything is cleared once it is below 65,536.
    fn decay(&mut self) {
        let slower = rounded(f64::from(self.speed) * f64::from(DECAY));
        *self = if slower < SLOWEST {
            Self::default()
        } else {
            Self {
                speed: slower,
                ..*self
            }
        };
    }
}

/// The order that pushes the crane, built of the two numbers of a step for `flyer`, the flyer
/// of `player`: each number over 256, rounded toward 0 and cut to 16 bits. `None` for a player
/// above 3, where the original builds nothing.
#[must_use]
pub fn move_order(numbers: [i32; 2], flyer: ObjectNumber, player: Player) -> Option<Order> {
    #[expect(
        clippy::cast_possible_truncation,
        reason = "the original keeps the low 16 bits"
    )]
    let [first, second] = numbers.map(|number| (number / 256) as i16);
    player.is_player().then_some(Order {
        player,
        object: flyer.raw(),
        action: Action::MoveCrane { first, second },
    })
}
