//! The quicksave: one file beside `opentank.toml` with the state of a level in play, which F5
//! writes and F8 loads back into the same level. The original has no saving in a level.
//!
//! The file is a save in the envelope all of opentank's saves share, kind `OTQS`, compressed.
//! Its own header is one byte, the level's place in the pack (0 to 39). Format 5 adds the
//! panel's state after cheat mode. A format 4 file loads with the panel as it saved it and the
//! radar map's clock as the level's set-up leaves it. A format 3 file, from before cheat mode,
//! loads the same way with cheat mode off. Any other format is refused once its header is
//! read.

#[cfg(test)]
mod tests;

use std::fmt;
use std::io;
use std::path::{Path, PathBuf};

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use tt_formats::envelope::{self, Kind, Opened, Unsealable};
use tt_world::cheat_mode::CheatMode;
use tt_world::local::input::Edges;
use tt_world::local::panel::{Group, PanelState};
use tt_world::local::steer::Steering;
use tt_world::magnet::Button;
use tt_world::{Saved, Setting};

use super::Loop;
use super::game::{Game, Seat};
use super::input::Keys;
use super::pause::Pause;
use super::prompts::Prompts;
use super::view::{Sway, View};

/// The quicksave's kind of save. A change to [`State`] bumps the format, and an older
/// format stays readable only while [`decode`] has a case for it.
const QUICKSAVE: Kind<1> = Kind {
    magic: *b"OTQS",
    format: 5,
    oldest: BEFORE_CHEATS,
    compressed: true,
};

/// The format of a quicksave from before cheat mode, which holds a [`StateBeforeCheats`].
const BEFORE_CHEATS: u16 = 3;

/// The format of a quicksave from before the panel's state, which holds a
/// [`StateBeforePanel`].
const BEFORE_PANEL: u16 = 4;

/// What F5 says once the quicksave is written.
const SAVED: &str = "Quicksaved!";

/// What F5 says when the file cannot be written.
const NOT_SAVED: &str = "Can't save!";

/// What a level says once the quicksave is loaded into it.
pub(super) const LOADED: &str = "Quickloaded!";

/// The quicksave of a level: the file and the level's place in the pack.
#[derive(Debug, Clone)]
pub(super) struct Slot {
    pub(super) path: PathBuf,
    pub(super) level: u8,
}

/// What F5 or F8 asked for, done at the end of the pass.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Due {
    Save,
    Load,
}

/// What a quicksave holds: the world's play values, the loop's, cheat mode, and what the
/// panel is set to show with the radar map's clock.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(super) struct State {
    world: Saved,
    play: Play,
    cheat_mode: CheatMode,
    panel: PanelState,
}

/// What a quicksave of format 4 holds: the loop's values with the panel's view after them,
/// and no clock.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct StateBeforePanel {
    world: Saved,
    play: PlayBeforePanel,
    cheat_mode: CheatMode,
}

/// What a quicksave of format 3 holds: format 4's state without cheat mode.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct StateBeforeCheats {
    world: Saved,
    play: PlayBeforePanel,
}

/// The loop's values of formats 3 and 4: whether the panel is shown, the group it shows and
/// the view of its lower part after the rest.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct PlayBeforePanel {
    play: Play,
    panel_shown: bool,
    panel_group: Group,
    panel_machine: bool,
}

impl From<StateBeforePanel> for State {
    fn from(
        StateBeforePanel {
            world,
            play,
            cheat_mode,
        }: StateBeforePanel,
    ) -> Self {
        let panel = PanelState {
            shown: play.panel_shown,
            group: play.panel_group,
            machine: play.panel_machine,
            ..PanelState::default()
        };
        Self {
            world,
            play: play.play,
            cheat_mode,
            panel,
        }
    }
}

impl From<StateBeforeCheats> for State {
    fn from(StateBeforeCheats { world, play }: StateBeforeCheats) -> Self {
        StateBeforePanel {
            world,
            play,
            cheat_mode: CheatMode::default(),
        }
        .into()
    }
}

impl State {
    /// The game's setting the level was played in, which its set-up is made with again.
    pub(super) fn setting(&self) -> Setting {
        self.play.setting
    }
}

