//! The game: a window and the fixed-step loop, showing a level's ground, its liquids, the
//! objects on it and its scenery.

mod clock;
mod config;
#[cfg(feature = "dev")]
pub mod dev;
mod game;
mod input;
mod options;
mod pace;
mod pause;
mod prompts;
mod quicksave;
mod show;
mod sound;
mod ui_scale;
#[cfg(test)]
mod unpacked;
mod view;
mod zoom;

use std::error::Error;

use tt_formats::kali::{Language, LevelNumber, Pack};
use tt_formats::level::Level;
use tt_formats::objects::Eras;
use tt_formats::objects::{EngineTable, WheelTable};
use tt_formats::text::{StringTable, TextItem, units};
use tt_formats::trig::TrigTable;
use tt_formats::{Fixed, Parse};
use tt_map::{Map, ScreenPoint};
use tt_models::Surface;
use tt_platform::{Display, Event, Key, Palette, Platform, Window};
use tt_random::Random;
use tt_render::{Art, Drawn, Frame, Layout, Overlay, Panel, picture};
use tt_world::local::input::Input;
use tt_world::local::keys::{KeyQueue, ModifierKeys, Taken};
use tt_world::local::panel::Group;
use tt_world::{Observed, PanelFrame, Player, Setting, Tables, Warning, World};

use crate::data::{Data, DataArg};
use clock::Clock;
use game::{Game, Seat, StepInput};
use input::{Held, Keys, button_key, game_key, key_code, modifier_buttons, modifier_key, mouse_button};
use options::{Menu, Options};
use pace::Pace;
use quicksave::{Slot, State};
use session::{Driver, LevelArt, Opening, Session, is_alt_enter, switch_full_screen};
use sound::Audio;

mod front;
mod session;
use show::Zoomed;
use view::{Limits, Sway, View};
use zoom::Zoom;

/// The name the program gives the desktop.
const APP: &str = "opentank";

/// The window's title.
const TITLE: &str = "opentank (Tanktics)";

/// Held by a test while it has SDL up, since SDL takes one platform at a time.
#[cfg(test)]
static ONE_PLATFORM: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// The arguments of the bare `opentank`, which starts the game: where the unpacked game is,
/// whether this run is in a window and whether its levels open in cheat mode.
#[derive(Debug, Default, PartialEq, Eq, clap::Args)]
pub struct Launch {
    #[command(flatten)]
    pub data: DataArg,
    /// Play in a window this time, whatever `full_screen` in `opentank.toml` says.
    #[arg(long)]
    pub window: bool,
    /// Turn cheat mode on in every level: Shift with the key right of the semicolon goes
    /// round the cheats, and the key left of Enter or above it makes the one reached.
    #[arg(long)]
    pub cheats: bool,
}

/// Runs the game: opens a window on the front end, from which levels are chosen. With no
/// unpacked game found and no `--data`, the first run offers to set one up, and the game
/// starts once it is.
///
/// # Errors
///
/// When the first run fails to set the game up, the pack cannot be read, the window cannot
/// be opened or shown, or a level does not load.
pub fn run(launch: &Launch) -> Result<(), Box<dyn Error>> {
    let Some(data) = crate::setup::data_or_set_up(&launch.data)? else {
        return Ok(());
    };
    start(&data, launch, |session| front::run(session, None))
}

/// Opens the window and the speaker on the game in `data`, in a window when `launch` asks
/// whatever the settings say, and hands the session to `play`, with cheat mode on in its
/// levels when `launch` asks.
fn start(
    data: &Data,
    launch: &Launch,
    play: impl FnOnce(&mut Session<'_, '_>) -> Result<(), Box<dyn Error>>,
) -> Result<(), Box<dyn Error>> {
    let bytes = data.read_pack()?;
    let pack = Pack::parse(&bytes)?;
    let mut platform = Platform::init(APP)?;
    let config = config::load(data);
    tracing::info!(
        "speed: {}, draw order: {}, scale: {}, full screen: {}, scaling: {}",
        config.options.speed.name(),
        config.options.order.name(),
        config.options.display.scale,
        config.options.display.full_screen,
        config.options.display.scaling.name()
    );
    let full_screen = config.options.display.full_screen && !launch.window;
    let mut window = open_window(
        &mut platform,
        Display {
            full_screen,
            ..config.options.display
        },
    )?;
    let mut audio = Audio::open(&platform, data, &pack, config.sound);
    play(&mut Session {
        options: config.options,
        data,
        pack: &pack,
        platform: &mut platform,
        window: &mut window,
        audio: &mut audio,
        carried: Carried {
            cheats: launch.cheats,
            ..Carried::default()
        },
        pace: Pace::WallClock,
        front: front::FrontAssets::read(&pack),
        driver: None,
    })
}

