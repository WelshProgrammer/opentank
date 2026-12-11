//! The two prompts of the level loop, "Quit Level? Y/N" and "Play Again? Y/N", and the answer
//! to the second. All three are set afresh when the loop starts.

/// The answer to "Play Again? Y/N".
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
enum Answer {
    /// Not answered (2 in the original).
    #[default]
    None,
    /// No (0 in the original).
    No,
    /// Yes (1 in the original).
    Yes,
}

/// The state of the two prompts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub struct Prompts {
    /// Set while "Quit Level? Y/N" is up.
    quit: bool,
    /// Set while "Play Again? Y/N" is up.
    play_again: bool,
    answer: Answer,
    /// Set by a Yes to "Quit Level? Y/N", which ends the level.
    quitting: bool,
}

impl Prompts {
    /// Escape, taken before the key handler's pause test: with the loop not `paused` and no
    /// `winner`, "Quit Level? Y/N" comes up. Pressed again it stays up.
    pub fn escape(&mut self, paused: bool, winner: bool) {
        if !paused && !winner {
            self.quit = true;
        }
    }

    /// Yes: with "Play Again? Y/N" up the answer becomes Yes and the prompt goes. Otherwise,
    /// with "Quit Level? Y/N" up, that prompt goes and the level is to end, as the key
    /// handler's true does.
    pub fn yes(&mut self) {
        if self.play_again {
            self.answer = Answer::Yes;
            self.play_again = false;
        } else if self.quit {
            self.quit = false;
            self.quitting = true;
        }
    }

    /// No: with "Play Again? Y/N" up the answer becomes No and the prompt goes. Otherwise
    /// "Quit Level? Y/N" goes.
    pub fn no(&mut self) {
        if self.play_again {
            self.answer = Answer::No;
            self.play_again = false;
        } else {
            self.quit = false;
        }
    }

    /// The end test on each step once another player's win has been counted out: "Play
    /// Again? Y/N" comes up again and "Quit Level? Y/N" goes. So the prompt stays up until
    /// the level ends, and a later answer replaces an earlier one.
    pub fn lose(&mut self) {
        self.play_again = true;
        self.quit = false;
    }

    /// Whether "Quit Level? Y/N" is up. P does nothing while it is.
    pub fn quit_shown(self) -> bool {
        self.quit
    }

    /// Whether "Play Again? Y/N" is up.
    pub fn play_again_shown(self) -> bool {
        self.play_again
    }

    /// Whether either prompt is up, which ends a pause as a winner does.
    pub fn ends_pause(self) -> bool {
        self.quit || self.play_again
    }

    /// Whether a Yes to "Quit Level? Y/N" has asked for the level to end.
    pub fn quitting(self) -> bool {
        self.quitting
    }

    /// Whether the level may end on this step: "Play Again? Y/N" is not up or has an answer.
    pub fn lets_end(self) -> bool {
        !self.play_again || self.answer != Answer::None
    }

    /// Whether the level is played again once it ends: another player won and the answer
    /// was Yes.
    pub fn replays(self, lost: bool) -> bool {
        lost && self.answer == Answer::Yes
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escape_asks_to_quit_only_unpaused_with_no_winner_and_yes_ends_the_level() {
        let mut prompts = Prompts::default();
        prompts.escape(true, false);
        prompts.escape(false, true);
        assert!(!prompts.quit_shown(), "paused, then a winner");
        prompts.escape(false, false);
        prompts.escape(false, false);
        assert!(prompts.quit_shown() && prompts.ends_pause(), "set, and set again");
        prompts.no();
        assert!(!prompts.quit_shown() && !prompts.quitting());
        prompts.escape(false, false);
        prompts.yes();
        assert!(!prompts.quit_shown() && prompts.quitting());
        assert!(prompts.lets_end());
        assert!(!prompts.replays(false));
    }

    #[test]
    fn a_loss_asks_again_each_step_and_the_last_answer_counts() {
        let mut prompts = Prompts::default();
        prompts.escape(false, false);
        prompts.lose();
        assert!(prompts.play_again_shown() && !prompts.quit_shown());
        assert!(!prompts.lets_end());
        prompts.yes();
        assert!(
            !prompts.play_again_shown() && !prompts.quitting(),
            "the answer, no quit"
        );
        assert!(prompts.lets_end() && prompts.replays(true));
        prompts.lose();
        assert!(prompts.play_again_shown(), "up again on the next step");
        assert!(prompts.lets_end(), "the answer stands");
        prompts.no();
        assert!(prompts.lets_end() && !prompts.replays(true), "the later answer");
    }
}
