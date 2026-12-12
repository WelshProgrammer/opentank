//! The front end: the menus a game starts in, from which a level is chosen and to which the
//! game comes back after one.
//!
//! [`FrontEnd::pass`] runs one 20 ms pass of the original's loop on a 640 by 480 picture of
//! palette indices, from the pointer, the mouse's buttons and a key, and says whether to stay,
//! start a level or quit. What it asks to be played, sounds, music and movies, it lists for
//! its caller. Nothing here touches a window or a sound card.

mod assets;
mod campaign;
mod credits;
mod draw;
mod font;
pub mod id;
mod items;
mod kept;
mod key;
mod menus;
mod movie;
mod name;
mod options;
mod picture;
mod progress;
mod saves;
mod scores;
mod screen;
mod sheet;
mod sliders;
mod storage;
mod strings;
mod typing;

pub use assets::{Assets, Error};
pub use movie::Movie;
pub use options::Choice;
pub use progress::{Mode, Progress};
pub use screen::Screen;
pub use sheet::Tally;
pub use storage::Storage;

use tt_formats::frontend::ItemKind;
use tt_formats::kali::Language;
use tt_formats::panel::Place;
use tt_formats::sound::{FrontSound, MenuMusic};

#[cfg(test)]
mod tests;

/// The width of the picture.
pub const WIDTH: usize = 640;
/// The height of the picture.
pub const HEIGHT: usize = 480;

/// The edge of a cursor frame, the frames in the sheet and where the frame is held when it
/// would cross the right or the bottom edge.
const CURSOR_SIZE: usize = 36;
const CURSOR_FRAMES: usize = 10;
const CURSOR_LIMIT: (i32, i32) = (604, 444);

/// The timers' periods in milliseconds, and the ticks of each a step waits for: the
/// cursor's, the animations' and the palette cycling's.
const CURSOR_PERIOD: u64 = 25;
const CURSOR_TICKS: u64 = 3;
const ANIMATION_PERIOD: u64 = 75;
const CYCLE_PERIOD: u64 = 75;
const CYCLE_TICKS: u64 = 2;

/// The colours the high score screen cycles.
const CYCLED: std::ops::RangeInclusive<usize> = 227..=231;

/// Where the pointer goes as the menus start: the middle of the picture.
const MIDDLE: (i32, i32) = (320, 240);

bitflags::bitflags! {
    /// The button flags of a pass: each button held, and changed since the pass before.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
    struct Buttons: u8 {
        const LEFT_HELD = 2;
        const RIGHT_HELD = 4;
        const LEFT_CHANGED = 32;
        const RIGHT_CHANGED = 64;
    }
}

impl Buttons {
    /// The left button's two flags.
    const LEFT: Self = Self::LEFT_HELD.union(Self::LEFT_CHANGED);
    /// The right button's two flags.
    const RIGHT: Self = Self::RIGHT_HELD.union(Self::RIGHT_CHANGED);

    /// The left button went down since the pass before.
    fn left_pressed(self) -> bool {
        self.contains(Self::LEFT)
    }

    /// The left button came up since the pass before.
    fn left_released(self) -> bool {
        self.intersection(Self::LEFT) == Self::LEFT_CHANGED
    }

    /// The left button is held, as it was the pass before.
    fn left_dragging(self) -> bool {
        self.intersection(Self::LEFT) == Self::LEFT_HELD
    }

    /// The right button came up since the pass before.
    fn right_released(self) -> bool {
        self.intersection(Self::RIGHT) == Self::RIGHT_CHANGED
    }
}

/// The yes key's code by `DLANG`: 21 (Y), but 24 (O) for French and 36 (J) for German.
fn yes_code(language: Language) -> u16 {
    match language {
        Language::French => 24,
        Language::German => 36,
        Language::English | Language::UsEnglish => 21,
    }
}

/// What the front end takes from the settings, which the original reads from `TANK.INI`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Config {
    /// `DLANG`, which picks the yes key.
    pub language: Language,
    /// `AUDIOVOL`, 0 to 100.
    pub music_volume: u8,
    /// `FXVOL`, 0 to 100.
    pub effects_volume: u8,
    /// `CD`: the music is switched on.
    pub music: bool,
    /// `SFX`: the effects are switched on.
    pub effects: bool,
}