/// Makes the world of `level`, numbered `number`, from its set-up in a game of
/// `setting`, and says in the log what it holds.
fn make_world(
    number: u8,
    setting: Setting,
    level: &Level,
    tables: &Tables<'_>,
    (wheels, engines): (&WheelTable, &EngineTable),
) -> Result<World, Box<dyn Error>> {
    let map = Map::load(&level.terrain, &mut Random::new(Random::LEVEL_SEED))?;
    let mut world = World::new(map, &level.water, &level.objects, &level.players, tables, setting)
        .map_err(|error| format!("level {number}: {error}"))?;
    world.open_ground(wheels.records(), engines.records());
    world.load_script(&level.triggers, &level.aliases, &level.tank_types);
    log_level(number, level, &world);
    Ok(world)
}

/// Says in the log what level `number` holds.
fn log_level(number: impl std::fmt::Display, level: &Level, world: &World) {
    tracing::info!(
        era = ?level.header.era,
        width = world.map().width(),
        height = world.map().height(),
        objects = world.objects().len(),
        terrain_sprites = world.sprites().len(),
        liquid_pools = world.liquids().pools().len(),
        "level {number} is loaded"
    );
}

/// The view the level starts with: at `asked` when given, and otherwise on the place the
/// camera looks at in the map view with the `panel` shown or not, or in the middle of the
/// map when there is none.
fn start_view(asked: Option<ScreenPoint>, world: &World, panel: bool) -> View {
    let limits = Limits::of(world.map().screen_size());
    let start = asked.or_else(|| view::on_camera(world, Sway::default(), panel));
    start.map_or_else(|| View::new(limits), |at| View::at(limits, at))
}

/// Opens the game's window as `display` says, which waits for the display when it can. A
/// scale at which the window would not fit the desktop is cut to the largest that fits, and
/// the log says so.
fn open_window(platform: &mut Platform, display: Display) -> Result<Window, Box<dyn Error>> {
    let (width, height) = (u32::from(picture::WIDTH), u32::from(picture::HEIGHT));
    let mut window = platform.open_window(TITLE, width, height, display)?;
    crate::icon::set_on(&mut window);
    let asked = display.scale;
    if window.scale() != asked {
        tracing::info!(
            "a window at {asked} times {width} by {height} does not fit the desktop, so it opens at {} times",
            window.scale()
        );
    }
    if let Err(error) = window.set_vsync(true) {
        tracing::warn!("frames will not wait for the display: {error}");
    }
    Ok(window)
}

/// Makes the picture of `window` the original's 640 by 480, the size of the front end's
/// screens, the logo and the movies, which the window then scales as it scales a level's.
///
/// # Errors
///
/// The window's error when it cannot make the picture that size.
fn screen_size(window: &mut Window) -> tt_platform::Result<()> {
    window.set_picture_size(u32::from(picture::WIDTH), u32::from(picture::HEIGHT))
}

/// The texts of level `number` the triggers show: item `number` of the text chunk of
/// [`Language::UsEnglish`], the language the disc is set to. A table that cannot be read is
/// a warning, and every text is then empty.
fn level_texts(pack: &Pack<'_>, number: LevelNumber) -> Vec<Vec<u16>> {
    let item = TextItem::LevelMessages(number).index();
    pack.parse_item::<StringTable>(Language::UsEnglish.chunk(), item)
        .map_or_else(
            |error| {
                tracing::warn!("the level's texts are empty: {error}");
                Vec::new()
            },
            |table| table.strings.iter().map(|text| units(text)).collect(),
        )
}

