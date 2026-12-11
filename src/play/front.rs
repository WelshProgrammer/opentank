//! The front end of the game: its passes every 20 milliseconds in the window, the
//! levels it starts and what it asks to be played.

use std::error::Error;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use tt_formats::kali::{Chunk, Language, Pack};
use tt_formats::palette::Palette as Colours;
use tt_formats::sound::MenuMusic;
use tt_front::{Assets, Config, FrontEnd, Input, LevelEnd, Movie, Outcome, Request, Screen, Storage};
use tt_platform::{Display, Event, Key, MouseButton, Palette, Window};
use tt_world::local::keys::{KeyCode, KeyQueue, ModifierKeys};
use tt_world::{LOCAL_PLAYER, Setting};

use super::config;
use super::options::{self, Options};
use super::session::{Driver, display_palette};
use super::{Audio, Pace, Session, is_alt_enter, modifier_key, screen_size, switch_full_screen};
use crate::data::Data;

mod movie;
#[cfg(test)]
mod script;
#[cfg(test)]
mod tests;

/// The time from the start of one pass to the start of the next.
pub(super) const PASS: Duration = Duration::from_millis(20);

/// When the pass after the one due at `next` falls due: a [`PASS`] after `next`, or `now` when
/// that time is more than a pass ago. Passes that fell behind are dropped, so they never run
/// back to back.
fn next_pass(next: Instant, now: Instant) -> Instant {
    let due = next + PASS;
    if due + PASS < now { now } else { due }
}

/// Sleeps until the pass after the one due at `next` falls due, and gives that time. Events
/// that come meanwhile wait for the pass. If they could start one early, a moving mouse would
/// run passes as fast as its events come, then leave the loop asleep once it stopped, with
/// nothing drawn and the sound run dry.
pub(super) fn wait_for_pass(pace: &mut Pace, next: Instant) -> Instant {
    let now = pace.now();
    let due = next_pass(next, now);
    pace.sleep(due.saturating_duration_since(now));
    due
}

/// The movies the game's main plays before the front end, each with whether
/// the frame is drawn round it.
const OPENING_MOVIES: [(Movie, bool); 3] = [
    (Movie::Inter, false),
    (Movie::DmaMan, false),
    (Movie::Intro, true),
];

/// The language of the text, the `DLANG` the disc's `tank.ini` gives. The pack's other text
/// chunks are empty, so the original stops at its first text load with any other `DLANG` of 0
/// or more. The loose files the language's suffix names are not needed: the pack holds them.
pub(super) const LANGUAGE: Language = Language::UsEnglish;

/// The front end's data, its colours and the palette the window shows them in, read once for
/// a run and lent to the front end and to the options screen a level opens with O. The
/// colours are [`Chunk::FrontEndPalette`], as in the original.
#[derive(Debug, Clone)]
pub(super) struct FrontAssets<'p> {
    pub(super) assets: Assets<'p>,
    pub(super) colours: Vec<[u8; 3]>,
    pub(super) palette: Palette,
}

impl<'p> FrontAssets<'p> {
    /// The front end's data and colours from `pack`.
    ///
    /// # Errors
    ///
    /// When the front end's data or its colours do not parse.
    pub(super) fn read(pack: &Pack<'p>) -> Result<Self, Box<dyn Error>> {
        let assets = Assets::read(pack, LANGUAGE.chunk())?;
        let colours = pack
            .parse_item::<Colours>(Chunk::FrontEndPalette, 0)?
            .to_display();
        let palette = display_palette(&colours)?;
        Ok(Self {
            assets,
            colours,
            palette,
        })
    }
}

/// What the front end reads from the window between passes.
#[derive(Debug, Default)]
pub(super) struct Reading {
    /// The pointer and the mouse's buttons, as last seen with the pointer on the picture.
    pointer: (i32, i32),
    buttons: (bool, bool),
    /// The buttons as they are now, wherever the pointer is.
    mouse: (bool, bool),
    on_picture: bool,
    /// The F and G keys, which hold the buttons too.
    letters: (bool, bool),
    queue: KeyQueue,
    modifiers: ModifierKeys,
    /// The window regained focus since the last pass.
    focus_gained: bool,
    /// The window has lost the focus and not regained it.
    unfocused: bool,
}