/// What a pass reads: where the pointer is on the picture and whether each button is held
/// (the F and G keys hold them as well).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Input {
    /// The pointer, in pixels of the picture.
    pub pointer: (i32, i32),
    /// The left button.
    pub left: bool,
    /// The right button.
    pub right: bool,
}

/// What the front end asks its caller to play.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Request {
    /// A front end sound.
    Sound(FrontSound),
    /// A front end sound unless the front end channel is playing.
    SoundUnlessPlaying(FrontSound),
    /// Front end music.
    Music(MenuMusic),
    /// Movie number n, which [`Movie::try_from`] names when the game has it. A number it does
    /// not name plays nothing.
    Movie(u8),
    /// The music volume becomes v, 0 to 100.
    MusicVolume(u8),
    /// The effects volume becomes v, 0 to 100.
    EffectsVolume(u8),
    /// The music is switched on or off, from the game options.
    MusicOn(bool),
    /// The effects are switched on or off, from the game options.
    EffectsOn(bool),
    /// Choice `choice` of those given to [`FrontEnd::set_choices`] takes value `value`.
    Choose {
        /// The choice's number.
        choice: usize,
        /// The value's number among the choice's values.
        value: usize,
    },
    /// The game options were left: the settings are written as a quit writes them.
    WriteSettings,
    /// The key ring is emptied.
    EmptyKeyRing,
    /// The system's cursor goes back to this point of the picture, where it was when a name
    /// began to be typed. The original's cursor stays put while a name is typed.
    WarpPointer(i32, i32),
}

/// What follows a pass.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Outcome {
    /// The front end goes on.
    Stay,
    /// Level `level` of `mode` starts.
    Start {
        /// The mode.
        mode: Mode,
        /// The level within the mode.
        level: u8,
    },
    /// The game quits.
    Quit,
    /// The game options, opened on their own with [`FrontEnd::options`], were left.
    Close,
}

/// How a level ended, for [`FrontEnd::after_level`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct LevelEnd {
    /// The keyboard player won.
    pub won: bool,
    /// The era movie a trigger asked to play once the level is won.
    pub era_movie: Option<u8>,
    /// The score.
    pub score: u32,
    /// The trigger clock as the level ended, in steps.
    pub clock: i32,
    /// What the score sheet reads of the level.
    pub tally: Tally,
    /// Cheat mode was on, so the game has cheated ([`FrontEnd::has_cheated`]) from here on.
    /// The original has no cheat mode.
    pub cheated: bool,
}

/// One of the original's multimedia timers, counted from the time it started.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Timer {
    period: u64,
    started: u64,
    fired: u64,
}

impl Timer {
    fn new(period: u64, now: u64) -> Self {
        Self {
            period,
            started: now,
            fired: 0,
        }
    }

    /// The ticks between the last call and `now`.
    fn ticks(&mut self, now: u64) -> u64 {
        let total = now.saturating_sub(self.started) / self.period;
        let new = total.saturating_sub(self.fired);
        self.fired = total;
        new
    }
}

/// An item of the screen shown, with the picture it shows and its text.
#[derive(Debug, Clone)]
struct Live<'a> {
    kind: ItemKind,
    id: u16,
    place: Place,
    frames: u8,
    pictures: Vec<Option<&'a [u8]>>,
    /// For each picture, the pixels left out wherever it is drawn: on the game options
    /// screen, the dark outside of a box's rim, and nothing on any other screen.
    cut: Vec<Option<Vec<bool>>>,
    shown: usize,
    text: Vec<u16>,
}

impl Live<'_> {
    fn picture(&self, number: usize) -> Option<&[u8]> {
        self.pictures.get(number).copied().flatten()
    }

    fn cut(&self, number: usize) -> Option<&[bool]> {
        self.cut.get(number).and_then(Option::as_deref)
    }

    /// Whether (`x`, `y`) is on the item, both edges included. The search
    /// for the item under the pointer takes the first item that holds the point.
    fn holds(&self, (x, y): (i32, i32)) -> bool {
        let (left, top) = (i32::from(self.place.x), i32::from(self.place.y));
        (left..=left + i32::from(self.place.w)).contains(&x)
            && (top..=top + i32::from(self.place.h)).contains(&y)
    }
}

