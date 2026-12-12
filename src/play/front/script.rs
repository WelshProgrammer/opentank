//! Scripted input for tests of the whole front end: clicks at places, waits for screens,
//! keys and keys that end movies, in place of the mouse and the keyboard, with the screens the
//! front end showed kept in order, and the level played won after a number of steps.

use std::collections::VecDeque;
use std::time::Duration;

use tt_front::{Input, Screen};
use tt_platform::Key;
use tt_world::LOCAL_PLAYER;

use crate::play::game::Game;
use crate::play::session::Driver;

/// One step of a script.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Step {
    /// Waits until the front end shows this screen.
    Reach(Screen),
    /// Presses and lets go of the left button at this place, over three passes.
    Click(i32, i32),
    /// Lets this many passes go by.
    Wait(u16),
    /// Presses the key of this code, as the front end takes it off the key ring.
    Key(u16),
    /// Lets the movie showing play this long, then presses Space.
    Movie(Duration),
}

/// What a script has left to do and what it has seen.
#[derive(Debug, Default)]
pub(super) struct Script {
    steps: VecDeque<Step>,
    pass: u16,
    seen: Vec<Screen>,
    /// The steps of a level left to run before the keyboard player is made the winner. The
    /// loop's own steps are counted: the trigger clock only moves as the level's triggers
    /// add to it.
    win_after: Option<u32>,
}

impl Script {
    /// A script of `steps` that makes the keyboard player win a level once `win_after` of its
    /// steps have run.
    pub(super) fn new(steps: &[Step], win_after: u32) -> Self {
        Self {
            steps: steps.iter().copied().collect(),
            win_after: Some(win_after),
            ..Self::default()
        }
    }

    /// The screens shown so far, each once for each time it came up, and the steps left.
    pub(super) fn seen(&self) -> (Vec<Screen>, Vec<Step>) {
        (self.seen.clone(), self.steps.iter().copied().collect())
    }
}

impl Driver for Script {
    fn front_input(&mut self, screen: Screen) -> Option<Input> {
        if self.seen.last() != Some(&screen) {
            self.seen.push(screen);
        }
        match self.steps.front().copied() {
            Some(Step::Reach(wanted)) if wanted == screen => {
                self.steps.pop_front();
                Some(Input::default())
            }
            Some(Step::Click(x, y)) => {
                let left = self.pass == 1;
                self.pass += 1;
                if self.pass == 3 {
                    self.pass = 0;
                    self.steps.pop_front();
                }
                Some(Input {
                    pointer: (x, y),
                    left,
                    ..Input::default()
                })
            }
            Some(Step::Wait(passes)) => {
                self.pass += 1;
                if self.pass >= passes {
                    self.pass = 0;
                    self.steps.pop_front();
                }
                Some(Input::default())
            }
            _ => Some(Input::default()),
        }
    }

    fn front_key(&mut self) -> Option<u16> {
        let Some(Step::Key(code)) = self.steps.front().copied() else {
            return None;
        };
        self.steps.pop_front();
        Some(code)
    }

    fn finished(&self) -> bool {
        self.steps.is_empty()
    }

    fn movie_key(&mut self, played: Duration) -> Option<Key> {
        match self.steps.front() {
            Some(Step::Movie(length)) if played >= *length => {
                self.steps.pop_front();
                Some(Key::SPACE)
            }
            _ => None,
        }
    }

    fn after_step(&mut self, game: &mut Game<'_>) {
        match self.win_after {
            Some(0) => {
                self.win_after = None;
                game.world.declare_winner(LOCAL_PLAYER);
                tracing::info!("the test makes the keyboard player win");
            }
            Some(left) => self.win_after = Some(left - 1),
            None => {}
        }
    }
}
