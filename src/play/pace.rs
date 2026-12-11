//! Where the loops of a run read the time and how they wait for it.

use std::time::{Duration, Instant};

use tt_platform::Platform;

/// The time the level loop, the front end and the options screen run by. Each loop reads
/// the time only through [`Pace::now`] and waits only through [`Pace::wait`] or
/// [`Pace::sleep`], so a pace of made-up time runs the same passes and steps, each seeing
/// the same time, as the wall clock would have with every wait taken in full.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Pace {
    /// The wall clock, which the game runs by: a wait sleeps.
    WallClock,
    /// Time from `start` that moves only as the loops wait, by the whole of each wait, and
    /// no wait sleeps.
    #[cfg(test)]
    MadeUp {
        /// When the run started.
        start: Instant,
        /// The waits so far, added up.
        waited: Duration,
    },
}

impl Pace {
    /// Made-up time that starts now.
    #[cfg(test)]
    pub(super) fn made_up() -> Self {
        Self::MadeUp {
            start: Instant::now(),
            waited: Duration::ZERO,
        }
    }

    /// The time now.
    pub(super) fn now(self) -> Instant {
        match self {
            Self::WallClock => Instant::now(),
            #[cfg(test)]
            Self::MadeUp { start, waited } => start + waited,
        }
    }

    /// Waits `length`, or on the wall clock until an event comes for `platform`, whichever
    /// is first.
    pub(super) fn wait(&mut self, platform: &mut Platform, length: Duration) {
        match self {
            Self::WallClock => platform.wait(length),
            #[cfg(test)]
            Self::MadeUp { waited, .. } => *waited += length,
        }
    }

    /// The whole milliseconds from `started` to now, as a loop's key repeats and the front
    /// end's timers count them.
    pub(super) fn millis_since(self, started: Instant) -> u64 {
        millis_between(started, self.now())
    }

    /// Waits `length`, whatever comes meanwhile.
    pub(super) fn sleep(&mut self, length: Duration) {
        match self {
            Self::WallClock => std::thread::sleep(length),
            #[cfg(test)]
            Self::MadeUp { waited, .. } => *waited += length,
        }
    }
}

/// The whole milliseconds from `started` to `at`, held to `u64::MAX`.
pub(super) fn millis_between(started: Instant, at: Instant) -> u64 {
    u64::try_from(at.duration_since(started).as_millis()).unwrap_or(u64::MAX)
}