/// A question in the status bar waiting for the yes or the no key.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Asking {
    /// "ARE YOU SURE? Y/N" before quitting.
    Quit,
    /// "ARE YOU SURE? Y/N" before saving over slot `slot`, item `item`.
    Overwrite {
        /// The slot's item.
        item: usize,
        /// The slot, 0 to 9.
        slot: usize,
    },
}

/// The cursor: the frame it shows next, and the place and frame it is shown
/// at, if it is.
#[derive(Debug, Clone)]
struct Cursor {
    frame: usize,
    shown: Option<((i32, i32), usize)>,
}

/// The front end.
#[derive(Debug)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each is one of the original's flag bytes"
)]
pub struct FrontEnd<'a> {
    assets: Assets<'a>,
    picture: Vec<u8>,
    /// The picture with the cursor over it, as [`FrontEnd::picture`] gives it.
    shown: Vec<u8>,
    surface: Vec<u8>,
    palette: Vec<[u8; 3]>,
    palette_changed: bool,
    yes: u16,
    volumes: [u8; 2],
    now: u64,
    pointer: (i32, i32),
    held: (bool, bool),
    buttons: Buttons,
    /// The screen shown and its items: the front list, then the back list.
    screen: Screen,
    items: Vec<Live<'a>>,
    front: usize,
    loads: u32,
    hovered: Option<usize>,
    just_loaded: bool,
    cursor: Cursor,
    cursor_timer: Timer,
    cursor_ticks: u64,
    animation_timer: Timer,
    animation_ticks: u64,
    cycle_timer: Option<Timer>,
    cycle_ticks: u64,
    progress: Progress,
    mode: Mode,
    level: u8,
    tough: bool,
    era_armed: bool,
    view_only: bool,
    enter_score: bool,
    cheated: bool,
    cheats_forced: bool,
    return_screen: Screen,
    asking: Option<Asking>,
    era_movie: Option<u8>,
    start: bool,
    quit: bool,
    requests: Vec<Request>,
    storage: Box<dyn Storage + 'a>,
    key_map: Vec<u16>,
    slot_names: Vec<Vec<u16>>,
    typing: Option<typing::Typing>,
    scores: scores::Table,
    won: bool,
    result: (u32, scores::Time),
    sheet: sheet::Sheet,
    focus_due: bool,
    credits: credits::Credits,
    /// The music and the effects switched on.
    sound_on: [bool; 2],
    /// The game options' choices after the two sound switches.
    choices: Vec<Option<options::Choice>>,
    /// Where the pointer was when the keys last moved the game options' focus.
    key_pointer: Option<(i32, i32)>,
    /// The front end is the game options alone, which close where the main menu would open.
    options_only: bool,
    closed: bool,
}

/// No files at all, for the game options opened on their own, which read and write none.
#[derive(Debug)]
struct NoFiles;

impl Storage for NoFiles {
    fn read(&mut self, _name: &str) -> Option<Vec<u8>> {
        None
    }

    fn write(&mut self, _name: &str, _bytes: &[u8]) {}

    fn holds(&mut self, _name: &str) -> bool {
        false
    }

    fn rename(&mut self, _name: &str, _to: &str) -> bool {
        false
    }
}

impl<'a> FrontEnd<'a> {
    /// The front end's start-up at `now` milliseconds, with `palette` the front
    /// end's palette and `config` what it takes from the settings: the init, the main menu and
    /// a new game's progress. The save slots, the high score table and the key map are read
    /// from `storage` and written to it.
    #[must_use]
    pub fn new(
        assets: Assets<'a>,
        palette: Vec<[u8; 3]>,
        config: Config,
        storage: Box<dyn Storage + 'a>,
        now: u64,
    ) -> Self {
        let mut front = Self::blank(assets, palette, config, storage, now);
        front.init();
        front.change_screen(Screen::MainMenu);
        front.new_game();
        front
    }

