//! The score sheet: the game score, the four bars counting up their bonuses and the total.

use tt_formats::sound::FrontSound;
use tt_formats::text::units;
use tt_maths::{rounded, truncated};

use crate::font::TextStyle;
use crate::id;
use crate::picture::PLAIN;
use crate::{FrontEnd, Request, Screen, draw};

/// A step of the trail, and the picture's size.
const STEP: (usize, usize) = (6, 18);
const STEP_WIDTH: u16 = 6;

/// The scales the bars' step counts are taken against: health, tanks and parts.
const HEALTH_SCALE: u32 = 5_000;
const TANK_SCALE: u32 = 4_800;
const PARTS_SCALE: u32 = 50_000;
const SHEEP_EACH: u32 = 100;

/// The float the health bar scales the hopper's strength by, 2.4835269e−9, as its bits, and the
/// other two it multiplies by.
const HOPPER_FACTOR: u32 = 824_879_787;
const SIXTEEN_BITS: f32 = 65_536.0;

/// The values 16 bits hold, for the values cut to 16 bits.
const SIXTEEN_BIT_VALUES: u32 = 65_536;
const HEALTH_FLOAT: f32 = 5_000.0;

/// What the score sheet reads of the level just won.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Tally {
    /// The keyboard player's hopper strength, 0 to 6,144.
    pub hopper: u16,
    /// The white sheep the level started with.
    pub white_sheep: u16,
    /// 100 for each sheep left.
    pub sheep: u16,
    /// 50 for each thing the part-o-matics built.
    pub parts: u32,
    /// 50 for each of the keyboard player's tanks left.
    pub tanks: u16,
}

/// The sheet as it counts: each bar's counter, value and step count, the bonuses kept,
/// and the game score it started from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) struct Sheet {
    counters: [u8; 4],
    done: [bool; 4],
    bars: [(u32, u32); 4],
    bonuses: [u32; 4],
    game_score: u32,
    total: u32,
    pub(crate) running: bool,
}

/// The health bar's value: the hopper strength `h` scaled to 0 to 5,000 through the
/// original's float multiplies, each step rounded to the nearest integer, ties to even.
#[expect(
    clippy::cast_possible_truncation,
    reason = "the result is cut to 16 bits, as the original does"
)]
fn health(h: u16) -> u32 {
    let factor = f64::from(f32::from_bits(HOPPER_FACTOR));
    let loaded = f64::from(i32::from(h).wrapping_mul(65_536));
    let a = rounded(loaded * factor * f64::from(SIXTEEN_BITS));
    let b = rounded(f64::from(a) * f64::from(HEALTH_FLOAT));
    let rounded = if b.wrapping_add(32_768) >= 0 {
        b.wrapping_add(32_768) >> 16
    } else {
        -((-32_768_i32).wrapping_sub(b) >> 16)
    };
    u32::from(rounded.cast_unsigned() as u16)
}

/// The step count of a value `v` against `scale`: ⌊v / ⌊scale / n⌋⌋ for a bar of `n` steps,
/// 0 when the divisor is 0.
fn steps(value: u32, scale: u32, n: u32) -> u32 {
    let divisor = scale.checked_div(n).unwrap_or(0);
    value.checked_div(divisor).unwrap_or(0)
}

/// The bonus after `s` of `n` steps of a bar worth `v`: v when n or v is 0,
/// else v / n × s − 0.5 in doubles, [`truncated`].
fn bonus(n: u32, v: u32, s: u32) -> i32 {
    if n == 0 || v == 0 {
        return v.cast_signed();
    }
    truncated(f64::from(v) / f64::from(n) * f64::from(s) - 0.5)
}

