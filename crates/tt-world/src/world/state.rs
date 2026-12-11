//! The two halves of a world's state: what a step reads and writes, and what belongs to the
//! local seat alone.

use std::hash::{Hash, Hasher};

use serde::{Deserialize, Serialize};
use tt_formats::era::EraSet;
use tt_formats::level::Entry;
use tt_map::Map;
use tt_random::Random;

use super::pointer::Pointer;
use super::score::{self, PopUp};
use super::{Crane, Driving, PLAYER_RECORDS, World, cheat, counted, group, name, pointed, radar, watch};
use crate::cheat_mode::CheatMode;
use crate::create::Setting;
use crate::effect::Effects;
use crate::hit::grid::Grid;
use crate::liquid::Liquids;
use crate::local::panel::{PanelCall, PanelState};
use crate::local::selection::Selection;
use crate::local::speech::Speech;
use crate::object::{Object, ObjectNumber};
use crate::order::Orders;
use crate::script::Script;
use crate::shake::Shakes;
use crate::shot::Stretch;
use crate::sound::Sound;
use crate::sprite::Sprite;

/// What a step reads and writes: the level's map, objects and effects, the orders, the random
/// source and every count the step keeps.
///
/// A save holds all of it but the values the level's set-up fixes, which a load keeps from
/// the world it loads into: the players' colours and eras, the game's setting and the white
/// sheep the loader made. Cheat mode is kept beside a save, and the flag of a shot's hit
/// being handed on is clear between steps.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Sim {
    pub(super) map: Map,
    pub(super) objects: Vec<Object>,
    pub(super) sprites: Vec<Sprite>,
    pub(super) effects: Effects,
    pub(super) liquids: Liquids,
    #[serde(skip)]
    pub(super) colour_numbers: Vec<u8>,
    #[serde(skip)]
    pub(super) player_eras: Vec<Option<EraSet>>,
    #[serde(skip)]
    pub(super) setting: Setting,
    pub(super) freed: Vec<ObjectNumber>,
    pub(super) cranes: Vec<Crane>,
    pub(super) orders: Orders,
    pub(super) driving: Driving,
    pub(super) grid: Grid,
    pub(super) random: Random,
    pub(super) lists: Vec<Vec<Entry>>,
    pub(super) free_numbers: Vec<ObjectNumber>,
    pub(super) live: Vec<ObjectNumber>,
    pub(super) last_numbers: Vec<ObjectNumber>,
    pub(super) score: u32,
    #[serde(skip)]
    pub(super) white_sheep_made: u8,
    pub(super) builds: u16,
    pub(super) shakes: Shakes,
    pub(super) script: Script,
    /// Each player's tanks, in the order their radars were fitted.
    pub(super) tank_lists: [Vec<ObjectNumber>; PLAYER_RECORDS],
    /// The step of the colour a turret's middle piece pulses through.
    pub(super) turret_pulse: u8,
    /// The counter whose sine the future flyer pitches by, which gains 341 a step after the
    /// objects move.
    pub(super) rock: u16,
    /// Whether the level is being played, which the first step makes it. It is clear while
    /// a level loads, so the tanks made then say nothing.
    pub(super) in_play: bool,
    pub(super) cheats: cheat::Cheats,
    #[serde(skip)]
    pub(super) cheat_mode: CheatMode,
    /// Whether the hit being handed on is from a shot of a tank of the player at the
    /// keyboard with cheat mode's Stronks on, which doubles it. It is set only while a
    /// shot's damage is handed on.
    #[serde(skip)]
    pub(super) keyboard_shot: bool,
    pub(super) counted: counted::Counted,
    pub(super) pulse_angle: u16,
    /// How many objects and effects the level has made, which orders their instances.
    pub(super) instances_made: u64,
}

impl Sim {
    /// The state for a save: all of it, with the values a load keeps from its own set-up
    /// left at their defaults.
    pub(super) fn for_save(&self) -> Self {
        Self {
            colour_numbers: Vec::new(),
            player_eras: Vec::new(),
            setting: Setting::default(),
            white_sheep_made: 0,
            cheat_mode: CheatMode::default(),
            keyboard_shot: false,
            ..self.clone()
        }
    }

    /// `saved` with the values the set-up fixes taken from this state, the one a level's
    /// set-up left, and cheat mode kept.
    pub(super) fn loaded(&mut self, saved: Self) -> Self {
        Self {
            colour_numbers: std::mem::take(&mut self.colour_numbers),
            player_eras: std::mem::take(&mut self.player_eras),
            setting: self.setting,
            white_sheep_made: self.white_sheep_made,
            cheat_mode: self.cheat_mode,
            keyboard_shot: false,
            ..saved
        }
    }
}