/// The game of a level, what it is drawn from and on, and the window and the sound it is
/// played through.
struct Loop<'a> {
    game: Game<'a>,
    /// Where the cursor is in the picture, for the cursor mode.
    cursor: (f32, f32),
    keys: Held,
    queue: KeyQueue,
    modifiers: ModifierKeys,
    art: &'a Art<'a>,
    overlay: &'a Overlay<'a>,
    panel: Panel<'a>,
    palette: &'a Palette,
    frame: Frame,
    drawn: Drawn,
    surface: Surface,
    picture: Vec<u8>,
    window: &'a mut Window,
    audio: &'a mut Audio,
    /// Whether the window has the focus. Without it the loop runs no step, draws no frame
    /// and reads no input (the original waits on the window's messages).
    focused: bool,
    /// The level's quicksave, which a loop with none cannot write or load.
    slot: Option<Slot>,
    /// The quicksave F8 read, which ends the loop to set the level up again with it.
    loading: Option<Box<State>>,
    /// The speed, the draw order and the display as the run holds them.
    options: Options,
    /// What the options screen opened with O is made from, which a loop with none cannot open.
    menu: Option<&'a Menu<'a>>,
    /// O went down in the pass, which opens the options screen once its events are taken.
    menu_due: bool,
    /// How far the map view is zoomed out, and what a zoomed frame is drawn on.
    zoom: Zoom,
    zoomed: Zoomed,
}

/// What a run carries from one level to the next. The original keeps the way the next shake
/// moves the view, and the mouse's mode, where no level resets them.
#[derive(Debug, Clone, Copy, Default)]
struct Carried {
    sway: Sway,
    cursor_mode: bool,
    /// The things every part-o-matic has built since the game started. Nothing clears it.
    parts_built: u16,
    /// Standard or tough: `--tough`'s for a level started at once, and the front end's for a
    /// level it starts.
    setting: Setting,
    /// Cheat mode is turned on as each level starts, and in a quicksave loaded: the run has
    /// `--cheats`, which the front end's game takes as having cheated, or that game has
    /// cheated.
    cheats: bool,
}

/// The middle of the picture, which the cursor mode measures the cursor's distance from.
const CENTRE: (f32, f32) = (320.0, 240.0);

/// The cursor mode's pushes, across and down: the cursor's distance in pixels from the
/// middle of the picture times 0.3, cut toward 0. A distance under 64 pixels gives 0. The 0.3
/// is single precision, as in the original.
fn cursor_counts(cursor: (f32, f32)) -> [i16; 2] {
    const DEAD: i32 = 64;
    const SCALE: f32 = 0.3;
    let count = |at: f32, centre: f32| {
        #[expect(
            clippy::cast_possible_truncation,
            reason = "the cursor's place is cut to a pixel"
        )]
        let distance = at.trunc() as i32 - centre as i32;
        if distance.abs() < DEAD {
            return 0;
        }
        #[expect(
            clippy::cast_possible_truncation,
            reason = "the product is cut toward 0 as the original does"
        )]
        let scaled = (f64::from(distance) * f64::from(SCALE)).trunc() as i16;
        scaled
    };
    [count(cursor.0, CENTRE.0), count(cursor.1, CENTRE.1)]
}

/// How a level ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct End {
    /// The winner, `None` for a level quit with none.
    winner: Option<Player>,
    /// Whether the level is played again.
    replay: bool,
}

