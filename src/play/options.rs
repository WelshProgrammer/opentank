//! The game options as opentank offers them: the choices the options screen shows
//! after its sound switches, what each does when it is taken, and the options screen opened
//! over a level with O.

use std::error::Error;

use tt_front::{Choice, FrontEnd, Outcome, Request};
use tt_platform::{Display, Event, Key, Palette, Platform, Scaling, Window};
use tt_render::Order;
use tt_world::local::keys::ModifierKeys;

use super::clock::Speed;
use super::front::{self, FrontAssets, Left, Reading, wait_for_pass};
use super::input::{Held, Keys};
use super::ui_scale::{self, UiScale};
use super::zoom::ZoomLimit;
use super::{Loop, Pace, screen_size, switch_full_screen};
use crate::data::Data;

#[cfg(test)]
mod tests;

/// The settings the options screen changes besides the sound's, as a run holds them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) struct Options {
    /// How fast a level runs.
    pub(super) speed: Speed,
    /// The order a level's frames are drawn in.
    pub(super) order: Order,
    /// The window's scale, full screen and scaling, as `opentank.toml` takes them: the full
    /// screen is the window's once Alt+Enter or the options screen switched it.
    pub(super) display: Display,
    /// The size of a level's picture against the window's.
    pub(super) ui_scale: UiScale,
    /// How far the mouse wheel zooms a level out.
    pub(super) zoom_limit: ZoomLimit,
}

/// The settings the options screen offers after its sound switches, in the order it shows
/// them: the speed, the draw order and the UI scale in the left column, then the window's
/// scale, full screen, scaling and zoom limit in the right column. A setting's place in that
/// order is the number of its choice.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Setting {
    Speed,
    DrawOrder,
    UiScale,
    WindowScale,
    FullScreen,
    Scaling,
    ZoomLimit,
}

impl Setting {
    /// Every setting, in the order the screen shows them.
    pub(super) const ALL: [Self; 7] = [
        Self::Speed,
        Self::DrawOrder,
        Self::UiScale,
        Self::WindowScale,
        Self::FullScreen,
        Self::Scaling,
        Self::ZoomLimit,
    ];

    /// The setting of choice number `choice`, `None` past the last.
    pub(super) fn of_choice(choice: usize) -> Option<Self> {
        Self::ALL.get(choice).copied()
    }

    /// The number of the setting's choice.
    pub(super) fn choice(self) -> usize {
        self as usize
    }

    /// The choice the options screen offers for the setting in `options`, shown in `window`.
    /// The scales run from 1 to the largest at which the window fits the desktop, the UI
    /// scales from automatic and 1 to the largest at which the window's output holds 640 by
    /// 480, and the zoom limits from 1 to 3 by quarters.
    fn offered(self, options: &Options, window: &Window) -> Choice {
        let upper = |name: &str| name.to_uppercase();
        match self {
            Self::Speed => choice(
                "SPEED",
                SPEEDS.map(|speed| upper(speed.name())),
                position(&SPEEDS, &options.speed),
                "GAME PLAY SPEED",
            ),
            Self::DrawOrder => choice(
                "DRAW ORDER",
                ORDERS.map(|order| upper(order.name())),
                position(&ORDERS, &options.order),
                "SEE MANUAL",
            ),
            Self::UiScale => choice(
                "UI SCALE",
                ["AUTO".to_owned()]
                    .into_iter()
                    .chain((1..=largest_ui_scale(window)).map(|scale| scale.to_string())),
                ui_scale_shown(options, window),
                "RATIO UI TO SCREEN",
            ),
            Self::WindowScale => choice(
                "WINDOW SCALE",
                (1..=largest_scale(window)).map(|scale| scale.to_string()),
                scale_shown(options, window),
                "SIZE OF THE WINDOW",
            ),
            Self::FullScreen => choice(
                "FULL SCREEN",
                ["OFF".to_owned(), "ON".to_owned()],
                usize::from(window.is_full_screen()),
                "FULL SCREEN OR WINDOW",
            ),
            Self::Scaling => choice(
                "SCALING",
                SCALINGS.map(|scaling| upper(scaling.name())),
                position(&SCALINGS, &window.scaling()),
                "SHARP OR SMOOTH PIXELS",
            ),
            Self::ZoomLimit => choice(
                "ZOOM LIMIT",
                ZoomLimit::all().map(ZoomLimit::name),
                ZoomLimit::all()
                    .position(|limit| limit == options.zoom_limit)
                    .unwrap_or(0),
                "# OF ZOOMS STOPS",
            ),
        }
    }
}