/// What belongs to the local seat: the pointer, the chosen tanks and their groups, the name
/// under the pointer, the panel's picture window and the radar's blinks, and what the step
/// lists for the drawing, the panel and the sound to take.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Local {
    pub(super) pop_ups: Vec<Option<PopUp>>,
    pub(super) sounds: Vec<Sound>,
    /// The calls to the panel since they were last taken.
    pub(super) panel_calls: Vec<PanelCall>,
    /// The watch's warnings since they were last taken.
    pub(super) warnings: Vec<watch::Warning>,
    pub(super) speech: Speech,
    /// The stretches of the bolts the projectiles made this step.
    pub(super) bolts: Vec<Stretch>,
    /// The effects of the pointer: its marker and the range ring.
    pub(super) pointer: Pointer,
    /// What the frames that show the name of the object under the pointer keep.
    pub(super) naming: name::Naming,
    /// The chosen tanks, which the level's set-up leaves empty.
    pub(super) selection: Selection,
    /// The keyboard player's chains of tanks by slot, each the tank filed last first.
    pub(super) groups: [Vec<ObjectNumber>; group::SLOTS],
    /// The object the panel's picture window shows and the one before it.
    pub(super) pointed: pointed::Pointed,
    /// The two blinks the radar map's plotters flip.
    pub(super) radar_blinks: radar::Blinks,
    /// What the panel is set to show, and the radar map's clock.
    pub(super) panel: PanelState,
    /// Whether the stock gauge is marked to draw.
    pub(super) stock_marked: bool,
    /// How many samples and how many spoken messages were listed when the last step
    /// ended, or when the level was made. The next step forgets those and keeps what the
    /// pointer and the key handler have started since, which the original plays as they
    /// are asked for.
    pub(super) heard: (usize, usize),
}

impl Default for Local {
    fn default() -> Self {
        Self {
            pop_ups: vec![None; score::POP_UPS],
            sounds: Vec::new(),
            panel_calls: Vec::new(),
            warnings: Vec::new(),
            speech: Speech::default(),
            bolts: Vec::new(),
            pointer: Pointer::default(),
            naming: name::Naming::default(),
            selection: Selection::default(),
            groups: Default::default(),
            pointed: pointed::Pointed::default(),
            radar_blinks: radar::Blinks::default(),
            panel: PanelState::default(),
            stock_marked: true,
            heard: (0, 0),
        }
    }
}

/// A world hashes the fields of its two halves in one fixed order, the seat's among the
/// simulation's.
impl Hash for World {
    #[expect(clippy::too_many_lines, reason = "one line for each field of the two halves")]
    fn hash<H: Hasher>(&self, state: &mut H) {
        let Self {
            sim:
                Sim {
                    map,
                    objects,
                    sprites,
                    effects,
                    liquids,
                    colour_numbers,
                    player_eras,
                    setting,
                    freed,
                    cranes,
                    orders,
                    driving,
                    grid,
                    random,
                    lists,
                    free_numbers,
                    live,
                    last_numbers,
                    score,
                    white_sheep_made,
                    builds,
                    shakes,
                    script,
                    tank_lists,
                    turret_pulse,
                    rock,
                    in_play,
                    cheats,
                    cheat_mode,
                    keyboard_shot,
                    counted,
                    pulse_angle,
                    instances_made,
                },
            local:
                Local {
                    pop_ups,
                    sounds,
                    panel_calls,
                    warnings,
                    speech,
                    bolts,
                    pointer,
                    naming,
                    selection,
                    groups,
                    pointed,
                    radar_blinks,
                    panel,
                    stock_marked,
                    heard,
                },
        } = self;
        map.hash(state);
        objects.hash(state);
        sprites.hash(state);
        effects.hash(state);
        liquids.hash(state);
        colour_numbers.hash(state);
        player_eras.hash(state);
        setting.hash(state);
        freed.hash(state);
        cranes.hash(state);
        orders.hash(state);
        driving.hash(state);
        grid.hash(state);
        random.hash(state);
        lists.hash(state);
        free_numbers.hash(state);
        live.hash(state);
        last_numbers.hash(state);
        score.hash(state);
        white_sheep_made.hash(state);
        builds.hash(state);
        pop_ups.hash(state);
        shakes.hash(state);
        sounds.hash(state);
        panel_calls.hash(state);
        warnings.hash(state);
        speech.hash(state);
        script.hash(state);
        tank_lists.hash(state);
        turret_pulse.hash(state);
        rock.hash(state);
        in_play.hash(state);
        cheats.hash(state);
        cheat_mode.hash(state);
        keyboard_shot.hash(state);
        counted.hash(state);
        pulse_angle.hash(state);
        bolts.hash(state);
        instances_made.hash(state);
        pointer.hash(state);
        naming.hash(state);
        selection.hash(state);
        groups.hash(state);
        pointed.hash(state);
        radar_blinks.hash(state);
        heard.hash(state);
        panel.hash(state);
        stock_marked.hash(state);
    }
}