impl<'a> Loop<'a> {
    /// A loop of `game` as its level's set-up left it, with its `panel`, drawn from `art`,
    /// with the options, the quicksave and the options screen of `opening` and its frames
    /// drawn in the options' order, which has shown no frame yet.
    fn new(
        game: Game<'a>,
        panel: Panel<'a>,
        art: LevelArt<'a>,
        opening: Opening<'a>,
        (window, audio): (&'a mut Window, &'a mut Audio),
    ) -> Self {
        let Opening {
            options, slot, menu, ..
        } = opening;
        let mut this = Self {
            game,
            keys: Held::default(),
            cursor: CENTRE,
            queue: KeyQueue::default(),
            modifiers: ModifierKeys::empty(),
            art: art.art,
            overlay: art.overlay,
            panel,
            palette: art.palette,
            frame: Frame::new(options.order),
            drawn: Drawn::default(),
            surface: Surface::game(),
            picture: Vec::new(),
            window,
            audio,
            focused: true,
            slot: Some(slot),
            loading: None,
            options,
            menu,
            menu_due: false,
            zoom: Zoom::default(),
            zoomed: Zoomed::default(),
        };
        this.frame.show_panel(this.panel.is_shown());
        this
    }

    /// Says in the log how many `steps` ran, where the view ended and what the last frame
    /// drew.
    fn log_run(&self, steps: u64) {
        tracing::info!(
            "ran {steps} steps, ending with the view at {:?}; the last frame drew {:?}",
            self.game.view.position(),
            self.drawn
        );
    }

    /// Takes the events that are waiting, `now` milliseconds into the loop. Gives `None`
    /// when the user asks to quit, and otherwise whether the window has to be shown again.
    ///
    /// Each key pressed goes on the key queue, and the key held last repeats once a pass, as
    /// in the original. The window system's own key repeats are ignored.
    fn take_events(&mut self, platform: &mut Platform, now: u64) -> Option<bool> {
        let mut exposed = false;
        while let Some(event) = platform.poll_event() {
            exposed |= self.take_event(event, now)?;
        }
        self.queue.poll(now);
        Some(exposed)
    }

    /// Takes `event`, `now` milliseconds into the loop. Gives `None` when the user asks to
    /// quit, and otherwise whether the window has to be shown again. O, which the game does
    /// not read, is kept from the keys and opens the options screen, and so is Z, which puts
    /// the zoom back to 1. The mouse's wheel zooms the map view and nothing else.
    fn take_event(&mut self, event: Event, now: u64) -> Option<bool> {
        match event {
            Event::Quit => return None,
            Event::KeyDown {
                key, repeat: false, ..
            } if is_alt_enter(self.window, key) => {
                switch_full_screen(self.window, &mut self.options.display);
                return Some(true);
            }
            Event::KeyDown {
                key: Key::O,
                repeat: false,
                ..
            } => self.menu_due = true,
            Event::KeyDown {
                key: Key::Z,
                repeat: false,
                ..
            } => self.zoom.reset(),
            Event::Wheel(notches) => self.zoom.turn(notches, self.options.zoom_limit),
            Event::KeyDown {
                key,
                place,
                repeat: false,
            } => {
                self.keys.press(game_key(key));
                self.keys.press_letter(button_key(key));
                self.modifiers.insert(modifier_key(key, place));
                self.queue.press(key.0, key_code(key, place), now);
            }
            Event::KeyUp { key, place } => {
                self.keys.release(game_key(key));
                self.keys.release_letter(button_key(key));
                self.modifiers.remove(modifier_key(key, place));
                self.queue.release(key.0);
            }
            Event::MouseMoved { across, down, x, y } => {
                self.keys.move_mouse(across, down);
                if let Some(point) = self.window.picture_point(x, y) {
                    self.cursor = point;
                }
            }
            Event::MouseDown(button) => self.keys.press_mouse(mouse_button(button)),
            Event::MouseUp(button) => self.keys.release_mouse(mouse_button(button)),
            Event::Exposed => return Some(true),
            Event::FocusLost => {
                self.focused = false;
                self.game.pause.pause();
                self.audio.pause();
            }
            Event::FocusGained => {
                self.focused = true;
                let ends = self.game.has_winner() || self.game.prompts.ends_pause();
                self.game.pause.unpause(ends);
                self.game.whole_screen = true;
                self.audio.restore();
            }
            Event::KeyDown { .. } | Event::Other => {}
        }
        Some(false)
    }