/// The values of the speed, the draw order and the scaling, in the order the screen shows
/// them.
const SPEEDS: [Speed; 3] = [Speed::Slow, Speed::Normal, Speed::Fast];
const ORDERS: [Order; 2] = [Order::Depth, Order::Original];
const SCALINGS: [Scaling; 2] = [Scaling::Integer, Scaling::Smooth];

/// The largest scale offered when SDL cannot say how large the desktop is.
const SCALE_WITHOUT_DESKTOP: u32 = 4;

/// A choice named `name` of `values`, at `chosen`, with `help` for the status bar.
fn choice(name: &str, values: impl IntoIterator<Item = String>, chosen: usize, help: &str) -> Choice {
    Choice {
        name: name.to_owned(),
        values: values.into_iter().collect(),
        chosen,
        help: help.to_owned(),
    }
}

fn position<T: PartialEq>(values: &[T], value: &T) -> usize {
    values.iter().position(|each| each == value).unwrap_or(0)
}

/// The choices the options screen offers for `options`, shown in `window`, one for each
/// [`Setting`] in its order.
pub(super) fn choices(options: &Options, window: &Window) -> Vec<Option<Choice>> {
    Setting::ALL
        .into_iter()
        .map(|setting| Some(setting.offered(options, window)))
        .collect()
}

/// The largest window scale the options screen offers in `window`: the largest that fits
/// the desktop.
fn largest_scale(window: &Window) -> u32 {
    window.largest_scale().unwrap_or(SCALE_WITHOUT_DESKTOP).max(1)
}

/// The scale box's value for `options` in `window`: the scale, held between 1 and the
/// largest that fits the desktop, less 1.
fn scale_shown(options: &Options, window: &Window) -> usize {
    usize::try_from(options.display.scale.clamp(1, largest_scale(window)) - 1).unwrap_or(0)
}

/// The largest UI scale the options screen offers in `window`.
fn largest_ui_scale(window: &Window) -> u32 {
    window.output_size().map_or(1, ui_scale::largest)
}

/// The UI scale box's value for `options` in `window`: 0 for automatic, and otherwise the
/// scale, held to the largest offered.
fn ui_scale_shown(options: &Options, window: &Window) -> usize {
    match options.ui_scale {
        UiScale::Auto => 0,
        UiScale::Whole(scale) => usize::try_from(scale.clamp(1, largest_ui_scale(window))).unwrap_or(1),
    }
}

