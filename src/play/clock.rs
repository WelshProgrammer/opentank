//! The fixed-step clock: it is told how much time has passed and says how many steps of the
//! game are due.

use std::time::Duration;

/// The length of one step of the game at the normal speed: the 49 milliseconds a pass of the
/// original's level loop lasts at the least.
pub const STEP: Duration = Duration::from_millis(49);

/// How fast a level runs: the length of its steps.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Speed {
    /// 55 milliseconds a step, the original's pace on Windows 95.
    Slow,
    /// 49 milliseconds a step, the original's least wait.
    #[default]
    Normal,
    /// 33 milliseconds a step.
    Fast,
}

impl Speed {
    /// Every speed, in the order of their names.
    pub const ALL: [Self; 3] = [Self::Slow, Self::Normal, Self::Fast];

    /// The length of a step at this speed.
    pub const fn step(self) -> Duration {
        match self {
            Self::Slow => Duration::from_millis(55),
            Self::Normal => STEP,
            Self::Fast => Duration::from_millis(33),
        }
    }

    /// The name the settings file gives this speed.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Slow => "slow",
            Self::Normal => "normal",
            Self::Fast => "fast",
        }
    }

    /// The speed named `name`, or `None` for a name that is none of the three.
    pub fn named(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|speed| speed.name() == name)
    }
}

/// The most steps that are due at once. After a stall longer than this many steps the time
/// still owed is dropped, and the game is that far behind the wall clock from then on.
pub const MOST_STEPS_AT_ONCE: u32 = 5;

/// Time taken in and steps given out. It holds the length of a step and the time that has
/// passed and has not yet made up a whole one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Clock {
    step: Duration,
    owed: Duration,
}

impl Clock {
    /// A clock of steps `step` long, with no time owed. A step of no length counts as one
    /// nanosecond.
    pub fn new(step: Duration) -> Self {
        Self {
            step: step.max(Duration::from_nanos(1)),
            owed: Duration::ZERO,
        }
    }

    /// Takes in `elapsed` and gives the number of steps now due.
    ///
    /// Every whole step owed is one step, and the rest is kept for the next call. When
    /// more than [`MOST_STEPS_AT_ONCE`] are owed, that many are due and nothing is kept.
    pub fn advance(&mut self, elapsed: Duration) -> u32 {
        self.owed = self.owed.saturating_add(elapsed);
        let whole = self.owed.as_nanos() / self.step.as_nanos();
        match u32::try_from(whole) {
            Ok(steps) if steps <= MOST_STEPS_AT_ONCE => {
                self.owed -= self.step * steps;
                steps
            }
            _ => {
                self.owed = Duration::ZERO;
                MOST_STEPS_AT_ONCE
            }
        }
    }

    /// How long from now the next step falls due, if no time were owed but what is held.
    pub fn until_next(&self) -> Duration {
        self.step.saturating_sub(self.owed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const fn ms(milliseconds: u64) -> Duration {
        Duration::from_millis(milliseconds)
    }

    #[test]
    fn a_step_is_due_for_every_49_milliseconds() {
        assert_eq!(STEP, ms(49));
        let mut clock = Clock::new(STEP);
        assert_eq!(clock.advance(Duration::ZERO), 0);
        assert_eq!(clock.advance(ms(48)), 0);
        assert_eq!(clock.advance(ms(1)), 1);
        assert_eq!(clock.advance(ms(49)), 1);
        assert_eq!(clock.advance(ms(98)), 2);
        assert_eq!(clock.advance(ms(245)), 5);
        assert_eq!(clock, Clock::new(STEP));
    }

    #[test]
    fn each_speed_steps_at_its_own_length() {
        let lengths = Speed::ALL.map(|speed| (speed.name(), speed.step()));
        assert_eq!(lengths, [("slow", ms(55)), ("normal", ms(49)), ("fast", ms(33))]);
        assert_eq!(Speed::default(), Speed::Normal);
        for (speed, length) in [(Speed::Slow, 55), (Speed::Fast, 33)] {
            let mut clock = Clock::new(speed.step());
            assert_eq!(clock.advance(ms(length - 1)), 0);
            assert_eq!(clock.advance(ms(1)), 1);
            assert_eq!(clock.advance(ms(3 * length + 1)), 3);
            assert_eq!(clock.until_next(), ms(length - 1));
        }
    }

    #[test]
    fn the_time_short_of_a_step_is_carried_to_the_next_call() {
        let mut clock = Clock::new(STEP);
        assert_eq!(clock.advance(ms(30)), 0);
        assert_eq!(clock.until_next(), ms(19));
        assert_eq!(clock.advance(ms(30)), 1);
        assert_eq!(clock.until_next(), ms(38));
        assert_eq!(clock.advance(ms(30)), 0);
        assert_eq!(clock.advance(ms(30)), 1);
        assert_eq!(clock.advance(ms(30)), 1);
        assert_eq!(clock.until_next(), ms(46));
        assert_eq!(clock.advance(ms(100)), 2);
        assert_eq!(clock.until_next(), ms(44));
    }

    #[test]
    fn frames_of_a_60th_of_a_second_give_20_steps_in_980_milliseconds() {
        let frame = Duration::from_nanos(16_666_667);
        let mut clock = Clock::new(STEP);
        let steps: Vec<u32> = (0..59).map(|_| clock.advance(frame)).collect();
        assert_eq!(steps.iter().sum::<u32>(), 20);
        assert!(steps.iter().all(|steps| *steps <= 1));
        assert_eq!(steps[..3], [0, 0, 1]);
    }

    #[test]
    fn a_stall_is_caught_up_to_the_cap_with_the_remainder_kept() {
        assert_eq!(MOST_STEPS_AT_ONCE, 5);
        let mut clock = Clock::new(STEP);
        assert_eq!(clock.advance(ms(5 * 49 + 48)), 5);
        assert_eq!(clock.until_next(), ms(1));
        assert_eq!(clock.advance(ms(1)), 1);
    }

    #[test]
    fn a_stall_past_the_cap_drops_the_time_still_owed() {
        let mut clock = Clock::new(STEP);
        assert_eq!(clock.advance(ms(6 * 49)), 5);
        assert_eq!(clock, Clock::new(STEP));
        assert_eq!(clock.advance(ms(48)), 0);
        assert_eq!(clock.advance(ms(10_000)), 5);
        assert_eq!(clock.until_next(), STEP);
        assert_eq!(clock.advance(ms(48)), 0);
        assert_eq!(clock.advance(ms(1)), 1);
        assert_eq!(clock.advance(Duration::MAX), 5);
        assert_eq!(clock.advance(Duration::MAX), 5);
        assert_eq!(clock, Clock::new(STEP));
    }
}