impl FrontEnd<'_> {
    /// Opens the score sheet with the game score in its box and the bars set to count from
    /// the level's `tally`. A bar w pixels wide has at most ⌊w / 6⌋ steps. Health counts
    /// against 5,000, tanks against 4,800, parts against 50,000, and sheep against 100 for each
    /// white sheep the level started with. The parts bar alone is not held to its most steps.
    pub(crate) fn start_score_sheet(&mut self, tally: Tally) {
        self.change_screen(Screen::ScoreSheet);
        let n = |bar| {
            self.find(bar)
                .map_or(0, |index| u32::from(self.items[index].place.w / STEP_WIDTH))
        };
        let health_value = health(tally.hopper);
        let sheep_divisor = (SHEEP_EACH * u32::from(tally.white_sheep)) % SIXTEEN_BIT_VALUES;
        let bars = [
            {
                let most = n(id::SHEET_BARS[0]);
                (health_value, steps(health_value, HEALTH_SCALE, most).min(most))
            },
            {
                let (value, most) = (u32::from(tally.tanks), n(id::SHEET_BARS[1]));
                (value, steps(value, TANK_SCALE, most).min(most))
            },
            {
                let (value, most) = (u32::from(tally.sheep), n(id::SHEET_BARS[2]));
                let q = sheep_divisor.checked_div(most).unwrap_or(0);
                (value, value.checked_div(q).unwrap_or(0).min(most))
            },
            {
                let (value, most) = (tally.parts, n(id::SHEET_BARS[3]));
                (value, steps(value, PARTS_SCALE, most))
            },
        ];
        self.sheet = Sheet {
            bars,
            game_score: self.result.0,
            ..Sheet::default()
        };
        self.play_sheet();
    }

    /// The sheet from the start: the counters, the bonuses and the total cleared, the game
    /// score put back as the score and written in its box, and the counting begun.
    fn play_sheet(&mut self) {
        self.sheet.counters = [0; 4];
        self.sheet.done = [false; 4];
        self.sheet.bonuses = [0; 4];
        self.sheet.total = 0;
        self.result.0 = self.sheet.game_score;
        self.write_number(id::SHEET_GAME_SCORE, &self.sheet.game_score.to_string());
        self.sheet.running = true;
    }

    /// Plays the sheet again from the start, as the original does when the window regains
    /// focus.
    pub(crate) fn replay_sheet(&mut self) {
        self.play_sheet();
    }

    /// A round of the sheet's loop: the animations, each bar not yet done, then the total. Once
    /// every bar is done the total becomes the score.
    pub(crate) fn sheet_round(&mut self) {
        self.step_animations();
        for bar in 0..id::SHEET_BARS.len() {
            if !self.sheet.done[bar] {
                self.sheet.done[bar] = self.step_bar(bar);
            }
        }
        let done = self.sheet.done.iter().all(|done| *done);
        let low = |bonus: u32| bonus % SIXTEEN_BIT_VALUES;
        let bonuses = self.sheet.bonuses;
        self.sheet.total = low(bonuses[0])
            .wrapping_add(low(bonuses[1]))
            .wrapping_add(low(bonuses[2]))
            .wrapping_add(bonuses[3])
            .wrapping_add(self.sheet.game_score);
        self.write_number(id::SHEET_TOTAL, &self.sheet.total.to_string());
        if done {
            self.sheet.running = false;
            self.result.0 = self.sheet.total;
        }
    }

    /// One round of bar `bar`, and `true` when it is done. A bar of no steps shows its value
    /// and is done. Otherwise, while its counter is no more than its step count, each round
    /// plays [`FrontSound::Press`] unless the front end channel is busy, draws the next 6 by 18
    /// trail step, opaque, at the bar's x + 6 × counter, and shows the bonus so far.
    fn step_bar(&mut self, bar: usize) -> bool {
        let (bar_id, box_id) = (id::SHEET_BARS[bar], id::SHEET_BONUSES[bar]);
        let (value, n) = self.sheet.bars[bar];
        let s = self.sheet.counters[bar];
        let shown = if n == 0 {
            bonus(0, value, 0)
        } else if u32::from(s) <= n {
            self.requests.push(Request::SoundUnlessPlaying(FrontSound::Press));
            if let Some(index) = self.find(bar_id) {
                let place = self.items[index].place;
                let at = (
                    i32::from(place.x) + i32::from(STEP_WIDTH) * i32::from(s),
                    i32::from(place.y),
                );
                draw::copy(&mut self.picture, at, STEP, self.assets.trail, false);
            }
            self.sheet.counters[bar] = s.wrapping_add(1);
            bonus(n, value, u32::from(s))
        } else {
            return true;
        };
        self.sheet.bonuses[bar] = shown.cast_unsigned();
        self.write_number(box_id, &shown.to_string());
        n == 0
    }

    /// `number` written centred in item `id` in the plain style.
    fn write_number(&mut self, id: u16, number: &str) {
        if let Some(index) = self.find(id) {
            self.write(index, units(number), TextStyle::Plain, PLAIN);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_hopper_strength_scales_to_5000() {
        assert_eq!(health(0), 0);
        assert_eq!(health(6_144), 5_000);
        assert_eq!(health(3_072), 2_500);
    }

    #[test]
    fn a_bonus_starts_at_0_and_ends_one_short() {
        assert_eq!(bonus(45, 5_000, 0), 0);
        assert_eq!(bonus(45, 5_000, 45), 4_999);
        assert_eq!(bonus(0, 300, 0), 300);
        assert_eq!(steps(5_000, HEALTH_SCALE, 45), 45);
        assert_eq!(steps(51_106, PARTS_SCALE, 45), 46);
    }
}