impl Reading {
    /// A reading with the pointer at `pointer` on the picture and nothing held.
    pub(super) fn at(pointer: (i32, i32)) -> Self {
        Self {
            pointer,
            on_picture: true,
            ..Self::default()
        }
    }

    /// Takes the window's events, `now` milliseconds in, and shows `front` the full screen
    /// that Alt+Enter left. `false` when the user asks to quit.
    fn take_events(&mut self, session: &mut Session<'_, '_>, front: &mut FrontEnd<'_>, now: u64) -> bool {
        let full_screen = session.window.is_full_screen();
        let mut open = true;
        while let Some(event) = session.platform.poll_event() {
            open = self.take(event, (&mut *session.window, &mut session.options.display), now);
            if !open {
                break;
            }
        }
        if session.window.is_full_screen() != full_screen {
            front.set_chosen(
                options::Setting::FullScreen.choice(),
                usize::from(session.window.is_full_screen()),
            );
        }
        self.repeat(now);
        open
    }

    /// The key held last repeats when it is due, `now` milliseconds in, once a pass.
    pub(super) fn repeat(&mut self, now: u64) {
        self.queue.poll(now);
    }

    /// Takes `event` from `window`, `now` milliseconds in. Alt+Enter switches the full
    /// screen, which `display` takes. `false` when the user asks to quit.
    pub(super) fn take(
        &mut self,
        event: Event,
        (window, display): (&mut Window, &mut Display),
        now: u64,
    ) -> bool {
        match event {
            Event::Quit => return false,
            Event::KeyDown {
                key, repeat: false, ..
            } if is_alt_enter(window, key) => switch_full_screen(window, display),
            Event::KeyDown {
                key,
                place,
                repeat: false,
            } => {
                self.set_letter(key, true);
                self.modifiers.insert(modifier_key(key, place));
                let code = place.scan_code().map_or(KeyCode::Other, KeyCode::of_scan);
                self.queue.press(key.0, code, now);
            }
            Event::KeyUp { key, place } => {
                self.set_letter(key, false);
                self.modifiers.remove(modifier_key(key, place));
                self.queue.release(key.0);
            }
            Event::MouseMoved { x, y, .. } => self.move_to(window.picture_point(x, y)),
            Event::FocusGained => {
                self.focus_gained = true;
                self.unfocused = false;
            }
            Event::FocusLost => self.unfocused = true,
            Event::MouseDown(button) => self.set_button(button, true),
            Event::MouseUp(button) => self.set_button(button, false),
            _ => {}
        }
        true
    }

    fn set_letter(&mut self, key: Key, down: bool) {
        match key {
            Key::F => self.letters.0 = down,
            Key::G => self.letters.1 = down,
            _ => {}
        }
    }

    fn set_button(&mut self, button: MouseButton, down: bool) {
        match button {
            MouseButton::First => self.mouse.0 = down,
            MouseButton::Second => self.mouse.1 = down,
            MouseButton::Other => {}
        }
    }

    /// The pointer moved to `point` of the picture. A point off the picture is dropped.
    #[expect(
        clippy::cast_possible_truncation,
        reason = "a point on the picture is within 640 by 480"
    )]
    fn move_to(&mut self, point: Option<(f32, f32)>) {
        let on = point.filter(|(x, y)| (0.0..640.0).contains(x) && (0.0..480.0).contains(y));
        self.on_picture = on.is_some();
        if let Some((x, y)) = on {
            self.pointer = (x.floor() as i32, y.floor() as i32);
        }
    }

    /// The pass's input: the pointer and the buttons, kept as they
    /// were while the pointer is off the picture, with F and G holding the buttons.
    pub(super) fn input(&mut self) -> Input {
        if self.on_picture {
            self.buttons = self.mouse;
        }
        Input {
            pointer: self.pointer,
            left: self.buttons.0 || self.letters.0,
            right: self.buttons.1 || self.letters.1,
        }
    }

    /// One whole key code off the ring.
    pub(super) fn key(&mut self) -> Option<u16> {
        self.queue
            .take(self.modifiers)
            .and_then(tt_world::local::keys::Taken::whole)
    }

    /// One pass of `front`, `now` milliseconds in, with the input and the keys read since the
    /// pass before, or the input `driver` gives in place of the first. Gives how the pass came
    /// out; its requests wait in `front`.
    pub(super) fn pass(
        &mut self,
        front: &mut FrontEnd<'_>,
        now: u64,
        driver: Option<&mut (dyn Driver + '_)>,
    ) -> Outcome {
        let input = self.input();
        let input = driver
            .and_then(|driver| driver.front_input(front.screen()))
            .unwrap_or(input);
        front.pass(input, &mut || self.key(), now)
    }
}

