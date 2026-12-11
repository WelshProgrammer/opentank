//! The actions of a trigger that touch nothing but the triggers' own state, one function for
//! each [`TriggerAction`] of that sort.

#[cfg(doc)]
use tt_formats::level::TriggerAction;

use super::{Camera, Played, STACK, Script, Text, steps, whole_seconds};

impl Script {
    /// [`TriggerAction::AddToVariable`]: variable `a` gains `b`.
    pub(crate) fn add_to_variable(&mut self, a: u32, b: u32) {
        self.set_variable(a, self.variable(a).wrapping_add(b.cast_signed()));
    }

    /// [`TriggerAction::SubtractFromVariable`]: variable `a` loses `b`.
    pub(crate) fn subtract_from_variable(&mut self, a: u32, b: u32) {
        self.set_variable(a, self.variable(a).wrapping_sub(b.cast_signed()));
    }

    /// [`TriggerAction::SetFlag`]: flag `n` becomes 1.
    pub(crate) fn set_flag(&mut self, n: u32) {
        if let Some(flag) = self.flag_mut(n) {
            *flag = 1;
        }
    }

    /// [`TriggerAction::ClearFlag`]: flag `n` becomes 0.
    pub(crate) fn clear_flag(&mut self, n: u32) {
        if let Some(flag) = self.flag_mut(n) {
            *flag = 0;
        }
    }

    /// [`TriggerAction::ToggleFlag`]: flag `n` becomes 1 when it is 0 and 0 otherwise.
    pub(crate) fn toggle_flag(&mut self, n: u32) {
        if let Some(flag) = self.flag_mut(n) {
            *flag = u8::from(*flag == 0);
        }
    }

    /// The flag numbered `n`, none past the 32.
    fn flag_mut(&mut self, n: u32) -> Option<&mut u8> {
        usize::try_from(n).ok().and_then(|at| self.flags.get_mut(at))
    }

    /// [`TriggerAction::ShowText`]: text `n` is shown, which the world lists for its caller.
    pub(crate) fn show_text(&mut self, n: u32) {
        self.texts.push(Text {
            number: n,
            clears_box: false,
        });
    }

    /// [`TriggerAction::ClearAndShowText`]: the message box is emptied and text `n` is shown.
    pub(crate) fn clear_and_show_text(&mut self, n: u32) {
        self.texts.push(Text {
            number: n,
            clears_box: true,
        });
    }

    /// [`TriggerAction::EnableTrigger`]: trigger `n` is switched on.
    pub(crate) fn enable_trigger(&mut self, n: u32) {
        self.switch(n, n, false);
    }

    /// [`TriggerAction::DisableTrigger`]: trigger `n` is switched off.
    pub(crate) fn disable_trigger(&mut self, n: u32) {
        self.switch(n, n, true);
    }

    /// [`TriggerAction::EnableTriggerRange`]: every trigger from `a` to `b` is switched on.
    pub(crate) fn enable_trigger_range(&mut self, a: u32, b: u32) {
        self.switch(a, b, false);
    }

    /// [`TriggerAction::DisableTriggerRange`]: every trigger from `a` to `b` is switched off.
    pub(crate) fn disable_trigger_range(&mut self, a: u32, b: u32) {
        self.switch(a, b, true);
    }

    /// [`TriggerAction::Jump`]: trigger `n` runs next.
    pub(crate) fn jump(&mut self, n: u32) {
        self.jump = Some(n.cast_signed());
    }

    /// [`TriggerAction::Call`]: trigger `n` runs next, with the place after this trigger put on the
    /// stack of 32 when there is room.
    pub(crate) fn call(&mut self, n: u32) {
        if self.stack.len() < STACK {
            self.stack
                .push(i32::try_from(self.current + 1).unwrap_or(i32::MAX));
        }
        self.jump = Some(n.cast_signed());
    }