    /// One step of a pass with `keys` held, paused or not: what it takes is read
    /// ([`Loop::step_input`]) and the game steps with it ([`Game::step`]).
    fn run_step(&mut self, keys: Keys) {
        let input = self.step_input(keys);
        let (game, mut seat) = self.split();
        game.step(&input, &mut seat);
    }

    /// What a step with `keys` held takes: the input record filled from the mouse and the
    /// buttons, one code off the key queue with the modifier keys held then, and whether a
    /// spoken message is playing.
    fn step_input(&mut self, keys: Keys) -> StepInput {
        let record = self.read_input();
        let code = self.queue.take(self.modifiers);
        StepInput {
            keys,
            record,
            code,
            speaking: self.audio.is_speaking(),
        }
    }

    /// The game and what its steps reach of the loop.
    fn split(&mut self) -> (&mut Game<'a>, LoopSeat<'_, 'a>) {
        let eras = self.game.tables.eras;
        let seat = LoopSeat {
            audio: &mut *self.audio,
            window: &mut *self.window,
            cursor: &mut self.cursor,
            surface: &self.surface,
            panel: &mut self.panel,
            frame: &mut self.frame,
            art: self.art,
            eras,
        };
        (&mut self.game, seat)
    }

    /// The input record of a pass: the mouse's movement, or in the cursor mode the cursor's
    /// distance from the middle of the picture, and the buttons, with the keys that stand for
    /// them. The original's game controller input stays 0, since nothing here sets it.
    fn read_input(&mut self) -> Input {
        let mut input = self.keys.take_input(modifier_buttons(self.modifiers));
        if self.game.carried.cursor_mode {
            let (across, down) = Layout::of(&self.surface).shift();
            input.counts =
                cursor_counts((self.cursor.0 - f32::from(across), self.cursor.1 - f32::from(down)));
        }
        input
    }

    /// Holds the mouse in the window, or gives it back in the cursor mode.
    fn hold_mouse(&mut self) {
        hold_mouse(self.window, self.game.carried.cursor_mode);
    }

    /// What a frame of the view sees of the world, without drawing it, given to the world
    /// ([`Game::observe`]).
    fn observe(&mut self) {
        let (game, mut seat) = self.split();
        game.observe(&mut seat);
    }

    /// Steps the game as the clock says until the player quits, the level ends, the quicksave
    /// is loaded or `limit` passes have run, and gives the number of passes run. A paused game
    /// steps nothing. The options screen (O) runs no pass, and the clock restarts at the speed
    /// the screen closes with.
    ///
    /// Every step of a pass gets the keys held or pressed since the pass before. Only the first
    /// gets the mouse's movement and a button that went down and up again. A pass draws once,
    /// after its last step, though the world sees a frame after each ([`Game::step`]). Without
    /// the window's focus a pass steps, draws and counts nothing, as in the original, and the
    /// sound plays on.
    fn run(
        &mut self,
        platform: &mut Platform,
        pace: &mut Pace,
        limit: Option<u64>,
        mut driver: Option<&mut (dyn Driver + '_)>,
    ) -> Result<u64, Box<dyn Error>> {
        self.hold_mouse();
        let mut clock = Clock::new(self.options.speed.step());
        let started = pace.now();
        let mut last = started;
        let mut steps = 0_u64;
        while limit.is_none_or(|limit| steps < limit) {
            let now = pace.now();
            let Some(exposed) = self.take_events(platform, pace::millis_between(started, now)) else {
                break;
            };
            if std::mem::take(&mut self.menu_due) {
                if !self.run_menu(platform, pace)? {
                    break;
                }
                clock = Clock::new(self.options.speed.step());
                last = pace.now();
                continue;
            }
            let due = u64::from(clock.advance(now.duration_since(last)));
            last = now;
            if !self.focused {
                self.audio.feed();
                pace.wait(platform, clock.until_next());
                continue;
            }
            let due = limit.map_or(due, |limit| due.min(limit - steps));
            if due > 0 {
                let keys = self.keys.take();
                for _ in 0..due {
                    self.run_step(keys);
                    if let Some(driver) = driver.as_deref_mut() {
                        driver.after_step(&mut self.game);
                    }
                    steps += 1;
                    if self.game.ended.is_some() {
                        break;
                    }
                }
                self.show()?;
                self.end_pass();
                if self.loading.is_some() {
                    break;
                }
            } else if exposed {
                self.window.present()?;
            }
            self.audio.feed();
            if let Some(end) = self.game.ended {
                if let Some(winner) = end.winner {
                    tracing::info!("the level is over: player {winner} has won");
                } else {
                    tracing::info!("the level is over: it was quit");
                }
                break;
            }
            pace.wait(platform, clock.until_next());
        }
        Ok(steps)
    }
}

/// Holds the mouse in `window`, or gives it back in the cursor mode.
fn hold_mouse(window: &mut Window, cursor_mode: bool) {
    if let Err(error) = window.grab_mouse(!cursor_mode) {
        tracing::warn!("the mouse is not held in the window: {error}");
    }
}

/// What a loop's steps reach outside the game: its sound, its window's mouse, its panel and
/// the frame that observes the world for it.
struct LoopSeat<'s, 'a> {
    audio: &'s mut Audio,
    window: &'s mut Window,
    cursor: &'s mut (f32, f32),
    surface: &'s Surface,
    panel: &'s mut Panel<'a>,
    frame: &'s mut Frame,
    art: &'a Art<'a>,
    eras: &'a Eras,
}

impl Seat for LoopSeat<'_, '_> {
    fn sounds(&mut self, world: (&World, &TrigTable), listener: Option<(Fixed, Fixed)>, paused: bool) {
        self.audio.pass(world, listener, paused);
    }