/// Shows the picture of `front` in `window`, at the original's 640 by 480, in `palette`, and
/// feeds `audio`, as each pass of the front end and of the options screen ends.
///
/// # Errors
///
/// When the window cannot be shown.
pub(super) fn show_pass(
    window: &mut Window,
    audio: &mut Audio,
    (front, palette): (&mut FrontEnd<'_>, &Palette),
) -> Result<(), Box<dyn Error>> {
    screen_size(window)?;
    window.show(front.picture(), palette)?;
    audio.feed();
    Ok(())
}

/// Plays `movie`'s transcode in the middle of the screen, with the frame round it when
/// `framed`, until it ends or Enter, Escape or Space is pressed, key repeats included. A
/// movie the disc lacks, or one with no transcode, is skipped, as the original skips a movie
/// it cannot play. Each 20 ms counts against `limit` in `run`. `false` when the window is
/// closed.
fn show_movie(
    session: &mut Session<'_, '_>,
    (movie, framed): (Movie, bool),
    place: &str,
    run: (&mut u64, Option<u64>),
) -> Result<bool, Box<dyn Error>> {
    let (number, name) = (movie.raw(), movie.name());
    let _movie = tracing::info_span!("movie", number, name, place).entered();
    let file = format!("{name}.avi");
    let path = session.data.movie_folder().join(&file);
    if !path.is_file() {
        tracing::info!(
            "movie {number} ({name}) {place} is not played: {} has no movie",
            path.display()
        );
        return Ok(true);
    }
    let transcode = session.data.transcode_folder().join(&file);
    let frame = framed.then(|| session.data.frame_path());
    tracing::info!("movie {number} ({name}) {place}");
    Ok(match movie::play(session, (&transcode, frame.as_deref()), run)? {
        Some(movie::Ended::Over) => true,
        Some(movie::Ended::Closed) => false,
        None => {
            tracing::info!(
                "movie {number} ({name}) {place} is not played: {} has no transcode",
                transcode.display()
            );
            true
        }
    })
}

/// The keys that end a movie early.
const ENDS_MOVIE: [Key; 4] = [Key::RETURN, Key::KP_ENTER, Key::ESCAPE, Key::SPACE];

/// The log's span of the front end screen that is up.
struct ScreenSpan(Screen, tracing::Span);

impl ScreenSpan {
    fn of(screen: Screen) -> Self {
        Self(screen, tracing::info_span!("screen", screen = ?screen))
    }

    /// Runs `pass` of `front` in the span of its screen, then moves to the screen it left up.
    fn pass<T>(&mut self, front: &mut FrontEnd<'_>, pass: impl FnOnce(&mut FrontEnd<'_>) -> T) -> T {
        let done = self.1.in_scope(|| pass(front));
        if front.screen() != self.0 {
            *self = Self::of(front.screen());
        }
        done
    }
}

