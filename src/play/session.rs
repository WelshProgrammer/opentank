//! A run of the game: what its levels and its front end share, and one level played
//! from its set-up to its end.

use std::error::Error;
use std::time::Duration;

use tt_formats::Parse;
use tt_formats::dots::DotPictures;
use tt_formats::frames::FrameTable;
use tt_formats::image::IndexedImage;
use tt_formats::kali::{Chunk, FrontEndBitmap, LevelNumber, Pack};
use tt_formats::level::Level;
use tt_formats::markers::MarkerTable;
use tt_formats::panel::PanelArt;
use tt_formats::tiles::TileArt;
use tt_front::{Input, Mode, Screen};
use tt_map::ScreenPoint;
use tt_models::ShadeArray;
use tt_platform::{Display, Key, Palette, Platform, Window};
use tt_render::{Art, LiquidPage, Overlay, Panel, Shading, Shapes, TexturePages, picture};
use tt_world::chrome::Chromed;
use tt_world::{LevelTables, Player, Setting, Tables};

use super::front::FrontAssets;
use super::game::Game;
use super::options::{Menu, Options};
use super::quicksave::{Slot, State};
use super::{Audio, Carried, Loop, Pace, level_texts, make_world, screen_size, start_view};
use crate::data::{self, Data};

/// A screen of colour 0.
static BLACK_PICTURE: [u8; PIXELS] = [0; PIXELS];
const PIXELS: usize = picture::WIDTH as usize * picture::HEIGHT as usize;

/// What the levels and the front end of a run share.
pub(super) struct Session<'a, 'p> {
    /// How fast a level runs, the order its frames are drawn in and the display.
    pub(super) options: Options,
    pub(super) data: &'a Data,
    pub(super) pack: &'a Pack<'p>,
    pub(super) platform: &'a mut Platform,
    pub(super) window: &'a mut Window,
    pub(super) audio: &'a mut Audio,
    pub(super) carried: Carried,
    /// The time the run's loops read and wait by.
    pub(super) pace: Pace,
    /// The front end's data, or why the pack does not hold it.
    pub(super) front: Result<FrontAssets<'p>, Box<dyn Error>>,
    /// What drives a scripted run in place of the player, and nothing in the game.
    pub(super) driver: Option<&'a mut dyn Driver>,
}

/// What drives a run in place of the player: a scripted run's own input, read where the
/// player's would be, and what it does to a level's game between steps.
pub(super) trait Driver {
    /// The front end's input for a pass on `screen`, in place of the pointer and the buttons
    /// read since the pass before.
    fn front_input(&mut self, screen: Screen) -> Option<Input>;
    /// A whole key code for the front end's pass, which takes it ahead of the keyboard's.
    fn front_key(&mut self) -> Option<u16>;
    /// Whether the run has done what it was driven to do, which ends the front end's loop
    /// before its pass is shown.
    fn finished(&self) -> bool;
    /// The key pressed while a movie that has played for `played` shows.
    fn movie_key(&mut self, played: Duration) -> Option<Key>;
    /// What the run does to a level's `game` after each of its steps.
    fn after_step(&mut self, game: &mut Game<'_>);
}

/// Whether `key` going down is Alt+Enter, which switches the window between the full screen
/// and a window while a level plays and in the front end.
pub(super) fn is_alt_enter(window: &Window, key: Key) -> bool {
    matches!(key, Key::RETURN | Key::KP_ENTER) && window.alt_held()
}

/// Switches `window` between the full screen and a window, and `display`, the settings
/// written back, takes the full screen the switch left, as `--window` does not. A switch that
/// fails is a warning.
pub(super) fn switch_full_screen(window: &mut Window, display: &mut Display) {
    let on = !window.is_full_screen();
    match window.set_full_screen(on) {
        Ok(()) => tracing::info!("full screen: {on}"),
        Err(error) => tracing::warn!("the window is not switched: {error}"),
    }
    display.full_screen = window.is_full_screen();
}

/// How a level that was played came out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Played {
    /// The winner, `None` for a level quit with none or not over.
    pub(super) winner: Option<Player>,
    /// The era movie a trigger asked to play once the level is won.
    pub(super) era_movie: Option<u8>,
    /// The score and the trigger clock, in steps, as the level ended.
    pub(super) result: (u32, i32),
    /// What the score sheet reads of the level.
    pub(super) tally: tt_front::Tally,
    /// The steps run.
    pub(super) steps: u64,
    /// The window was closed, or the steps asked for ran out.
    pub(super) stopped: bool,
    /// Cheat mode was on as the level ended.
    pub(super) cheated: bool,
}