/// What the loop keeps between steps and the run carries between levels: the steering, the
/// direction the last key code added, the step before's buttons for the magnet and the edges,
/// the view and its target, the shake's side, the mouse's mode, the pause, the prompts, the
/// things built in earlier levels (the level's own are in the world) and the setting.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct Play {
    setting: Setting,
    view: View,
    sway: Sway,
    cursor_mode: bool,
    parts_built: u16,
    added: Keys,
    steering: Steering,
    button: Button,
    edges: Edges,
    pause: Pause,
    prompts: Prompts,
}

/// Why a quicksave is not loaded.
#[derive(Debug)]
pub(super) enum Refused {
    /// There is no file.
    Missing,
    /// The file cannot be read.
    Unreadable(io::Error),
    /// The file was saved on another level, at this place in the pack.
    Level(u8),
    /// The file does not open as a quicksave of this build's format, or its state does not
    /// decode.
    Save(envelope::Refused),
}

impl Refused {
    /// What the level says on screen.
    pub(super) fn text(&self) -> &'static str {
        match self {
            Self::Missing => "Can't load, no quicksave!",
            Self::Level(_) => "Can't load, Wrong level!",
            Self::Save(envelope::Refused::Format { .. }) => "Can't load, wrong version!",
            Self::Unreadable(_) | Self::Save(_) => "Can't load, bad quicksave!",
        }
    }
}

impl fmt::Display for Refused {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Missing => write!(formatter, "there is no quicksave"),
            Self::Unreadable(error) => write!(formatter, "the quicksave cannot be read: {error}"),
            Self::Level(level) => write!(formatter, "the quicksave is of level {level}"),
            Self::Save(refused) => write!(formatter, "{refused}"),
        }
    }
}

/// The bytes of a quicksave of `state` on the level at place `level` in the pack.
///
/// # Errors
///
/// When the state does not encode.
pub(super) fn encode(level: u8, state: &impl Serialize) -> Result<Vec<u8>, Unsealable> {
    QUICKSAVE.seal([level], state)
}

/// Quicksave `bytes` opened, which has to be of a format this build reads and of the level
/// at place `level` in the pack.
///
/// # Errors
///
/// [`Refused`] for bytes of no quicksave, of a format's version this build does not read, or
/// of another level.
fn open(bytes: &[u8], level: u8) -> Result<Opened<1>, Refused> {
    let opened = QUICKSAVE.open(bytes).map_err(Refused::Save)?;
    tracing::info!(
        "the quicksave was written by opentank {} in format {}",
        opened.engine,
        opened.format
    );
    let [saved_on] = opened.header;
    if saved_on != level {
        return Err(Refused::Level(saved_on));
    }
    Ok(opened)
}

/// The state of quicksave `bytes`, which has to be of the level at place `level` in the
/// pack. A quicksave of format 4 gives its state with the radar map's clock as the level's
/// set-up leaves it, and one of format 3 the same with cheat mode off.
///
/// # Errors
///
/// [`Refused`] as [`open`] gives it, and for a state that does not decode.
pub(super) fn decode(bytes: &[u8], level: u8) -> Result<State, Refused> {
    decode_any::<State, StateBeforePanel, StateBeforeCheats>(bytes, level)
}

/// The value of quicksave `bytes` of the level at place `level`: a `T`, or a `Four` made one
/// for a quicksave of format 4 and a `Three` for one of format 3.
fn decode_any<T, Four, Three>(bytes: &[u8], level: u8) -> Result<T, Refused>
where
    T: DeserializeOwned,
    Four: DeserializeOwned + Into<T>,
    Three: DeserializeOwned + Into<T>,
{
    let opened = open(bytes, level)?;
    let value = match opened.format {
        BEFORE_CHEATS => opened.decode::<Three>().map(Into::into),
        BEFORE_PANEL => opened.decode::<Four>().map(Into::into),
        _ => opened.decode(),
    };
    value.map_err(Refused::Save)
}

/// Writes quicksave `bytes` to `path`, through a file beside it that then takes its place,
/// so a write that fails leaves the quicksave before it whole.
///
/// # Errors
///
/// When the file cannot be written.
pub(super) fn write(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let part = path.with_extension("part");
    std::fs::write(&part, bytes)?;
    std::fs::rename(&part, path)
}

