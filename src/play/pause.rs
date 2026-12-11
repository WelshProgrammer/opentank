//! The pause of the level loop, which counts how many pauses are nested.

/// Whether the level loop is paused, and how many pauses are nested.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub struct Pause {
    paused: bool,
    count: u32,
}

/// The routine P ran.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Turned {
    /// The pause, which silences the sound.
    Paused,
    /// The unpause, which brings the sound back whether or not the loop goes on.
    Unpaused,
}

impl Pause {
    /// Whether the loop is paused: a paused pass steps nothing.
    pub fn is_paused(self) -> bool {
        self.paused
    }

    /// Pauses the loop and adds one to the nested pauses. Losing the window's focus runs it.
    pub fn pause(&mut self) {
        self.count = self.count.saturating_add(1);
        self.paused = true;
    }

    /// Takes one nested pause off, and the loop goes on once none is left or the level has a
    /// `winner`. The focus coming back runs it. The sound comes back even when the loop stays
    /// paused. Either of the two prompts being up ends the pause as a winner does, so the
    /// caller passes that in `winner` too.
    pub fn unpause(&mut self, winner: bool) {
        if self.count > 0 {
            self.count -= 1;
            if self.count > 0 && !winner {
                return;
            }
        }
        self.paused = false;
    }

    /// P: with no `winner` the pause is turned over, and with one the key does nothing. Says
    /// which of the two ran.
    pub fn toggle(&mut self, winner: bool) -> Option<Turned> {
        if winner {
            return None;
        }
        if self.paused {
            self.unpause(winner);
            Some(Turned::Unpaused)
        } else {
            self.pause();
            Some(Turned::Paused)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn p_turns_the_pause_over_while_the_level_has_no_winner() {
        let mut pause = Pause::default();
        assert_eq!(pause.toggle(false), Some(Turned::Paused));
        assert!(pause.is_paused());
        assert_eq!(pause.toggle(false), Some(Turned::Unpaused));
        assert!(!pause.is_paused());
        assert_eq!(pause.toggle(true), None, "nothing with a winner");
        assert!(!pause.is_paused());
    }

    #[test]
    fn a_focus_loss_in_a_pause_leaves_the_game_paused_when_the_focus_comes_back() {
        let mut pause = Pause::default();
        pause.toggle(false);
        pause.pause();
        pause.unpause(false);
        assert!(pause.is_paused(), "the count is still 1");
        pause.toggle(false);
        assert!(!pause.is_paused());

        pause.pause();
        pause.pause();
        pause.pause();
        assert_eq!(pause.toggle(false), Some(Turned::Unpaused));
        assert!(pause.is_paused(), "P takes 1 from a count of 3");
        pause.unpause(true);
        assert!(!pause.is_paused(), "a winner ends the pause whatever the count");
        pause.unpause(false);
        pause.unpause(false);
        assert_eq!(pause, Pause::default(), "the count stops at 0");
    }
}