    /// The game options on their own at `now` milliseconds, as a level opens them, with
    /// `palette` the front end's palette, `config` the sound settings as they stand and
    /// `choices` as [`FrontEnd::set_choices`] takes them. The pointer starts in the
    /// middle and no music starts. Leaving them ends a pass with [`Outcome::Close`].
    #[must_use]
    pub fn options(
        assets: Assets<'a>,
        palette: Vec<[u8; 3]>,
        config: Config,
        choices: Vec<Option<options::Choice>>,
        now: u64,
    ) -> Self {
        let mut front = Self::blank(assets, palette, config, Box::new(NoFiles), now);
        front.options_only = true;
        front.choices = choices;
        front.change_screen(Screen::GameOptions);
        front
    }

    fn blank(
        assets: Assets<'a>,
        palette: Vec<[u8; 3]>,
        config: Config,
        storage: Box<dyn Storage + 'a>,
        now: u64,
    ) -> Self {
        Self {
            assets,
            picture: vec![0; WIDTH * HEIGHT],
            shown: Vec::new(),
            surface: vec![0; draw::SURFACE.0 * draw::SURFACE.1],
            palette,
            palette_changed: true,
            yes: yes_code(config.language),
            volumes: [config.music_volume, config.effects_volume],
            now,
            pointer: MIDDLE,
            held: (false, false),
            buttons: Buttons::empty(),
            screen: Screen::MainMenu,
            items: Vec::new(),
            front: 0,
            loads: 0,
            hovered: None,
            just_loaded: false,
            cursor: Cursor {
                frame: 0,
                shown: None,
            },
            cursor_timer: Timer::new(CURSOR_PERIOD, now),
            cursor_ticks: 0,
            animation_timer: Timer::new(ANIMATION_PERIOD, now),
            animation_ticks: 0,
            cycle_timer: None,
            cycle_ticks: 0,
            progress: Progress::new(),
            mode: Mode::Training,
            level: 0,
            tough: false,
            era_armed: false,
            view_only: false,
            enter_score: false,
            cheated: false,
            cheats_forced: false,
            return_screen: Screen::MainMenu,
            asking: None,
            era_movie: None,
            start: false,
            quit: false,
            requests: Vec::new(),
            storage,
            key_map: vec![0; typing::KEY_MAP_ENTRIES * 2],
            slot_names: vec![Vec::new(); saves::SLOTS],
            typing: None,
            scores: scores::Table::fresh_campaign(),
            won: false,
            result: (0, scores::Time::default()),
            sheet: sheet::Sheet::default(),
            focus_due: false,
            credits: credits::Credits::default(),
            sound_on: [config.music, config.effects],
            choices: Vec::new(),
            key_pointer: None,
            options_only: false,
            closed: false,
        }
    }

    /// The picture as it is shown, 640 by 480 palette indices in rows from the top: the
    /// screen with the cursor's frame over it where it was last drawn, colour 0 left out. The
    /// original draws the cursor onto the screen and puts back what it covered. Here the
    /// cursor never enters the screen, so nothing drawn or saved there can hold it.
    pub fn picture(&mut self) -> &[u8] {
        self.shown.clone_from(&self.picture);
        if let Some((at, frame)) = self.cursor.shown
            && let Some(pixels) = self
                .assets
                .cursor
                .region(frame * CURSOR_SIZE, 0, CURSOR_SIZE, CURSOR_SIZE)
        {
            let pixels: Vec<u8> = pixels.flatten().copied().collect();
            draw::copy(&mut self.shown, at, (CURSOR_SIZE, CURSOR_SIZE), &pixels, true);
        }
        &self.shown
    }

    /// The palette, and whether it changed since this was last asked.
    pub fn palette(&mut self) -> (&[[u8; 3]], bool) {
        (&self.palette, std::mem::take(&mut self.palette_changed))
    }

    /// The screen shown.
    #[must_use]
    pub fn screen(&self) -> Screen {
        self.screen
    }

    /// The progress records.
    #[must_use]
    pub fn progress(&self) -> &Progress {
        &self.progress
    }

