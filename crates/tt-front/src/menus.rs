//! The screens: entering and leaving one, each screen's set-up, the actions by type and
//! id, and what follows a level.

use tt_formats::frontend::{Item, ItemKind};
use tt_formats::sound::MenuMusic;

use crate::id;
use crate::items::unknown_kind;
use crate::picture::{self, era, level, toggle};
use crate::sliders::{Slider, SliderPart};
use crate::strings::{ARE_YOU_SURE, EXIT_GAME, SAVE_GAME};
use crate::{
    ANIMATION_PERIOD, Asking, CYCLE_PERIOD, FrontEnd, LevelEnd, Live, Mode, Request, Screen, Timer, draw,
};

/// The won bit of the first icon on training's or the time trial's map, and how many bits
/// lower each next icon's is.
const TOP_LEVEL_BIT: i32 = 28;
const BITS_PER_LEVEL: i32 = 4;

/// The mode of an era icon of the campaign menu.
fn era_mode(icon: u16) -> Option<Mode> {
    Some(match icon {
        id::ERA_ICON_TIME_TRIAL => Mode::TimeTrial,
        id::ERA_ICON_TRAINING => Mode::Training,
        era if id::ERA_ICONS.contains(&era) => Mode::from_raw(u8::try_from(era - id::ERA_ICON_FIRST).ok()?)?,
        _ => return None,
    })
}

/// The level of a level icon.
fn icon_level(icon: u16) -> Option<u8> {
    let levels = [id::TRAINING_LEVELS, id::TIME_TRIAL_LEVELS]
        .into_iter()
        .chain(id::ERA_LEVELS)
        .find(|levels| levels.contains(&icon))?;
    u8::try_from(icon - levels.start()).ok()
}

/// An item as a screen is entered, showing [`picture::FIRST`].
fn live<'a>(item: &Item<'a>) -> Live<'a> {
    Live {
        kind: item.kind,
        id: item.id,
        place: item.place,
        frames: item.frames,
        pictures: item.pictures.clone(),
        cut: Vec::new(),
        shown: picture::FIRST,
        text: Vec::new(),
    }
}