/// Sets `setting` to `value` in `options`, and in `window` too for the scale, the full screen
/// and the scaling. When the window cannot take the value, that is a warning, and the value
/// the window kept is given back for the choice's box to show.
pub(super) fn apply(
    options: &mut Options,
    window: &mut Window,
    (setting, value): (Setting, usize),
) -> Option<usize> {
    match setting {
        Setting::Speed => options.speed = SPEEDS.get(value).copied().unwrap_or_default(),
        Setting::DrawOrder => options.order = ORDERS.get(value).copied().unwrap_or_default(),
        Setting::ZoomLimit => options.zoom_limit = ZoomLimit::all().nth(value).unwrap_or_default(),
        Setting::UiScale => {
            options.ui_scale = match u32::try_from(value) {
                Ok(0) | Err(_) => UiScale::Auto,
                Ok(scale) => UiScale::Whole(scale),
            };
        }
        Setting::WindowScale => {
            let asked = u32::try_from(value + 1).unwrap_or(1);
            match window.set_scale(asked) {
                Ok(taken) => {
                    options.display.scale = asked;
                    tracing::info!("window scale: {taken}");
                }
                Err(error) => {
                    tracing::warn!("the window keeps its size: {error}");
                    return Some(scale_shown(options, window));
                }
            }
        }
        Setting::FullScreen => {
            if (value == 1) != window.is_full_screen() {
                switch_full_screen(window, &mut options.display);
            }
            let on = window.is_full_screen();
            if (value == 1) != on {
                tracing::warn!("the window stays {}", if on { "full screen" } else { "a window" });
                return Some(usize::from(on));
            }
        }
        Setting::Scaling => {
            let scaling = SCALINGS.get(value).copied().unwrap_or_default();
            match window.set_scaling(scaling) {
                Ok(()) => {
                    options.display.scaling = scaling;
                    tracing::info!("scaling: {}", scaling.name());
                }
                Err(error) => {
                    tracing::warn!("the scaling is not changed: {error}");
                    return Some(position(&SCALINGS, &window.scaling()));
                }
            }
        }
    }
    None
}

/// What a level needs to open the options screen: the front end's data and the folder the
/// settings are written to.
#[derive(Debug, Clone, Copy)]
pub(super) struct Menu<'a> {
    pub(super) front: &'a FrontAssets<'a>,
    pub(super) data: &'a Data,
}

/// The options screen open over a level.
pub(super) struct Open<'a> {
    front: FrontEnd<'a>,
    reading: Reading,
    palette: Palette,
    data: &'a Data,
    /// Whether the system's cursor was shown as the screen opened.
    cursor_shown: bool,
}

/// The middle of the picture, where the options screen's pointer starts.
const MIDDLE: (i32, i32) = (320, 240);

impl<'a> Loop<'a> {
    /// O: runs the options screen over the level, a pass every 20 ms, until it is left or the
    /// window is closed. While it is open no step runs and nothing is counted, but the sound is
    /// fed. Its changes take effect at once, and leaving it writes the settings. `false` when
    /// the window is closed.
    ///
    /// # Errors
    ///
    /// When the window cannot be shown.
    pub(super) fn run_menu(
        &mut self,
        platform: &mut Platform,
        pace: &mut Pace,
    ) -> Result<bool, Box<dyn Error>> {
        let Some(mut open) = self.open_menu() else {
            return Ok(true);
        };
        let _screen = tracing::info_span!("screen", screen = ?open.front.screen()).entered();
        let started = pace.now();
        let mut next = started;
        let shown = loop {
            let now = pace.millis_since(started);
            let mut closed = false;
            while let Some(event) = platform.poll_event() {
                closed |= !self.menu_event(&mut open, event, now);
            }
            if closed {
                break false;
            }
            open.reading.repeat(now);
            if !self.menu_pass(&mut open, now)? {
                break true;
            }
            next = wait_for_pass(pace, next);
        };
        self.close_menu(&open)?;
        Ok(shown)
    }

