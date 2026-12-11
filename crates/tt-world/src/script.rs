//! What a level's triggers keep between steps: which triggers are switched off, the aliases
//! and whether the object of each is gone, 64 variables, 32 flags, 15 timers and a clock, the
//! stack of triggers to come back to, and the winner.

mod actions;
#[cfg(test)]
mod tests;

use tt_formats::Fixed;
use tt_formats::clock::STEPS_A_SECOND;
use tt_formats::level::{Alias, TankType, Trigger};
use tt_formats::player::Player;
use tt_maths::rounded;

use crate::object::NO_OBJECT;

/// How many 32-bit variables the triggers keep.
pub const VARIABLES: usize = 64;

/// How many flags the triggers keep.
pub const FLAGS: usize = 32;

/// How many timers the triggers keep.
pub const TIMERS: usize = 15;

/// How many places the stack of triggers to come back to holds.
pub const STACK: usize = 32;

/// The steps a level goes on for once it has a winner.
pub const ENDING_STEPS: u8 = 100;

/// A time in seconds as steps: 20 to the second. A product that does not fit 32 bits comes to
/// the lowest value, as the processor's conversion leaves it.
#[must_use]
pub fn steps(seconds: u32) -> i32 {
    let steps = i64::from(seconds.cast_signed()) * i64::from(STEPS_A_SECOND);
    i32::try_from(steps).unwrap_or(i32::MIN)
}

/// A count of steps as whole seconds, as [`TriggerAction::ReadTimer`] works it out: the count over
/// 20 through a single-precision float, rounded to 16.16 and then towards 0.
///
/// [`TriggerAction::ReadTimer`]: tt_formats::level::TriggerAction::ReadTimer
#[must_use]
pub fn whole_seconds(steps: i32) -> i32 {
    const SECOND: f32 = 1.0 / 1_310_720.0;
    let one = f64::from(Fixed::ONE.0);
    rounded(f64::from(steps) * one * f64::from(SECOND) * one) / Fixed::ONE.0
}

/// One of the 15 timers: a count of steps that drops while the timer runs and is above 0.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, serde::Serialize, serde::Deserialize)]
pub struct Timer {
    /// The steps left.
    pub left: i32,
    /// Whether the timer runs.
    pub running: bool,
}

/// An entry of the alias table.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub struct AliasEntry {
    /// The number of the alias's object, or [`NO_OBJECT`] once it is gone.
    pub object: u16,
    /// Whether the object has been destroyed.
    pub lost: bool,
}

/// What a trigger last asked of the camera.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum Camera {
    /// Back to the flyer of the player at the keyboard.
    Flyer,
    /// Follow the object with this number.
    Object(u16),
    /// Look at a point, in whole map points.
    Point {
        /// The point's x.
        x: i32,
        /// The point's z.
        z: i32,
    },
}

/// A text a trigger showed on a step, for whatever draws the level's messages.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub struct Text {
    /// The text's number in the level's table.
    pub number: u32,
    /// Whether it came from [`TriggerAction::ClearAndShowText`], which empties the message
    /// box before the text, or from [`TriggerAction::ShowText`], which shows the text alone.
    ///
    /// [`TriggerAction::ClearAndShowText`]: tt_formats::level::TriggerAction::ClearAndShowText
    /// [`TriggerAction::ShowText`]: tt_formats::level::TriggerAction::ShowText
    pub clears_box: bool,
}

/// A sample a trigger played at the listener with
/// [`TriggerAction::PlaySample`](tt_formats::level::TriggerAction::PlaySample).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub struct Played {
    /// The sound bank.
    pub bank: u32,
    /// The sample's number in the bank.
    pub sample: u32,
}

/// What a trigger asked of the marker animation of an object. The object is the one the
/// trigger's alias names, and its number is not tested for a live object.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum MarkerRequest {
    /// Marker animation `animation` starts on the object.
    Start {
        /// The object's number.
        object: u16,
        /// The animation's number.
        animation: u32,
    },
    /// The object's marker animation ends.
    End {
        /// The object's number.
        object: u16,
    },
}