impl FrontEnd<'_> {
    /// Enters `screen`: its items loaded showing [`picture::FIRST`], nothing hovered, the
    /// screen drawn and the animation timer started. A screen the pack has no data for has no
    /// items and draws nothing, except the game options screen, which is built from other
    /// screens' pieces. Items of an unknown kind are warned of, and the warnings of the screen
    /// before are forgotten.
    fn enter(&mut self, screen: Screen) {
        tt_formats::report::forget(tt_formats::report::Scope::Screen);
        self.screen = screen;
        self.hovered = None;
        self.just_loaded = true;
        self.loads = self.loads.wrapping_add(1);
        let data = self.assets.screens.get(screen.index()).and_then(Option::as_ref);
        if screen == Screen::GameOptions {
            self.enter_options();
        } else if let Some(data) = data {
            self.items = data.front.iter().chain(&data.back).map(live).collect();
            self.front = data.front.len();
            self.compose();
        }
        for (index, item) in self
            .items
            .iter()
            .enumerate()
            .filter(|(_, item)| unknown_kind(item.kind))
        {
            tt_formats::unknown_id!(
                tt_formats::report::Scope::Screen,
                wanted "front end item kind",
                item.kind.raw(),
                key = index,
                why = "on the screen",
                screen = ?screen,
                item = index,
                item_id = item.id,
                place = ?item.place,
                frames = item.frames
            );
        }
        self.animation_timer = Timer::new(ANIMATION_PERIOD, self.now);
        self.animation_ticks = 0;
    }

    /// Draws the screen. Each item's current picture goes into a copy of the `PANL`
    /// background, the back list first, colour 0 left out. Then come the screen's extras: the
    /// slots' names on the load and save screens, the high score table, and the toggle's tough
    /// picture on the main menu in a tough game. The `PANL` picture then goes onto the drawing
    /// surface, colour 0 left out, so it covers the extras' text wherever it is not 0.
    ///
    /// The game options screen's background is built from the sound options screen's, and its
    /// boxes and sliders are drawn again after it.
    pub(crate) fn compose(&mut self) {
        let (mut panl, place) = if self.screen == Screen::GameOptions {
            let full = tt_formats::panel::Place {
                x: 0,
                y: 0,
                w: 640,
                h: 480,
            };
            (self.options_background(), full)
        } else {
            let Some(data) = self
                .assets
                .screens
                .get(self.screen.index())
                .and_then(Option::as_ref)
            else {
                return;
            };
            (data.background.pixels.to_vec(), data.background.place)
        };
        let size = (usize::from(place.w), usize::from(place.h));
        if panl.len() != size.0 * size.1 {
            return;
        }
        let corner = (i32::from(place.x), i32::from(place.y));
        let order: Vec<usize> = (self.front..self.items.len()).chain(0..self.front).collect();
        for index in order {
            self.put_in_panl(&mut panl, size, corner, index);
        }
        match self.screen {
            Screen::Load | Screen::Save => self.show_slot_names(),
            Screen::HighScores => self.draw_scores(),
            Screen::MainMenu if self.tough => {
                if let Some(index) = self.find(id::MAIN_DIFFICULTY) {
                    self.items[index].shown = toggle::TOUGH;
                    self.put_in_panl(&mut panl, size, corner, index);
                }
            }
            _ => {}
        }
        let at = (corner.0 + draw::ORIGIN.0, corner.1 + draw::ORIGIN.1);
        draw::copy_onto(&mut self.surface, draw::SURFACE, at, size, &panl, true);
        let whole = draw::save_from(
            &self.surface,
            draw::SURFACE,
            draw::ORIGIN,
            (crate::WIDTH, crate::HEIGHT),
        );
        self.picture = whole;
        if self.screen == Screen::GameOptions {
            self.write_boxes();
            self.draw_sliders();
        }
    }

    /// Puts item `index`'s current picture into the `PANL` picture, of `size` with
    /// its top left corner at `corner`, with colour 0 left out and the pixels
    /// its cut names.
    fn put_in_panl(&self, panl: &mut [u8], size: (usize, usize), corner: (i32, i32), index: usize) {
        let item = &self.items[index];
        if let Some(pixels) = item.picture(item.shown) {
            let at = (
                i32::from(item.place.x) - corner.0,
                i32::from(item.place.y) - corner.1,
            );
            let item_size = (usize::from(item.place.w), usize::from(item.place.h));
            draw::copy_cut_onto(panl, size, at, item_size, pixels, (true, item.cut(item.shown)));
        }
    }

    /// Leaves the screen: every item freed and nothing hovered.
    fn leave(&mut self) {
        self.items.clear();
        self.front = 0;
        self.hovered = None;
        self.key_pointer = None;
    }

    /// A change of screen: leave, enter `screen`. The palette's blackout and restore
    /// around it are instant.
    pub(crate) fn change_screen(&mut self, screen: Screen) {
        self.leave();
        self.enter(screen);
    }

    /// The item with `id`, if the screen has one.
    pub(crate) fn find(&self, id: u16) -> Option<usize> {
        self.items.iter().position(|item| item.id == id)
    }

    fn show_id(&mut self, id: u16, picture: usize) {
        if let Some(index) = self.find(id) {
            self.set_shown(index, picture);
        }
    }

    /// What item `index` does when the left button is released on it, by its kind and id. The
    /// toggle switches between a standard and a tough game, and a game options box steps on
    /// round its values.
    pub(crate) fn act(&mut self, index: usize) {
        let (kind, id) = (self.items[index].kind, self.items[index].id);
        match kind {
            ItemKind::Button => {
                if !self.press_button(id) {
                    self.warn_of_item(index, "front end button", id, "released");
                }
            }
            ItemKind::Toggle if id == id::MAIN_DIFFICULTY => self.tough = !self.tough,
            ItemKind::Toggle => self.warn_of_item(index, "front end toggle", id, "released"),
            ItemKind::LevelIcon => {
                if icon_level(id).is_none() {
                    self.warn_of_item(index, "front end level icon", id, "released");
                }
                self.choose_level(id);
            }
            ItemKind::LoadSlot => self.load(index),
            ItemKind::SaveSlot => self.start_save(index),
            ItemKind::EraIcon => {
                if era_mode(id).is_none() {
                    self.warn_of_item(index, "front end era icon", id, "released");
                }
                self.choose_era(id);
            }
            ItemKind::Choice => self.step_box(index, 1, true),
            ItemKind::SliderUp | ItemKind::SliderDown | ItemKind::SliderTrack => match Slider::of(id) {
                Some((slider, SliderPart::Up)) if kind == ItemKind::SliderUp => self.slider_up(slider),
                Some((slider, SliderPart::Down)) if kind == ItemKind::SliderDown => self.slider_down(slider),
                Some((slider, SliderPart::Track)) if kind == ItemKind::SliderTrack => {
                    self.slider_click(slider);
                }
                _ => self.warn_of_item(index, "front end slider", id, "released"),
            },
            kind if unknown_kind(kind) => {
                self.warn_of_item(index, "front end item kind", u16::from(kind.raw()), "released");
            }
            _ => {}
        }
    }

    /// While the left button stays held after a press on a slider's knob, the knob is dragged.
    pub(crate) fn drag(&mut self, index: usize) {
        if let Some((slider, SliderPart::Knob)) = Slider::of(self.items[index].id) {
            self.slider_drag(slider);
        }
    }

    /// What item `index` does when the right button is released on it: an era's or the time
    /// trial's level icon shows the level's high score table, and a game options box steps
    /// back round its values.
    pub(crate) fn right_click(&mut self, index: usize) {
        let item = &self.items[index];
        if item.kind == ItemKind::Choice {
            self.step_box(index, -1, true);
            return;
        }
        if item.kind != ItemKind::LevelIcon || self.screen == Mode::Training.map_screen() {
            return;
        }
        if let Some(level) = icon_level(item.id) {
            self.level = level;
            self.view_only = true;
            self.show_high_scores();
        }
    }

    /// What `button` does, and whether it does anything. Training's exit opens the campaign
    /// menu, as the main menu's campaign button does, and the score sheet's exit shows the high
    /// scores. The main menu's options button opens the game options in place of the sound
    /// options screen, and the game options' exit is the sound options screen's.
    fn press_button(&mut self, button: u16) -> bool {
        match button {
            id::MAIN_CAMPAIGN | id::TRAINING_EXIT => self.campaign_menu(),
            id::MAIN_OPTIONS => self.change_screen(Screen::GameOptions),
            id::SOUND_OPTIONS_EXIT => self.leave_options(),
            id::MAIN_CREDITS => self.show_credits(),
            id::MAIN_QUIT => self.ask_to_quit(),
            id::CAMPAIGN_LOAD => self.slots(Screen::Load, Screen::CampaignMenu),
            id::CAMPAIGN_SAVE => self.slots(Screen::Save, Screen::CampaignMenu),
            id::CAMPAIGN_EXIT => self.change_screen(Screen::MainMenu),
            id::CREDITS_EXIT => {
                self.stop_credits();
                self.change_screen(Screen::MainMenu);
            }
            id::CAMPAIGN_PLAY => self.open_chosen_map(),
            map if id::is_map_exit(map) => {
                self.requests.push(Request::Music(MenuMusic::Menus));
                self.campaign_menu();
            }
            map if id::is_map_save(map) => self.slots(Screen::Save, self.screen),
            map if id::is_map_load(map) => self.slots(Screen::Load, self.screen),
            id::LOAD_EXIT | id::SAVE_EXIT => self.back_from_slots(),
            id::HIGH_SCORES_EXIT => self.leave_high_scores(),
            id::SHEET_EXIT => self.show_high_scores(),
            _ => return false,
        }
        true
    }

    /// Opens the campaign menu. Training and the stone age are always open, every era up to
    /// the latest reached is open, the rest are locked, and the latest becomes the mode.
    fn campaign_menu(&mut self) {
        self.change_screen(Screen::CampaignMenu);
        for era in 1..4 {
            self.show_id(id::ERA_ICON_FIRST + era, era::LOCKED);
        }
        self.show_id(id::ERA_ICON_TRAINING, era::OPEN);
        self.show_id(id::ERA_ICON_FIRST, era::OPEN);
        let latest = self.progress.latest_era();
        for era in 0..=latest {
            self.show_id(id::ERA_ICON_FIRST + u16::from(era), era::OPEN);
        }
        self.mode = Mode::from_raw(latest).unwrap_or(Mode::StoneAge);
    }

    /// Chooses the era and opens its map, but only when the button's release armed it.
    fn choose_era(&mut self, id: u16) {
        if !std::mem::take(&mut self.era_armed) {
            return;
        }
        if let Some(mode) = era_mode(id) {
            self.mode = mode;
            self.open_chosen_map();
        }
    }

    /// Opens the mode's map from the campaign menu, with the era's music for the four eras.
    fn open_chosen_map(&mut self) {
        if let Some(era) = self.mode.era() {
            self.requests.push(Request::Music(MenuMusic::Era(era)));
        }
        self.open_map();
    }

    /// Opens the mode's map and sets each level icon's picture. An era's icons run from level
    /// 5 down: a level past the progress is locked, the rest are open, and the current one
    /// shows [`level::UNWON`]. Training and the time trial keep a won bit for each level, from
    /// [`TOP_LEVEL_BIT`] down, and show [`level::OPEN`] when it is set and [`level::UNWON`]
    /// when it is clear.
    pub(crate) fn open_map(&mut self) {
        self.change_screen(self.mode.map_screen());
        let icons: Vec<usize> = (0..self.front)
            .filter(|index| self.items[*index].kind == ItemKind::LevelIcon)
            .collect();
        let progress = self.progress.of(self.mode);
        for (count, index) in (0_i32..).zip(icons) {
            if self.mode.is_campaign() {
                let level = 5 - i64::from(count);
                if level > i64::from(progress) {
                    self.set_shown(index, level::LOCKED);
                } else {
                    self.set_shown(index, level::OPEN);
                    if level == i64::from(progress) {
                        self.set_shown(index, level::UNWON);
                    }
                }
            } else {
                let bit = TOP_LEVEL_BIT - BITS_PER_LEVEL * count;
                let won = u32::try_from(bit)
                    .ok()
                    .and_then(|bit| progress.checked_shr(bit))
                    .is_some_and(|value| value & 1 == 1);
                self.set_shown(index, if won { level::OPEN } else { level::UNWON });
            }
        }
    }

    /// Chooses a level icon's level, and starts it and leaves the screen when the progress
    /// allows it.
    fn choose_level(&mut self, id: u16) {
        let Some(level) = icon_level(id) else {
            return;
        };
        self.level = level;
        if self.progress.allows(self.mode, level) {
            self.start = true;
            self.leave();
        }
    }

    /// The load or save screen with its slots' names read and drawn again, coming back to
    /// `back`.
    pub(crate) fn slots(&mut self, screen: Screen, back: Screen) {
        self.return_screen = back;
        self.change_screen(screen);
        self.show_slot_names();
    }

    /// The slots' exit: back to the campaign menu or to the map.
    fn back_from_slots(&mut self) {
        if self.return_screen == Screen::CampaignMenu {
            self.campaign_menu();
        } else {
            self.open_map();
        }
    }

    /// Opens the high score screen: the table drawn, the result tried against it, then the
    /// palette cycling started, which waits for the name when the result takes a row.
    pub(crate) fn show_high_scores(&mut self) {
        self.change_screen(Screen::HighScores);
        self.draw_scores();
        if self.enter_result() {
            return;
        }
        self.start_cycling();
    }

    /// Starts the palette cycling timer.
    pub(crate) fn start_cycling(&mut self) {
        self.cycle_timer = Some(Timer::new(CYCLE_PERIOD, self.now));
        self.cycle_ticks = 0;
    }

    /// The high score screen's exit: the timer stopped, the progress advanced unless the table
    /// was only viewed, then the map.
    fn leave_high_scores(&mut self) {
        self.cycle_timer = None;
        if !self.view_only {
            self.progress.advance(self.mode, self.level);
        }
        self.open_map();
    }

    /// "ARE YOU SURE? Y/N" in the status bar, which the next passes wait on.
    pub(crate) fn ask_to_quit(&mut self) {
        self.asking = Some(Asking::Quit);
        self.write_string(ARE_YOU_SURE);
    }

    /// One round of the question with `key`. The yes or the no key ends it and puts "SAVE GAME"
    /// or "EXIT GAME" back in the status bar, and a yes to quitting quits.
    pub(crate) fn ask(&mut self, asking: Asking, key: Option<u16>) {
        let yes = key == Some(self.yes);
        if !yes && key != Some(crate::key::NO) {
            return;
        }
        self.asking = None;
        self.write_string(if self.screen == Screen::Save {
            SAVE_GAME
        } else {
            EXIT_GAME
        });
        match asking {
            Asking::Quit => self.quit |= yes,
            Asking::Overwrite { item, slot } => self.answer_overwrite(item, slot, yes),
        }
    }

    /// Back to the menus after a level, at `now` milliseconds. On a win the era's movie plays
    /// when one is due, then by mode comes the high score table (the time trial, whose result
    /// it enters), training's next map or the score sheet. After a loss or a quit, the mode's
    /// map comes back as it was. A level that ended in cheat mode, won or not, leaves the game
    /// one that has cheated.
    pub fn after_level(&mut self, end: LevelEnd, now: u64) {
        self.now = now;
        self.start = false;
        self.init();
        if end.era_movie.is_some() {
            self.era_movie = end.era_movie;
        }
        self.won = end.won;
        self.cheated |= end.cheated;
        self.result = (end.score, crate::scores::Time::of_clock(end.clock));
        if !end.won {
            self.open_map();
            return;
        }
        if let Some(movie) = self.era_movie.take() {
            self.requests.push(Request::Movie(movie));
        }
        match self.mode {
            Mode::TimeTrial => {
                self.enter_score = true;
                self.show_high_scores();
            }
            Mode::Training => {
                self.progress.advance(Mode::Training, self.level);
                self.open_map();
            }
            _ => self.start_score_sheet(end.tally),
        }
    }
}
