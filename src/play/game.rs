//! One level's game without the window or the sound: the world and what the loop keeps between
//! steps. A step reaches the sound, the mouse, the panel and the frame through a [`Seat`].

#[cfg(test)]
mod tests;

use serde::{Deserialize, Serialize};
use tt_formats::Fixed;
use tt_formats::trig::TrigTable;
use tt_map::ScreenPoint;
use tt_render::{Messages, picture};
use tt_world::local::input::{Edges, Input};
use tt_world::local::keys::{KeyCode, Taken};
use tt_world::local::panel::Group;
use tt_world::local::steer::{Pressed, Steering};
use tt_world::local::view::MapView;
use tt_world::magnet::Button;
use tt_world::{FrameReport, Inputs, LOCAL_PLAYER, Name, Observed, PanelFrame, Tables, Warning, World};

use super::input::Keys;
use super::pause::{Pause, Turned};
use super::prompts::Prompts;
use super::quicksave::Due;
use super::view::{self, View};
use super::{Carried, End};

/// What one step takes from the player and the machine, read from the keys, the mouse and
/// the key queue before the step. The same value always gives the same step.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct StepInput {
    /// The keys held or pressed since the pass before, which every step of the pass is given.
    pub(super) keys: Keys,
    /// The input record: the mouse's counts, or the cursor's in the cursor mode, and the
    /// buttons before their edge bits are made.
    pub(super) record: Input,
    /// The code taken off the key queue, with the modifier keys held then.
    pub(super) code: Option<Taken>,
    /// Whether a spoken message is playing as the step starts.
    pub(super) speaking: bool,
}

/// What a step reaches outside the game: the sound, the mouse, the panel and the frame that
/// observes the world. Whether speech is playing is read a second time from here, as the
/// frame is reported after the step's sounds and key.
pub(super) trait Seat {
    /// The sound's pass over what the world listed, heard at `listener`, paused or not.
    fn sounds(&mut self, world: (&World, &TrigTable), listener: Option<(Fixed, Fixed)>, paused: bool);
    /// Whether a spoken message is playing as the frame is reported, once the step's sounds
    /// have started.
    fn speaking(&self) -> bool;
    /// Whether a stream plays, the jingle or one started over it.
    fn stream_playing(&self) -> bool;
    /// P paused the game: the sound is silenced.
    fn pause_sound(&mut self);
    /// P unpaused the game: the sound comes back.
    fn restore_sound(&mut self);
    /// The message box typed a character.
    fn click(&mut self);
    /// The part-o-matic watch sounded `warning`.
    fn warn(&mut self, warning: Warning);
    /// F9 turned the mouse's mode over to the cursor mode when `cursor_mode`.
    fn switch_mouse(&mut self, cursor_mode: bool);
    /// The panel's buttons with the step's key `code`, giving the group one pressed.
    fn press(&mut self, code: Option<Taken>) -> Option<Group>;
    /// T switched the panel in `world`.
    fn switch_panel(&mut self, world: &World);
    /// Tab switched the panel's lower part in `world`.
    fn tab(&mut self, world: &World);
    /// "," or "." zoomed the radar map, in when `closer`.
    fn zoom_radar(&mut self, closer: bool);
    /// The panel's half of its step, from what the world's half gave.
    fn step_panel(&mut self, world: &World, frame: &PanelFrame, view: ScreenPoint);
    /// A load put the panel's state in `world`: the panel is set to it and drawn whole.
    fn show_loaded(&mut self, world: &World);
    /// What a frame with the view at `view` sees of `world`, without drawing it.
    fn observe(&mut self, world: &World, view: ScreenPoint) -> Observed<'_>;
}

/// The game of one level: the world, its tables, and what the loop keeps from step to step
/// that play reads.
pub(super) struct Game<'a> {
    pub(super) world: World,
    pub(super) tables: Tables<'a>,
    pub(super) view: View,
    pub(super) carried: Carried,
    /// What the key handler's case for the last step's code adds to the next steering.
    pub(super) added: Keys,
    pub(super) steering: Steering,
    pub(super) button: Button,
    pub(super) edges: Edges,
    /// The level's texts, by number.
    texts: Vec<Vec<u16>>,
    pub(super) messages: Messages,
    /// The name over the map that the last frame's observation gave.
    pub(super) name: Option<Name>,
    pub(super) pause: Pause,
    pub(super) prompts: Prompts,
    /// How the level ended, once it has.
    pub(super) ended: Option<End>,
    /// Whether the whole screen is to be drawn again at the end of the panel's step: on a
    /// level's first frame, which starts with the panel shown, and after every unpause.
    pub(super) whole_screen: bool,
    /// What F5 or F8 asked for in the pass.
    pub(super) due: Option<Due>,
}