/// What a level is played from, read from the pack once for all its tries.
pub(super) struct Stage<'s, 'p> {
    pack: &'s Pack<'p>,
    /// The level's place in the pack.
    pub(super) index: u8,
    number: LevelNumber,
    level: Level<'p>,
    time_trial: bool,
    tile_art: TileArt<'p>,
    palette: Palette,
    /// The pack's tables, with the models and pictures as the level's set-up leaves them.
    tables: LevelTables,
    chrome: Chromed,
    liquids: LiquidPage,
    frames: FrameTable,
    markers: MarkerTable,
    pub(super) overlay: Overlay<'p>,
    panel_art: PanelArt<'p>,
}

/// What a level's game is stepped with and its frames are drawn from: the tables, the art of
/// the frames, the overlay drawn over them and the palette they are shown in.
#[derive(Clone, Copy)]
pub(super) struct LevelArt<'g> {
    pub(super) tables: Tables<'g>,
    pub(super) art: &'g Art<'g>,
    pub(super) overlay: &'g Overlay<'g>,
    pub(super) palette: &'g Palette,
}

impl<'s, 'p> Stage<'s, 'p> {
    /// What level `index` of `pack` is played from. A time-trial level, 32 and above, has the
    /// time trial's music.
    ///
    /// # Errors
    ///
    /// When the pack has no such level, or the level or what it is drawn from does not parse.
    pub(super) fn read(pack: &'s Pack<'p>, index: u8) -> Result<Self, Box<dyn Error>> {
        let number = LevelNumber::try_from(index)?;
        let level = Level::parse(pack.level(number)).map_err(|error| format!("level {index}: {error}"))?;
        let tile_art: TileArt<'p> = pack.read()?;
        let palette = display_palette(&tile_art.era(level.header.era).palette().to_display())?;
        let mut tables = LevelTables::read(pack)?;
        let chrome = set_up_models(&mut tables, &level);
        let liquids = LiquidPage::read(pack, level.header.era, &level.header.liquids_in_use())
            .map_err(|error| format!("level {index}: {error}"))?;
        Ok(Self {
            pack,
            index,
            number,
            time_trial: index >= Mode::TimeTrial.level_index(0),
            tile_art,
            palette,
            tables,
            chrome,
            liquids,
            frames: pack.read()?,
            markers: pack.read()?,
            overlay: Overlay::read(pack)?,
            panel_art: pack.read()?,
            level,
        })
    }

    /// The tables the world is stepped with.
    pub(super) fn tables(&self) -> Tables<'_> {
        self.tables.tables()
    }

    /// The level's art, with `art` its [`Stage::art`].
    pub(super) fn level_art<'g>(&'g self, art: &'g Art<'g>) -> LevelArt<'g> {
        LevelArt {
            tables: self.tables(),
            art,
            overlay: &self.overlay,
            palette: &self.palette,
        }
    }

    /// The texture pages of the level's second era, with its liquids' page.
    ///
    /// # Errors
    ///
    /// When the pages do not parse.
    pub(super) fn pages(&self) -> Result<TexturePages<'_>, Box<dyn Error>> {
        Ok(TexturePages::read(self.pack, self.level.header.model_era)?.with_liquids(self.liquids.page()))
    }

    /// What the frames are drawn from, with `pages`, the level's [`Stage::pages`].
    ///
    /// # Errors
    ///
    /// When the shade or light tables do not parse.
    pub(super) fn art<'a>(&'a self, pages: &'a TexturePages<'a>) -> Result<Art<'a>, Box<dyn Error>> {
        Ok(Art::new(
            self.tile_art.era(self.level.header.era),
            Shapes {
                models: &self.tables.models,
                pictures: &self.tables.pictures,
                frames: &self.frames,
                markers: &self.markers,
                chrome: &self.chrome,
            },
            pages,
            &self.liquids,
            &self.tables.trig,
            Shading {
                shades: ShadeArray::new(data::shade_tables(self.pack)?),
                lights: data::light_tables(self.pack)?,
            },
        ))
    }
}

/// How a loop of a level starts: what the run carries into it, its options, its quicksave,
/// what its options screen is made from and where its view starts, when it is asked to start
/// somewhere.
pub(super) struct Opening<'g> {
    pub(super) carried: Carried,
    pub(super) options: Options,
    pub(super) slot: Slot,
    pub(super) menu: Option<&'g Menu<'g>>,
    pub(super) view: Option<ScreenPoint>,
}