/// Runs the front end, and each level it starts, until the window is closed, the game quits
/// or `limit` passes and level steps have run. Quitting or closing the window stops every
/// sound at once and saves the settings ([`config::save`]). Without the window's focus no
/// pass runs and nothing is drawn, as in the original, with two exceptions: the score sheet
/// keeps counting, and the sound plays on. A level's options screen hands its changes back.
/// A run with `--cheats` forces cheat mode on the front end's game
/// ([`FrontEnd::force_cheats`]), and a level starts in cheat mode when the game has cheated
/// ([`FrontEnd::has_cheated`]).
///
/// # Errors
///
/// When the front end's data does not parse, the window cannot be shown, or a level does
/// not load.
pub fn run(session: &mut Session<'_, '_>, limit: Option<u64>) -> Result<(), Box<dyn Error>> {
    let FrontAssets {
        assets,
        colours,
        mut palette,
    } = session.front.as_ref().map_err(ToString::to_string)?.clone();
    let mut run = 0_u64;
    for movie in OPENING_MOVIES {
        if !show_movie(session, movie, "before the front end", (&mut run, limit))? {
            write_settings(session);
            return Ok(());
        }
    }
    let started = session.pace.now();
    let files = Files(session.data.folder());
    let config = sound_config(session.audio.settings());
    let mut front = FrontEnd::new(assets, colours, config, Box::new(files), 0);
    front.set_choices(options::choices(&session.options, session.window));
    if session.carried.cheats {
        front.force_cheats();
    }
    let mut reading = Reading::default();
    show_pointer(session, false);
    let mut quit = false;
    let mut next = session.pace.now();
    let mut screen = ScreenSpan::of(front.screen());
    while limit.is_none_or(|limit| run < limit) {
        let now = session.pace.millis_since(started);
        if !reading.take_events(session, &mut front, now) {
            quit = true;
            break;
        }
        if reading.unfocused && !front.is_sheet_counting() {
            next = wait_for_focus(session);
            continue;
        }
        session.audio.menus_pass();
        if std::mem::take(&mut reading.focus_gained) {
            front.regain_focus();
        }
        let driver = session.driver.as_deref_mut();
        let outcome = screen.pass(&mut front, |front| reading.pass(front, now, driver));
        run += 1;
        for request in front.take_requests() {
            quit |= !carry_out_in_front(session, (&mut reading, &mut front), request, (&mut run, limit))?;
        }
        if let (colours, true) = front.palette() {
            palette = display_palette(colours)?;
        }
        if quit {
            break;
        }
        if session.driver.as_deref().is_some_and(Driver::finished) {
            break;
        }
        show_pass(session.window, session.audio, (&mut front, &palette))?;
        match outcome {
            Outcome::Stay | Outcome::Close => {}
            Outcome::Quit => {
                quit = true;
                break;
            }
            Outcome::Start { mode, level } => {
                let index = mode.level_index(level);
                tracing::info!("the front end starts level {level} of {mode:?}, level {index} of the pack");
                reading.queue.clear();
                let remaining = limit.map(|limit| limit.saturating_sub(run));
                session.carried.setting = Setting::of_tough(front.is_tough());
                session.carried.cheats = front.has_cheated();
                let played = session.play_level(index, remaining, None)?;
                run += played.steps;
                if played.stopped {
                    quit = remaining.is_none_or(|remaining| played.steps < remaining);
                    break;
                }
                reading.queue.clear();
                show_pointer(session, false);
                front.set_sound(&sound_config(session.audio.settings()));
                front.set_choices(options::choices(&session.options, session.window));
                let end = LevelEnd {
                    won: played.winner == Some(LOCAL_PLAYER),
                    era_movie: played.era_movie,
                    score: played.result.0,
                    clock: played.result.1,
                    tally: played.tally,
                    cheated: played.cheated,
                };
                front.after_level(end, session.pace.millis_since(started));
                next = session.pace.now();
            }
        }
        next = wait_for_pass(&mut session.pace, next);
    }
    if quit {
        session.audio.stop_every_sound();
        write_settings(session);
    }
    Ok(())
}

/// The front end's settings from the sound's `settings`.
pub(super) fn sound_config(settings: tt_sound::Settings) -> Config {
    Config {
        language: LANGUAGE,
        music_volume: settings.music_volume,
        effects_volume: settings.effects_volume,
        music: settings.music,
        effects: settings.effects,
    }
}

/// One pass of the front end with the window out of focus: the sound is fed and nothing
/// else runs. Gives when the next pass is due.
fn wait_for_focus(session: &mut Session<'_, '_>) -> Instant {
    session.audio.feed();
    session.pace.wait(session.platform, PASS);
    session.pace.now()
}

/// The game's folder, as the front end reads and writes it. A name's folders are split at
/// `\` and the whole name taken in lower case, as the unpack writes the files; a folder
/// missing for a write is made.
#[derive(Debug)]
struct Files(PathBuf);

impl Files {
    fn path(&self, name: &str) -> PathBuf {
        self.0.join(name.to_lowercase().replace('\\', "/"))
    }
}

impl Storage for Files {
    fn read(&mut self, name: &str) -> Option<Vec<u8>> {
        std::fs::read(self.path(name)).ok()
    }

    fn write(&mut self, name: &str, bytes: &[u8]) {
        let path = self.path(name);
        let written = path
            .parent()
            .map_or(Ok(()), std::fs::create_dir_all)
            .and_then(|()| std::fs::write(&path, bytes));
        if let Err(error) = written {
            tracing::warn!("{} is not written: {error}", path.display());
        }
    }
}