/// The state of the quicksave at `path`, which has to be of the level at place `level` in
/// the pack.
///
/// # Errors
///
/// [`Refused`] for a missing file and as [`decode`] gives it.
pub(super) fn read(path: &Path, level: u8) -> Result<State, Refused> {
    let bytes = std::fs::read(path).map_err(|error| match error.kind() {
        io::ErrorKind::NotFound => Refused::Missing,
        _ => Refused::Unreadable(error),
    })?;
    decode(&bytes, level)
}

impl Loop<'_> {
    /// Does what F5 or F8 asked for, once the pass's steps have run and its frame is drawn, so
    /// a save holds the state between two passes. A save replaces the quicksave, whatever
    /// level it was of. A refused load says why on screen and changes nothing. A good load
    /// ends the loop, leaving the state for the level to be set up again with.
    pub(super) fn end_pass(&mut self) {
        let Some(due) = self.game.due.take() else {
            return;
        };
        let Some(slot) = self.slot.clone() else {
            return;
        };
        match due {
            Due::Save => {
                let written = encode(slot.level, &self.game.save())
                    .map_err(|error| error.to_string())
                    .and_then(|bytes| write(&slot.path, &bytes).map_err(|error| error.to_string()));
                match written {
                    Ok(()) => {
                        tracing::info!(path = %slot.path.display(), "quicksave written");
                        self.game.say(SAVED);
                    }
                    Err(error) => {
                        tracing::warn!("the quicksave is not written: {error}");
                        self.game.say(NOT_SAVED);
                    }
                }
            }
            Due::Load => match read(&slot.path, slot.level) {
                Ok(state) => self.loading = Some(Box::new(state)),
                Err(refused) => {
                    tracing::warn!("the quicksave is not loaded: {refused}");
                    self.game.say(refused.text());
                }
            },
        }
    }

    /// Puts `state` over a loop just made of the level's set-up ([`Game::load`]).
    pub(super) fn restore(&mut self, state: State) {
        let (game, mut seat) = self.split();
        game.load(state, &mut seat);
    }
}

impl Game<'_> {
    /// The state a quicksave holds of the game and its world.
    pub(super) fn save(&self) -> State {
        let carried = self.carried;
        State {
            world: self.world.save(),
            play: Play {
                setting: carried.setting,
                view: self.view,
                sway: carried.sway,
                cursor_mode: carried.cursor_mode,
                parts_built: carried.parts_built,
                added: self.added,
                steering: self.steering,
                button: self.button,
                edges: self.edges,
                pause: self.pause,
                prompts: self.prompts,
            },
            cheat_mode: *self.world.cheat_mode(),
            panel: self.world.panel(),
        }
    }

    /// Puts `state` over a game just made of the level's set-up, which has not observed a
    /// frame. The panel is drawn whole from the loaded world ([`Seat::show_loaded`]), showing
    /// what it showed at the save, radar clock included. The world's own whole-screen redraw
    /// is skipped because it steps the liquids' animation, so the level plays on exactly as it
    /// did after the save. Cheat mode is as saved, or on when the run turns it on in every
    /// level it starts.
    pub(super) fn load(&mut self, state: State, seat: &mut impl Seat) {
        let State {
            world,
            play,
            cheat_mode,
            panel,
        } = state;
        let Play {
            setting,
            view,
            sway,
            cursor_mode,
            parts_built,
            added,
            steering,
            button,
            edges,
            pause,
            prompts,
        } = play;
        self.world.load(world);
        self.world.set_cheat_mode(cheat_mode);
        if self.carried.cheats {
            self.world.turn_on_cheats();
        }
        self.carried.sway = sway;
        self.carried.cursor_mode = cursor_mode;
        self.carried.parts_built = parts_built;
        self.carried.setting = setting;
        self.view = view;
        self.added = added;
        self.steering = steering;
        self.button = button;
        self.edges = edges;
        self.pause = pause;
        self.prompts = prompts;
        self.world.set_panel(panel);
        seat.show_loaded(&self.world);
        self.whole_screen = false;
        self.say(LOADED);
    }
}