/// The game of the level of `stage` from its set-up in `setting`, stepped with the tables of
/// `art`, with what the run `carried` into it and its view at `view` when given, and the
/// panel drawn of it.
///
/// # Errors
///
/// When the level's objects cannot be made or the panel's dots do not parse.
pub(super) fn level_game<'g>(
    stage: &'g Stage<'_, '_>,
    art: LevelArt<'g>,
    carried: Carried,
    view: Option<ScreenPoint>,
    setting: Setting,
) -> Result<(Game<'g>, Panel<'g>), Box<dyn Error>> {
    let LevelArt { tables, art, .. } = art;
    let mut world = make_world(
        stage.index,
        setting,
        &stage.level,
        &tables,
        (&stage.tables.wheels, &stage.tables.engines),
    )?;
    if carried.cheats {
        world.turn_on_cheats();
    }
    let start = start_view(view, &world, true);
    let dots = DotPictures::read(stage.pack.items(Chunk::Sprites))?;
    let tiles = stage.tile_art.era(stage.level.header.era);
    let shifts = world.quicksand_shifts();
    let panel = Panel::new(
        stage.panel_art.era(stage.level.header.era),
        (&world, &shifts),
        (dots, tiles.palette()),
        (art, &stage.tables.eras),
    );
    let mut game = Game::new(start, world, tables, level_texts(stage.pack, stage.number));
    game.carry(carried);
    Ok((game, panel))
}

/// A loop of the level of `stage` from its set-up ([`level_game`]), with `art`, shown in
/// `window` with `audio`, started as `opening` says. With a quicksave's `loading` the
/// level is set up in the game's setting the save holds and the save is put over it, and
/// otherwise the world takes what the loop's first frame sees and the frame is shown.
///
/// # Errors
///
/// When the level's objects cannot be made, or the window cannot be shown.
pub(super) fn level_loop<'g>(
    stage: &'g Stage<'_, '_>,
    art: LevelArt<'g>,
    (window, audio): (&'g mut Window, &'g mut Audio),
    opening: Opening<'g>,
    loading: Option<State>,
) -> Result<Loop<'g>, Box<dyn Error>> {
    let setting = loading.as_ref().map_or(opening.carried.setting, State::setting);
    let (game, panel) = level_game(stage, art, opening.carried, opening.view, setting)?;
    audio.start_level(stage.level.header.era, stage.time_trial);
    show_black(window)?;
    let mut level = Loop::new(game, panel, art, opening, (window, audio));
    if let Some(saved) = loading {
        level.restore(saved);
    } else {
        level.observe();
        level.show()?;
    }
    Ok(level)
}

impl Session<'_, '_> {
    /// Plays level `index` of the pack from its set-up, a step every 49 ms, until the window is
    /// closed, the level is over or `limit` steps have run. The level is set up and played
    /// again after a Yes to "Play Again? Y/N", and after a quicksave load, which puts the save
    /// over the set-up and shows no logo. `view` is where the view starts. Changes made on the
    /// level's options screen last for the rest of the run. With no front end data, O does
    /// nothing and the log says why.
    ///
    /// # Errors
    ///
    /// When the pack has no such level, the level or what it is drawn from does not parse,
    /// the level's objects cannot be made, or the window cannot be shown.
    pub(super) fn play_level(
        &mut self,
        index: u8,
        limit: Option<u64>,
        view: Option<ScreenPoint>,
    ) -> Result<Played, Box<dyn Error>> {
        let stage = Stage::read(self.pack, index)?;
        let _level = tracing::info_span!(
            "level",
            index,
            number = ?stage.number,
            era = ?stage.level.header.era,
            time_trial = stage.time_trial
        )
        .entered();
        let pages = stage.pages()?;
        let art = stage.art(&pages)?;
        let menu = match &self.front {
            Ok(front) => Some(Menu {
                front,
                data: self.data,
            }),
            Err(error) => {
                tracing::warn!("O opens no options screen: {error}");
                None
            }
        };
        let (mut steps_left, mut steps_run, mut era_movie, mut white_sheep) = (limit, 0, None, 0_u8);
        let mut loading = None;
        loop {
            if loading.is_none() {
                show_logo(self.window, self.pack, &self.front);
            }
            let opening = Opening {
                carried: self.carried,
                options: self.options,
                slot: Slot {
                    path: self.data.quicksave_path(),
                    level: index,
                },
                menu: menu.as_ref(),
                view,
            };
            let mut level = level_loop(
                &stage,
                stage.level_art(&art),
                (&mut *self.window, &mut *self.audio),
                opening,
                loading.take(),
            )?;
            let driver = self.driver.as_deref_mut();
            let steps = level.run(self.platform, &mut self.pace, steps_left, driver)?;
            level.wind_up(steps)?;
            self.options = level.options;
            steps_run += steps;
            steps_left = steps_left.map(|limit| limit.saturating_sub(steps));
            if let Some(state) = level.loading.take() {
                self.carried = level.game.carried;
                loading = Some(*state);
                tracing::info!("the level is set up again for the quicksave");
                continue;
            }
            self.carried = level.game.carried();
            white_sheep = white_sheep.wrapping_add(level.game.world.white_sheep_made());
            era_movie = level.game.world.script().era_movie().or(era_movie);
            if !level.game.ended.is_some_and(|end| end.replay) {
                return Ok(played(
                    &level.game,
                    (era_movie, white_sheep),
                    self.carried.parts_built,
                    steps_run,
                ));
            }
            tracing::info!("the level is played again from its set-up");
        }
    }
}