/// The game's shutdown, and the game options left: the sound settings and the
/// run's options to `opentank.toml`.
fn write_settings(session: &Session<'_, '_>) {
    let kept = config::Config {
        sound: session.audio.settings(),
        options: session.options,
    };
    config::save(session.data, kept);
}

/// What [`carry_out`] leaves to its caller.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Left {
    /// The request is done.
    Nothing,
    /// A choice was taken, and the run's options may have changed.
    Chosen,
    /// [`Request::Music`].
    Music(MenuMusic),
    /// [`Request::Movie`].
    Movie(u8),
    /// [`Request::EmptyKeyRing`].
    EmptyKeyRing,
    /// [`Request::WarpPointer`].
    WarpPointer(i32, i32),
}

/// Carries out the requests the front end and a level's options screen share: sounds,
/// volumes and switches, choices, and writing the settings. When the window cannot take a
/// choice, `front` is shown the value kept. The rest is left to the caller.
pub(super) fn carry_out(
    request: Request,
    (audio, options, window): (&mut Audio, &mut Options, &mut Window),
    (front, data): (&mut FrontEnd<'_>, &Data),
) -> Left {
    match request {
        Request::Sound(number) => audio.front_end(number),
        Request::SoundUnlessPlaying(number) => audio.front_end_unless_playing(number),
        Request::MusicVolume(volume) => audio.set_music_volume(volume),
        Request::EffectsVolume(volume) => audio.set_effects_volume(volume),
        Request::MusicOn(on) => audio.set_music(on),
        Request::EffectsOn(on) => audio.set_effects(on),
        Request::Choose { choice, value } => {
            if let Some(setting) = options::Setting::of_choice(choice)
                && let Some(kept) = options::apply(options, window, (setting, value))
            {
                front.set_chosen(choice, kept);
            }
            return Left::Chosen;
        }
        Request::WriteSettings => config::save(
            data,
            config::Config {
                sound: audio.settings(),
                options: *options,
            },
        ),
        Request::Music(music) => return Left::Music(music),
        Request::Movie(number) => return Left::Movie(number),
        Request::EmptyKeyRing => return Left::EmptyKeyRing,
        Request::WarpPointer(x, y) => return Left::WarpPointer(x, y),
    }
    Left::Nothing
}

/// Does what the front end asked in `request`: what [`carry_out`] does, and the music, the
/// movie after a won level, the key ring and the pointer. `false` when the window is closed
/// during a movie.
fn carry_out_in_front(
    session: &mut Session<'_, '_>,
    (reading, front): (&mut Reading, &mut FrontEnd<'_>),
    request: Request,
    run: (&mut u64, Option<u64>),
) -> Result<bool, Box<dyn Error>> {
    let shared = (&mut *session.audio, &mut session.options, &mut *session.window);
    match carry_out(request, shared, (front, session.data)) {
        Left::Nothing | Left::Chosen => {}
        Left::Music(music) => session.audio.start_menu_music(music),
        Left::Movie(number) => {
            session.audio.shut_down();
            let open = match Movie::try_from(number) {
                Ok(movie) => show_movie(session, (movie, true), "after the won level", run),
                Err(error) => {
                    tracing::info!("no movie is played after the won level: {error}");
                    Ok(true)
                }
            };
            session.audio.open_again();
            return open;
        }
        Left::EmptyKeyRing => reading.queue.clear(),
        Left::WarpPointer(x, y) => warp_pointer(session, (x, y)),
    }
    Ok(true)
}

/// Puts the system's cursor on the middle of pixel `point` of the picture.
#[expect(
    clippy::cast_precision_loss,
    reason = "a point of the picture is within 640 by 480"
)]
fn warp_pointer(session: &mut Session<'_, '_>, (x, y): (i32, i32)) {
    if let Err(error) = session.window.warp_mouse(x as f32 + 0.5, y as f32 + 0.5) {
        tracing::warn!("the cursor is not put back: {error}");
    }
}

/// Gives the mouse back to the system, and hides the system's cursor or shows it. The front
/// end draws its own pointer, and the original hides the Windows cursor for it.
fn show_pointer(session: &mut Session<'_, '_>, on: bool) {
    if let Err(error) = session.window.grab_mouse(false) {
        tracing::warn!("the mouse is not given back: {error}");
    }
    if let Err(error) = session.window.show_cursor(on) {
        tracing::warn!("the system's cursor is not hidden: {error}");
    }
}