impl<'a> Game<'a> {
    /// The game of `world` as it was made, stepped with `tables`, with `view` of it and the
    /// level's `texts`. The message ring starts empty, as in the original.
    pub(super) fn new(view: View, world: World, tables: Tables<'a>, texts: Vec<Vec<u16>>) -> Self {
        Self {
            world,
            tables,
            view,
            carried: Carried::default(),
            added: Keys::empty(),
            steering: Steering::default(),
            button: Button::default(),
            edges: Edges::default(),
            texts,
            messages: Messages::default(),
            name: None,
            pause: Pause::default(),
            prompts: Prompts::default(),
            ended: None,
            whole_screen: true,
            due: None,
        }
    }

    /// One step of a pass with `input`, paused or not, reaching `seat`.
    pub(super) fn step(&mut self, input: &StepInput, seat: &mut impl Seat) {
        if self.pause.is_paused() {
            self.paused_pass(input, seat);
        } else {
            self.play_step(input, seat);
        }
    }

    /// One step of the game, in the original's order: the buttons' edge bits, the view's move,
    /// the world's advance ([`World::advance`]), its texts and sounds, the key, the end test
    /// and then the frame's pass, as the original draws a frame for every step. After another
    /// player's win has been counted out, the end test puts "Play Again? Y/N" up on every step.
    ///
    /// The view follows the camera's target, the keyboard player's crane flyer unless a
    /// trigger chose another, shaken by what breaks near it. With no target the arrows move
    /// it. The original moves the view later in its step, after work that never changes what
    /// the camera reads.
    fn play_step(&mut self, input: &StepInput, seat: &mut impl Seat) {
        let buttons = self.edges.step(input.record.buttons);
        match view::on_camera(&self.world, self.carried.sway, self.world.panel().shown) {
            Some(target) => self.view.follow(target),
            None => self.view.step(input.keys),
        }
        self.carried.sway = self.carried.sway.other();
        let inputs = Inputs {
            speaking: input.speaking,
            keys: Pressed::from(input.keys).with(std::mem::take(&mut self.added)),
            push: input.record.pushes(),
            buttons,
        };
        self.world
            .advance(inputs, &mut self.steering, &mut self.button, &self.tables);
        self.put_texts();
        seat.sounds((&self.world, self.tables.trig), self.listener(), false);
        if let Some(code) = input.code {
            self.handle_key(code, seat);
        }
        if self
            .world
            .script()
            .ending()
            .is_some_and(|ending| ending.over && ending.winner != LOCAL_PLAYER)
        {
            self.prompts.lose();
        }
        self.ended = self.ended.or_else(|| self.level_over(seat));
        self.frame_pass(input.code, seat);
    }

    /// One pass of a paused game: nothing steps, the sound makes its pass, the key handler
    /// takes the code and the frame's pass follows. The buttons' edge bits are made as in a
    /// step but nothing reads the input, so the mouse's movement during a pause is lost.
    fn paused_pass(&mut self, input: &StepInput, seat: &mut impl Seat) {
        self.edges.step(input.record.buttons);
        seat.sounds((&self.world, self.tables.trig), self.listener(), true);
        if let Some(code) = input.code {
            self.handle_key(code, seat);
        }
        self.frame_pass(input.code, seat);
    }

    /// Puts the step's texts on the message ring. First an empty text for each cheat made in
    /// the step, where the original puts a line naming the cheat. Then each text the triggers
    /// showed, in turn, with the box emptied first for a text that asks it. A text number past
    /// the level's texts gives an empty text.
    fn put_texts(&mut self) {
        for _ in self.world.cheats_shown() {
            self.messages.put(&[]);
        }
        for text in self.world.script().texts() {
            if text.clears_box {
                self.messages.empty();
            }
            let shown = usize::try_from(text.number)
                .ok()
                .and_then(|number| self.texts.get(number));
            self.messages.put(shown.map_or(&[], Vec::as_slice));
        }
    }

    /// What drawing a frame changes, after every step, paused or not. In order: the message
    /// box types (and clicks), the panel's buttons take `code` ([`Seat::press`]), the world
    /// reports its part of the frame ([`World::report_frame`]), the panel steps and the
    /// part-o-matic watch sounds its warnings. It ends with the frame's look at the world
    /// ([`Game::observe`]), so the world sees a frame on every step, however many steps a
    /// pass runs.
    fn frame_pass(&mut self, code: Option<Taken>, seat: &mut impl Seat) {
        for _ in 0..self.messages.pass() {
            seat.click();
        }
        let report = FrameReport {
            view: self.map_view(),
            speaking: seat.speaking(),
            redrawn: std::mem::take(&mut self.whole_screen),
            pressed: seat.press(code),
        };
        let panel = self.world.report_frame(&report, &self.tables);
        seat.step_panel(&self.world, &panel, self.view.position());
        for warning in self.world.take_warnings() {
            seat.warn(warning);
        }
        self.observe(seat);
    }