/// Shows the front end's loading logo, `llogo.raw` of `pack`, in `window` while a level is
/// read, a play again included, in the colours of `front`. A missing item, one that is not
/// 640 × 480, or front end data that did not parse leaves the screen black with a warning, as
/// a failed load does. The logo's palette stays apart from the level's.
fn show_logo(window: &mut Window, pack: &Pack<'_>, front: &Result<FrontAssets<'_>, Box<dyn Error>>) {
    let logo = pack
        .item(Chunk::FrontEndBitmaps, FrontEndBitmap::LoadingLogo.index())
        .ok_or_else(|| "the item is missing".to_owned())
        .and_then(|item| IndexedImage::screen(item).map_err(|error| error.to_string()));
    let colours = front
        .as_ref()
        .map(|front| front.palette)
        .map_err(ToString::to_string);
    let shown = screen_size(window).and_then(|()| match (logo, colours) {
        (Ok(logo), Ok(palette)) => window.show(logo.pixels(), &palette),
        (Err(error), _) | (_, Err(error)) => {
            tracing::warn!("no logo while the level loads: {error}");
            window.show(&BLACK_PICTURE, &[[0; 3]; 256])
        }
    });
    if let Err(error) = shown {
        tracing::warn!("the logo is not shown: {error}");
    }
}

impl Loop<'_> {
    /// Ends a level loop that ran `steps`: the screen goes black, every sound stops and the
    /// log says how the run ended.
    fn wind_up(&mut self, steps: u64) -> Result<(), Box<dyn Error>> {
        show_black(&mut *self.window)?;
        self.audio.stop_every_sound();
        self.log_run(steps);
        Ok(())
    }
}

/// Shows a screen of colour 0 under a black palette, as the set-up leaves it just before the
/// level loop and the level loop as it ends.
fn show_black(window: &mut Window) -> Result<(), Box<dyn Error>> {
    screen_size(window)?;
    Ok(window.show(&BLACK_PICTURE, &[[0; 3]; 256])?)
}

/// Leaves the models and pictures of `tables` as the set-up of `level` does: the faces the
/// set-up changes, then the chrome, whose sorted face lists it gives.
fn set_up_models(tables: &mut LevelTables, level: &Level<'_>) -> Chromed {
    tt_world::faces::set_up(&mut tables.models, &mut tables.pictures);
    Chromed::set_up(&mut tables.models, &level.players)
}

/// How the level `game` played came out, with the era movie and the white sheep of every
/// try, the things built since the game started and the steps run.
fn played(
    game: &Game<'_>,
    (era_movie, white_sheep): (Option<u8>, u8),
    parts_built: u16,
    steps: u64,
) -> Played {
    Played {
        winner: game.ended.and_then(|end| end.winner),
        era_movie,
        result: (game.world.score(), game.world.script().clock().0),
        tally: tally(&game.world, white_sheep, parts_built),
        steps,
        stopped: game.ended.is_none(),
        cheated: game.world.cheat_mode().is_on(),
    }
}

/// What the score sheet reads at the level's end: the world's tally, the white sheep of every
/// try since the front end last ran (playing again does not clear them), and 50 for each thing
/// built since the game started.
fn tally(world: &tt_world::World, white_sheep: u8, parts_built: u16) -> tt_front::Tally {
    const PART_POINTS: u32 = 50;
    let found = world.tally();
    tt_front::Tally {
        hopper: found.hopper,
        white_sheep: u16::from(white_sheep),
        sheep: found.sheep,
        parts: PART_POINTS * u32::from(parts_built),
        tanks: found.tanks,
    }
}

/// `colours`, as a palette's display colours, in the window's palette.
///
/// # Errors
///
/// When there are other than 256 colours.
pub(super) fn display_palette(colours: &[[u8; 3]]) -> Result<Palette, Box<dyn Error>> {
    Ok(colours
        .try_into()
        .map_err(|_| "the palette does not hold 256 colours")?)
}