    /// The mode and the level last chosen.
    #[must_use]
    pub fn chosen(&self) -> (Mode, u8) {
        (self.mode, self.level)
    }

    /// Whether the music and the effects are switched on, as the game options left them.
    #[must_use]
    pub fn sound_switches(&self) -> (bool, bool) {
        (self.sound_on[0], self.sound_on[1])
    }

    /// The music volume and the effects volume, which the original writes back to `TANK.INI`
    /// when the game ends.
    #[must_use]
    pub fn volumes(&self) -> (u8, u8) {
        (self.volumes[0], self.volumes[1])
    }

    /// The sound settings as something else left them, such as the game options opened in a
    /// level: the volumes and the switches of `config`, its language aside, with no request.
    pub fn set_sound(&mut self, config: &Config) {
        self.volumes = [config.music_volume, config.effects_volume];
        self.sound_on = [config.music, config.effects];
    }

    /// Whether the game is tough.
    #[must_use]
    pub fn is_tough(&self) -> bool {
        self.tough
    }

    /// Whether cheat mode has been on in a level of the game, which a save keeps and a load
    /// brings back, or the run forces it ([`FrontEnd::force_cheats`]). Such a game's levels
    /// start in cheat mode and its results enter no high score table.
    #[must_use]
    pub fn has_cheated(&self) -> bool {
        self.cheated
    }

    /// Forces cheat mode for the run, as `--cheats` does: the game has cheated from here on,
    /// and so has every game loaded after it, whatever its save holds.
    pub fn force_cheats(&mut self) {
        self.cheats_forced = true;
        self.cheated = true;
    }

    /// Takes what the front end asked to be played since this was last called.
    pub fn take_requests(&mut self) -> Vec<Request> {
        std::mem::take(&mut self.requests)
    }

    /// The menus' start: the view-only and just-loaded flags cleared, the cursor's timer
    /// started, the pointer in the middle, the menus' music asked for and the key map read.
    fn init(&mut self) {
        self.read_key_map();
        self.view_only = false;
        self.just_loaded = false;
        self.cursor_timer = Timer::new(CURSOR_PERIOD, self.now);
        self.cursor_ticks = 0;
        self.pointer = MIDDLE;
        self.requests.push(Request::Music(MenuMusic::Menus));
    }

    /// A new game's progress: the records reset, training's level 8 and a
    /// standard game, which has cheated only when the run forces cheat mode.
    fn new_game(&mut self) {
        self.progress = Progress::new();
        self.mode = Mode::Training;
        self.level = 8;
        self.tough = false;
        self.cheated = self.cheats_forced;
    }

    /// One pass of the menus at `now` milliseconds: a key, the buttons, hover and clicks, the
    /// palette cycling, the credits, the cursor and the animations, then the level to start or
    /// the quit. Each call to `keys` takes one whole key code off the key ring, with the
    /// modifiers in its high byte, or `None`. The credits' box takes one more each time it is
    /// drawn.
    ///
    /// While "ARE YOU SURE? Y/N" waits, a pass takes the key, steps the animations and writes
    /// the question again, and the cursor stays put. While a name is typed, a pass takes the
    /// key, draws the name, steps the animations and cycles the high score screen's palette.
    /// While the score sheet counts, a pass takes no key.
    pub fn pass(&mut self, input: Input, keys: &mut dyn FnMut() -> Option<u16>, now: u64) -> Outcome {
        self.now = now;
        self.count_ticks();
        if self.sheet.running {
            self.sheet_round();
            if !self.sheet.running && std::mem::take(&mut self.focus_due) {
                self.regain_focus();
            }
        } else if self.typing.is_some() {
            self.type_key(keys());
            self.step_animations();
            self.cycle_palette();
        } else if let Some(asking) = self.asking {
            self.ask(asking, keys());
            self.step_animations();
            if self.asking.is_some() {
                self.write_string(strings::ARE_YOU_SURE);
            }
        } else {
            let key = keys();
            if key == Some(key::ESCAPE) && self.screen == Screen::MainMenu {
                self.ask_to_quit();
            }
            if self.asking.is_none() {
                self.read_buttons(input);
                self.handle_pointer();
                if self.screen == Screen::GameOptions {
                    self.options_key(key);
                }
                if self.credits.box_due {
                    self.draw_credits(keys);
                }
                self.cycle_palette();
                self.scroll_credits(keys);
                self.move_cursor();
                self.step_animations();
            }
        }
        if self.start {
            self.start = false;
            return Outcome::Start {
                mode: self.mode,
                level: self.level,
            };
        }
        if self.quit {
            return Outcome::Quit;
        }
        if std::mem::take(&mut self.closed) {
            return Outcome::Close;
        }
        Outcome::Stay
    }