    fn speaking(&self) -> bool {
        self.audio.is_speaking()
    }

    fn stream_playing(&self) -> bool {
        self.audio.is_stream_playing()
    }

    fn pause_sound(&mut self) {
        self.audio.pause();
    }

    fn restore_sound(&mut self) {
        self.audio.restore();
    }

    fn click(&mut self) {
        self.audio.click();
    }

    fn warn(&mut self, warning: Warning) {
        self.audio.warn(warning);
    }

    /// F9 (F8 in the original). Into the cursor mode, the window gives the mouse back and the
    /// cursor goes to the middle of the picture. Out of it, the window holds the mouse again.
    /// In a picture larger than the original's the pushes are measured from its own middle.
    fn switch_mouse(&mut self, cursor_mode: bool) {
        hold_mouse(self.window, cursor_mode);
        if cursor_mode {
            let (across, down) = Layout::of(self.surface).shift();
            *self.cursor = (CENTRE.0 + f32::from(across), CENTRE.1 + f32::from(down));
            if let Err(error) = self.window.warp_mouse(self.cursor.0, self.cursor.1) {
                tracing::warn!("the cursor is not put in the middle: {error}");
            }
        }
    }

    fn press(&mut self, code: Option<Taken>) -> Option<Group> {
        self.panel.press(code)
    }

    fn switch_panel(&mut self, world: &World) {
        self.panel.switch(world, self.art, self.eras);
        self.frame.show_panel(self.panel.is_shown());
    }

    fn tab(&mut self, world: &World) {
        self.panel.tab(world);
    }

    fn zoom_radar(&mut self, closer: bool) {
        self.panel.zoom(closer);
    }

    fn step_panel(&mut self, world: &World, frame: &PanelFrame, view: ScreenPoint) {
        self.panel.step(world, frame, view, self.art, self.eras);
    }

    fn show_loaded(&mut self, world: &World) {
        self.panel.show(world, self.art, self.eras);
        self.frame.show_panel(world.panel().shown);
    }

    fn observe(&mut self, world: &World, view: ScreenPoint) -> Observed<'_> {
        self.frame.observe(self.art, world, view)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_cursor_pushes_by_three_tenths_of_its_distance_from_the_middle_past_64() {
        assert_eq!(cursor_counts(CENTRE), [0, 0]);
        assert_eq!(cursor_counts((383.9, 176.0)), [0, -19]);
        assert_eq!(cursor_counts((420.0, 30.5)), [30, -63]);
    }
}