    /// [`TriggerAction::Return`]: the trigger taken off the stack runs next, or the one at −1 when
    /// the stack is empty.
    pub(crate) fn r#return(&mut self) {
        self.jump = Some(self.stack.pop().unwrap_or(-1));
    }

    /// [`TriggerAction::SubtractFromClock`]: a clock that runs loses `n`, becoming 0 when that
    /// leaves it below 0.
    pub(crate) fn subtract_from_clock(&mut self, n: u32) {
        if self.clock_runs {
            self.clock = self.clock.wrapping_sub(n.cast_signed()).max(0);
        }
    }

    /// [`TriggerAction::AddToClock`]: a clock that runs gains `n`.
    pub(crate) fn add_to_clock(&mut self, n: u32) {
        if self.clock_runs {
            self.clock = self.clock.wrapping_add(n.cast_signed());
        }
    }

    /// [`TriggerAction::SetClock`]: the clock becomes `t` seconds in steps.
    pub(crate) fn set_clock(&mut self, t: u32) {
        self.clock = steps(t);
    }

    /// [`TriggerAction::StopClock`]: the clock stops.
    pub(crate) fn stop_clock(&mut self) {
        self.clock_runs = false;
    }

    /// [`TriggerAction::StartClock`]: the clock starts.
    pub(crate) fn start_clock(&mut self) {
        self.clock_runs = true;
    }

    /// [`TriggerAction::CameraToFlyer`]: the camera is asked for the flyer.
    pub(crate) fn camera_to_flyer(&mut self) {
        self.camera = Some(Camera::Flyer);
    }

    /// [`TriggerAction::CameraToPoint`]: the camera is asked for the map point (`x`, `z`).
    pub(crate) fn camera_to_point(&mut self, x: u32, z: u32) {
        self.camera = Some(Camera::Point {
            x: x.cast_signed(),
            z: z.cast_signed(),
        });
    }

    /// [`TriggerAction::StopTriggers`]: no more triggers run on this step.
    pub(crate) fn stop_triggers(&mut self) {
        self.stopped = true;
    }

    /// [`TriggerAction::SetTimer`]: timer `n` becomes `t` seconds in steps.
    pub(crate) fn set_timer(&mut self, n: u32, t: u32) {
        if let Some(timer) = self.timer(n) {
            timer.left = steps(t);
        }
    }

    /// [`TriggerAction::ReadTimer`]: variable `b` becomes timer `a` in whole seconds
    /// ([`whole_seconds`]), 0 for a timer past the 15.
    pub(crate) fn read_timer(&mut self, a: u32, b: u32) {
        let left = self.timer(a).map_or(0, |timer| timer.left);
        self.set_variable(b, whole_seconds(left));
    }

    /// [`TriggerAction::StartTimer`]: timer `n` starts.
    pub(crate) fn start_timer(&mut self, n: u32) {
        if let Some(timer) = self.timer(n) {
            timer.running = true;
        }
    }

    /// [`TriggerAction::StopTimer`]: timer `n` stops.
    pub(crate) fn stop_timer(&mut self, n: u32) {
        if let Some(timer) = self.timer(n) {
            timer.running = false;
        }
    }

    /// [`TriggerAction::SubtractFromTimer`]: timer `n`, by the low byte of the first value, loses
    /// `t` steps, becoming 0 when the result is below 0, whether the timer runs or not
    /// ([`Script::timer_value`]).
    pub(crate) fn subtract_from_timer(&mut self, n: u32, t: u32) {
        if let Some(left) = self.timer_value(n & 255) {
            *left = left.wrapping_sub(t.cast_signed()).max(0);
        }
    }

    /// [`TriggerAction::AddToTimer`]: timer `n`, by the low byte of the first value, gains `t`
    /// steps, whether the timer runs or not ([`Script::timer_value`]).
    pub(crate) fn add_to_timer(&mut self, n: u32, t: u32) {
        if let Some(left) = self.timer_value(n & 255) {
            *left = left.wrapping_add(t.cast_signed());
        }
    }

    /// [`TriggerAction::SetEraMovie`]: movie `a` is due after a win ([`Script::era_movie`]), kept
    /// as a byte.
    pub(crate) fn set_era_movie(&mut self, a: u32) {
        self.era_movie = Some(a.to_le_bytes()[0]);
    }

    /// [`TriggerAction::PlaySample`]: `sample` of `bank` plays at the listener, which the world
    /// lists for its caller.
    pub(crate) fn play_sample(&mut self, bank: u32, sample: u32) {
        self.heard.push(Played { bank, sample });
    }
}