    /// Whether the score sheet is counting, in a loop of its own that handles no window
    /// messages.
    #[must_use]
    pub fn is_sheet_counting(&self) -> bool {
        self.sheet.running
    }

    /// Draws the screen again as the window regains focus, as the original does, and plays the
    /// score sheet from the start. While the sheet counts, its loop takes no window messages,
    /// so this waits until it ends.
    pub fn regain_focus(&mut self) {
        if self.sheet.running {
            self.focus_due = true;
            return;
        }
        self.compose();
        if self.screen == Screen::ScoreSheet {
            self.replay_sheet();
        }
    }

    fn count_ticks(&mut self) {
        self.cursor_ticks += self.cursor_timer.ticks(self.now);
        self.animation_ticks += self.animation_timer.ticks(self.now);
        if let Some(timer) = &mut self.cycle_timer {
            self.cycle_ticks += timer.ticks(self.now);
        }
        self.count_credit_ticks();
    }

    /// The button flags: held, and changed since the last pass.
    fn read_buttons(&mut self, input: Input) {
        self.pointer = input.pointer;
        let mut buttons = Buttons::empty();
        for (held, before, held_flag, changed_flag) in [
            (input.left, self.held.0, Buttons::LEFT_HELD, Buttons::LEFT_CHANGED),
            (
                input.right,
                self.held.1,
                Buttons::RIGHT_HELD,
                Buttons::RIGHT_CHANGED,
            ),
        ] {
            buttons.set(held_flag, held);
            buttons.set(changed_flag, held != before);
        }
        self.held = (input.left, input.right);
        self.buttons = buttons;
    }

    /// The high score screen's palette cycling: on every second tick of its timer, each of the
    /// [`CYCLED`] colours takes the one before's value, the first taking the last's.
    fn cycle_palette(&mut self) {
        if self.screen != Screen::HighScores || self.cycle_ticks < CYCLE_TICKS {
            return;
        }
        self.cycle_ticks = 0;
        if self.palette.len() > *CYCLED.end() {
            self.palette[CYCLED].rotate_right(1);
            self.palette_changed = true;
        }
    }

    /// Moves the cursor to the pointer on every pass, held to [`CURSOR_LIMIT`] so the frame
    /// stays on the screen, and picks the next frame once its timer has ticked 3 times. The
    /// original moves the cursor only as it picks a frame, about every 75 ms.
    fn move_cursor(&mut self) {
        let at = (
            self.pointer.0.min(CURSOR_LIMIT.0),
            self.pointer.1.min(CURSOR_LIMIT.1),
        );
        if self.cursor_ticks < CURSOR_TICKS {
            if let Some((place, _)) = &mut self.cursor.shown {
                *place = at;
            }
            return;
        }
        self.cursor_ticks = 0;
        self.cursor.shown = Some((at, self.cursor.frame));
        self.cursor.frame = (self.cursor.frame + 1) % CURSOR_FRAMES;
    }

    /// On a tick of the animation timer, every animation on the front list moves to its next
    /// frame and is drawn whole.
    fn step_animations(&mut self) {
        if self.animation_ticks == 0 {
            return;
        }
        self.animation_ticks = 0;
        for index in 0..self.front {
            let item = &mut self.items[index];
            if item.kind != ItemKind::Animation || item.frames == 0 {
                continue;
            }
            item.shown = (item.shown + 1) % usize::from(item.frames);
            self.show(index, None);
        }
    }
}