    /// Gives the world what a frame of the view sees, without drawing it
    /// ([`World::note_frame`]), and keeps the name over the map for the next frame drawn.
    pub(super) fn observe(&mut self, seat: &mut impl Seat) {
        let observed = seat.observe(&self.world, self.view.position());
        self.name = self.world.note_frame(observed);
    }

    /// The map view of the view's place, with the panel shown or not.
    pub(super) fn map_view(&self) -> MapView {
        picture::map_view(self.view.position(), self.world.panel().shown)
    }

    /// The key handler, for keys pressed with no modifier. Escape asks to quit an unpaused
    /// level with no winner, and P pauses or unpauses unless "Quit Level? Y/N" is up. Every
    /// other key is lost during a pause. Y and N answer the prompt, T shows or hides the panel
    /// and redraws the screen, Tab switches the gauge, "," and "." zoom the radar map, `[` and
    /// `]` walk the group, an arrow steers the next step, F9 turns the cursor mode over, and F5
    /// and F8 save and load the quicksave at the end of the pass. The world takes the rest.
    fn handle_key(&mut self, taken: Taken, seat: &mut impl Seat) {
        let plain = taken.modifiers.is_empty();
        if taken.code == KeyCode::Escape && plain {
            self.prompts.escape(self.pause.is_paused(), self.has_winner());
        } else if taken.code == KeyCode::Pause && plain {
            if self.prompts.quit_shown() {
                return;
            }
            match self.pause.toggle(self.has_winner()) {
                Some(Turned::Paused) => seat.pause_sound(),
                Some(Turned::Unpaused) => {
                    seat.restore_sound();
                    self.whole_screen = true;
                }
                None => {}
            }
        } else if !self.pause.is_paused() {
            match taken.code {
                KeyCode::Yes if plain => self.prompts.yes(),
                KeyCode::No if plain => self.prompts.no(),
                KeyCode::Panel if plain => {
                    self.world.switch_panel();
                    seat.switch_panel(&self.world);
                    self.world.draw_again(&self.tables, &self.map_view());
                }
                KeyCode::Tab if plain => {
                    if self.world.switch_lower() {
                        seat.tab(&self.world);
                    }
                }
                KeyCode::ZoomOut if plain => seat.zoom_radar(false),
                KeyCode::ZoomIn if plain => seat.zoom_radar(true),
                KeyCode::Previous if plain => self.world.previous_in_group(self.world.panel().group.raw()),
                KeyCode::Next if plain => self.world.next_in_group(self.world.panel().group.raw()),
                KeyCode::Arrow(keys) if plain => self.added |= keys,
                KeyCode::MouseMode if plain => {
                    self.carried.cursor_mode = !self.carried.cursor_mode;
                    seat.switch_mouse(self.carried.cursor_mode);
                }
                KeyCode::Quicksave if plain => self.due = Some(Due::Save),
                KeyCode::Quickload if plain => self.due = Some(Due::Load),
                _ => self.world.key(taken, &self.tables),
            }
        }
    }

    /// How the level ends, once it does. That is 100 steps after a winner, or after a Yes to
    /// "Quit Level? Y/N", but only once no stream (the jingle or one started over it) is
    /// playing and "Play Again? Y/N" is not waiting for an answer. A level another player won
    /// is played again when the answer was Yes.
    fn level_over(&self, seat: &impl Seat) -> Option<End> {
        let script = self.world.script();
        let over = self.prompts.quitting() || script.ending().is_some_and(|ending| ending.over);
        if !over || seat.stream_playing() || !self.prompts.lets_end() {
            return None;
        }
        let winner = script.winner();
        let lost = winner.is_some_and(|winner| winner != LOCAL_PLAYER);
        Some(End {
            winner,
            replay: self.prompts.replays(lost),
        })
    }

    /// Whether the level has a winner.
    pub(super) fn has_winner(&self) -> bool {
        self.world.script().winner().is_some()
    }

    /// Where the sound is heard from, or `None` while the keyboard player has no flyer.
    fn listener(&self) -> Option<(Fixed, Fixed)> {
        let flyer = self.world.flyer(LOCAL_PLAYER)?;
        (!flyer.is_gone()).then(|| tt_render::listener(self.view.position(), self.world.map()))
    }

    /// Takes on what the run has kept from the levels before.
    pub(super) fn carry(&mut self, carried: Carried) {
        self.carried = carried;
    }

    /// What the run keeps from this level, with the level's builds added to the count of
    /// things built.
    pub(super) fn carried(&self) -> Carried {
        Carried {
            parts_built: self.carried.parts_built.wrapping_add(self.world.builds()),
            ..self.carried
        }
    }

    /// Puts `text` on the message ring.
    pub(super) fn say(&mut self, text: &str) {
        self.messages.put(&tt_formats::text::units(text));
    }
}
