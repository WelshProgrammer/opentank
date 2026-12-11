//! The trigger clock's time: a count of steps, 20 to the second.

/// The steps of the trigger clock in a second.
pub const STEPS_A_SECOND: u32 = 20;

/// A time of the trigger clock, as the count of its steps.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct ClockTime(pub i32);

impl ClockTime {
    /// The time as hours, minutes and seconds, as the clock is shown and the score sheet
    /// splits it: the steps, taken unsigned, over 20 make s, and the hours are s / 3,600, the
    /// minutes s mod 3,600 / 60 and the seconds s mod 60.
    #[must_use]
    pub fn hms(self) -> (u32, u32, u32) {
        let seconds = self.0.cast_unsigned() / STEPS_A_SECOND;
        (seconds / 3_600, seconds % 3_600 / 60, seconds % 60)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_clock_time_splits_into_hours_minutes_and_seconds_of_20_steps() {
        assert_eq!(ClockTime(0).hms(), (0, 0, 0));
        assert_eq!(ClockTime(20 * 3_725 + 19).hms(), (1, 2, 5));
        assert_eq!(ClockTime(-20).hms(), (59_652, 19, 23));
    }
}