/// How a level that has a winner is coming to its end.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub struct Ending {
    /// The winner the end test stored when it passed.
    pub winner: Player,
    /// The steps left.
    pub steps_left: u8,
    /// Set when the count was found at 0: the level is over once the jingle has played out.
    pub over: bool,
}

/// The triggers of a level and their state.
#[derive(Debug, Clone, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub struct Script {
    pub(crate) triggers: Vec<Trigger>,
    pub(crate) off: Vec<bool>,
    pub(crate) aliases: Vec<AliasEntry>,
    pub(crate) live_aliases: usize,
    pub(crate) tank_types: Vec<TankType>,
    #[serde(with = "crate::array")]
    pub(crate) variables: [i32; VARIABLES],
    pub(crate) flags: [u8; FLAGS],
    pub(crate) timers: [Timer; TIMERS],
    pub(crate) clock: i32,
    pub(crate) clock_runs: bool,
    pub(crate) stack: Vec<i32>,
    pub(crate) stopped: bool,
    pub(crate) jump: Option<i32>,
    pub(crate) current: usize,
    pub(crate) camera: Option<Camera>,
    pub(crate) texts: Vec<Text>,
    pub(crate) heard: Vec<Played>,
    pub(crate) markers: Vec<MarkerRequest>,
    pub(crate) buttons: [bool; 2],
    pub(crate) winner: Option<Player>,
    pub(crate) ending: Option<Ending>,
    pub(crate) era_movie: Option<u8>,
}

impl Default for Script {
    fn default() -> Self {
        Self::new(&[], &[], &[])
    }
}

impl Script {
    /// The state a level starts with: every trigger on, every alias with the low 16 bits of
    /// its number, the 15 timers and the clock stopped at 0, and zeros everywhere else. The
    /// stack starts empty; the original never resets its count, which carries over from the
    /// level before.
    #[must_use]
    pub fn new(triggers: &[Trigger], aliases: &[Alias], tank_types: &[TankType]) -> Self {
        let entry = |alias: &Alias| AliasEntry {
            object: u16::try_from(alias.number & u32::from(u16::MAX)).unwrap_or(NO_OBJECT),
            lost: false,
        };
        Self {
            triggers: triggers.to_vec(),
            off: vec![false; triggers.len()],
            aliases: aliases.iter().map(entry).collect(),
            live_aliases: aliases.len(),
            tank_types: tank_types.to_vec(),
            variables: [0; VARIABLES],
            flags: [0; FLAGS],
            timers: [Timer::default(); TIMERS],
            clock: 0,
            clock_runs: false,
            stack: Vec::new(),
            stopped: false,
            jump: None,
            current: 0,
            camera: None,
            texts: Vec::new(),
            heard: Vec::new(),
            markers: Vec::new(),
            buttons: [false; 2],
            winner: None,
            ending: None,
            era_movie: None,
        }
    }

    /// How many triggers the level has.
    #[must_use]
    pub fn triggers(&self) -> usize {
        self.triggers.len()
    }

    /// Whether trigger `place` is switched off.
    #[must_use]
    pub fn is_off(&self, place: usize) -> bool {
        self.off.get(place).copied().unwrap_or(true)
    }

    /// The alias table.
    #[must_use]
    pub fn aliases(&self) -> &[AliasEntry] {
        &self.aliases
    }

    /// The count of aliases whose object still stands.
    #[must_use]
    pub fn live_aliases(&self) -> usize {
        self.live_aliases
    }

    /// The variables.
    #[must_use]
    pub fn variables(&self) -> &[i32; VARIABLES] {
        &self.variables
    }

    /// The flags.
    #[must_use]
    pub fn flags(&self) -> &[u8; FLAGS] {
        &self.flags
    }

    /// The timers.
    #[must_use]
    pub fn timers(&self) -> &[Timer; TIMERS] {
        &self.timers
    }

    /// The clock and whether it runs. Nothing counts it but the level's triggers, so its unit
    /// is whatever they add.
    #[must_use]
    pub fn clock(&self) -> (i32, bool) {
        (self.clock, self.clock_runs)
    }

    /// What a trigger last asked of the camera.
    #[must_use]
    pub fn camera(&self) -> Option<Camera> {
        self.camera
    }