    /// Opens the options screen, with the front end's own pointer in the middle of the
    /// picture, the system's cursor hidden and the mouse given back to the system. The level's
    /// sound is held, so its speech and streams stand still while the screen's sounds play on
    /// a channel of their own. A pause's silenced effects come back so those sounds are heard.
    /// The music carries on untouched.
    pub(super) fn open_menu(&mut self) -> Option<Open<'a>> {
        let menu = self.menu?;
        let config = front::sound_config(self.audio.settings());
        let choices = choices(&self.options, self.window);
        let shared = menu.front;
        let front = FrontEnd::options(shared.assets.clone(), shared.colours.clone(), config, choices, 0);
        let open = Open {
            front,
            reading: Reading::at(MIDDLE),
            palette: shared.palette,
            data: menu.data,
            cursor_shown: self.window.is_cursor_shown(),
        };
        for result in [
            screen_size(self.window),
            self.window.grab_mouse(false),
            self.window.show_cursor(false),
            self.window.warp_mouse(320.5, 240.5),
        ] {
            if let Err(error) = result {
                tracing::warn!("the mouse is not given to the options screen: {error}");
            }
        }
        self.audio.hold_level(true);
        if self.game.pause.is_paused() {
            self.audio.hear_effects();
        }
        tracing::info!("the options screen opens over the level");
        Some(open)
    }

    /// Takes `event` for the options screen, `now` milliseconds after it opened: O leaves
    /// it as its exit does. `false` when the window is closed.
    pub(super) fn menu_event(&mut self, open: &mut Open<'_>, event: Event, now: u64) -> bool {
        if let Event::KeyDown {
            key: Key::O,
            repeat: false,
            ..
        } = event
        {
            open.front.close_options();
            return true;
        }
        let full_screen = self.window.is_full_screen();
        let kept = open
            .reading
            .take(event, (&mut *self.window, &mut self.options.display), now);
        if self.window.is_full_screen() != full_screen {
            open.front.set_chosen(
                Setting::FullScreen.choice(),
                usize::from(self.window.is_full_screen()),
            );
        }
        kept
    }

    /// One pass of the options screen at `now` milliseconds: its input, what it asks for,
    /// and the picture shown. `false` once it is left.
    ///
    /// # Errors
    ///
    /// When the window cannot be shown.
    pub(super) fn menu_pass(&mut self, open: &mut Open<'_>, now: u64) -> Result<bool, Box<dyn Error>> {
        let outcome = open.reading.pass(&mut open.front, now, None);
        for request in open.front.take_requests() {
            self.menu_request(request, (&mut open.front, open.data));
        }
        front::show_pass(self.window, self.audio, (&mut open.front, &open.palette))?;
        Ok(outcome != Outcome::Close)
    }

    /// Does what the options screen asked for as [`front::carry_out`] does, and holds the
    /// zoom and the draw order to the options a choice left. The music, the movies, the key
    /// ring and the pointer are the front end's alone.
    fn menu_request(&mut self, request: Request, (front, data): (&mut FrontEnd<'_>, &Data)) {
        let shared = (&mut *self.audio, &mut self.options, &mut *self.window);
        match front::carry_out(request, shared, (front, data)) {
            Left::Chosen => {
                self.zoom.hold(self.options.zoom_limit);
                self.frame.set_order(self.options.order);
            }
            Left::Nothing | Left::Music(_) | Left::Movie(_) | Left::EmptyKeyRing | Left::WarpPointer(..) => {}
        }
    }

    /// Closes the options screen. Every key, button and movement the level had taken is
    /// dropped, so nothing pressed before or during the screen reaches a step. The mouse is
    /// held again, the cursor shown as it was, the level's sound let go, a pause's silence put
    /// back and the level's last picture shown. A screen sound still playing carries on on its
    /// own channel, which the level never reads.
    ///
    /// # Errors
    ///
    /// When the window cannot be shown.
    pub(super) fn close_menu(&mut self, open: &Open<'_>) -> Result<(), Box<dyn Error>> {
        self.keys = Held::default();
        self.game.added = Keys::empty();
        self.queue.clear();
        self.modifiers = ModifierKeys::empty();
        self.frame.set_order(self.options.order);
        if let Err(error) = self.window.show_cursor(open.cursor_shown) {
            tracing::warn!("the system's cursor is not put back: {error}");
        }
        self.hold_mouse();
        if self.game.carried.cursor_mode
            && let Err(error) = self.window.warp_mouse(self.cursor.0, self.cursor.1)
        {
            tracing::warn!("the cursor is not put back: {error}");
        }
        self.audio.hold_level(false);
        if self.game.pause.is_paused() {
            self.audio.pause();
        }
        tracing::info!("the options screen closes");
        let layout = tt_render::Layout::of(&self.surface);
        self.window
            .set_picture_size(u32::from(layout.width()), u32::from(layout.height()))?;
        self.window.show(&self.picture, self.palette)?;
        Ok(())
    }
}