    /// The texts the triggers showed on the last step, in order.
    #[must_use]
    pub fn texts(&self) -> &[Text] {
        &self.texts
    }

    /// The samples the triggers played at the listener on the last step, in order.
    #[must_use]
    pub fn heard(&self) -> &[Played] {
        &self.heard
    }

    /// What the triggers asked of marker animations on the last step, in order.
    #[must_use]
    pub fn markers(&self) -> &[MarkerRequest] {
        &self.markers
    }

    /// The winner, once a trigger has declared one.
    #[must_use]
    pub fn winner(&self) -> Option<Player> {
        self.winner
    }

    /// The movie [`TriggerAction::SetEraMovie`] asked the front end to play after a win.
    ///
    /// [`TriggerAction::SetEraMovie`]: tt_formats::level::TriggerAction::SetEraMovie
    #[must_use]
    pub fn era_movie(&self) -> Option<u8> {
        self.era_movie
    }

    /// How the level is ending, once the end test has seen a winner.
    #[must_use]
    pub fn ending(&self) -> Option<Ending> {
        self.ending
    }

    /// Switches every trigger from `first` to `last` on or off. A place the level has no
    /// trigger at is left out.
    pub(crate) fn switch(&mut self, first: u32, last: u32, off: bool) {
        for place in first..=last {
            let Some(slot) = usize::try_from(place)
                .ok()
                .and_then(|place| self.off.get_mut(place))
            else {
                break;
            };
            *slot = off;
        }
    }

    /// The variable numbered `number`, or 0 past the 64.
    pub(crate) fn variable(&self, number: u32) -> i32 {
        let slot = usize::try_from(number).ok().and_then(|at| self.variables.get(at));
        slot.copied().unwrap_or(0)
    }

    /// Sets the variable numbered `number`. One past the 64 is left alone.
    pub(crate) fn set_variable(&mut self, number: u32, value: i32) {
        if let Some(slot) = usize::try_from(number)
            .ok()
            .and_then(|at| self.variables.get_mut(at))
        {
            *slot = value;
        }
    }

    /// The timer numbered `number`.
    pub(crate) fn timer(&mut self, number: u32) -> Option<&mut Timer> {
        usize::try_from(number)
            .ok()
            .and_then(|at| self.timers.get_mut(at))
    }

    /// The last act of a step of the triggers: each timer that runs and is not 0 loses 1, so one
    /// that [`TriggerAction::AddToTimer`] has left below 0 counts on down and never stops.
    ///
    /// [`TriggerAction::AddToTimer`]: tt_formats::level::TriggerAction::AddToTimer
    pub(crate) fn count_timers(&mut self) {
        for timer in &mut self.timers {
            if timer.running && timer.left != 0 {
                timer.left = timer.left.wrapping_sub(1);
            }
        }
    }

    /// The value the timer actions reach as timer `number`, with no test against 15: timers 0
    /// to 14, and the variables 0 to 63 for timer numbers 18 to 81, which follow the timers in
    /// the original's memory. The others, the value no step counts down, the jump stack and the
    /// alias table, give `None`.
    fn timer_value(&mut self, number: u32) -> Option<&mut i32> {
        const VARIABLES_FROM: usize = 18;
        let at = usize::try_from(number).ok()?;
        if at < TIMERS {
            return self.timers.get_mut(at).map(|timer| &mut timer.left);
        }
        self.variables.get_mut(at.checked_sub(VARIABLES_FROM)?)
    }

    /// The end test of a step, with the test for a winner that the level's set-up picks: the
    /// step that first finds a winner sets the count to 100 and does no more. Each step after
    /// takes 1 off, and the one that finds the count at 0 ends the level.
    pub(crate) fn count_ending(&mut self) {
        let Some(ending) = &mut self.ending else {
            self.ending = self.winner.map(|winner| Ending {
                winner,
                steps_left: ENDING_STEPS,
                over: false,
            });
            return;
        };
        match ending.steps_left.checked_sub(1) {
            Some(left) => ending.steps_left = left,
            None => ending.over = true,
        }
    }
}
