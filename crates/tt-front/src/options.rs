//! The game options screen, which takes the place of the sound options screen: the two volume
//! sliders, the music and the effects switched on or off, and the choices the caller offers,
//! each a box that names its value. It is made of pieces of the disc's screens: the sound
//! options screen's background, sliders, animation and status bar, the load screen's slot boxes
//! and exit, and the fonts.

use tt_formats::frontend::{Item, ItemKind};
use tt_formats::panel::Place;
use tt_formats::text::units;

use crate::font::{FrontFont, TextStyle};
use crate::id;
use crate::key::{DOWN, ENTER, ESCAPE, LEFT, RIGHT, SPACE, UP};
use crate::picture::{self, HOVER};
use crate::sliders::{Slider, SliderPart};
use crate::{FrontEnd, Live, Request, Screen, draw};

/// The places of the boxes: five rows in each of two columns, the left column's first.
const ROWS: usize = 5;
const PLACES: usize = 2 * ROWS;
const COLUMNS: [u16; 2] = [44, 340];
const FIRST_ROW: u16 = 287;
const ROW_PITCH: u16 = 24;

/// The places of the music's and the effects' switches, the first two of the left column.
/// The caller's choices take the places after them.
const SOUND_PLACES: usize = 2;

/// Where the exit goes, between the columns.
const EXIT_AT: (u16, u16) = (303, 380);

/// How far down each slider moves from its place on the sound options screen: the music's,
/// the effects'.
const SLIDER_DROP: [i32; 2] = [18, -21];

/// The part of the sound options screen's background below the animation that is cleared to
/// its plain blue, the point that colour is taken from, and where the title's top is.
const CLEARED: (std::ops::Range<usize>, std::ops::Range<usize>) = (35..610, 160..417);
const PLAIN: (usize, usize) = (40, 200);
const TITLE_TOP: i32 = 162;

/// The strip left of the sliders their names are centred in.
const LABELS: std::ops::Range<i32> = 35..139;

/// How far an arrow, or Left and Right, moves a volume.
pub(crate) const VOLUME_STEP: u8 = 5;

/// The names of the two sound switches and of their values, and what the status bar says
/// of each.
const SOUND_NAMES: [&str; 2] = ["MUSIC", "EFFECTS"];
const SWITCH: [&str; 2] = ["OFF", "ON"];
const SOUND_HELP: [&str; 2] = ["MUSIC ON OR OFF", "EFFECTS ON OR OFF"];

/// A setting the options screen offers, shown in its box as `name: value`.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Choice {
    /// The setting's name, in capitals as the fonts have them.
    pub name: String,
    /// The names of its values, in the order a click steps through them.
    pub values: Vec<String>,
    /// The value it has.
    pub chosen: usize,
    /// What the status bar says while the pointer is over the box.
    pub help: String,
}

impl Choice {
    fn text(&self) -> Vec<u16> {
        let value = self.values.get(self.chosen).map_or("", String::as_str);
        units(&format!("{}: {value}", self.name))
    }
}

/// The id of box `place`: the first of the boxes' ids, then one for each place.
fn box_id(place: usize) -> u16 {
    id::OPTION_BOXES.start() + u16::try_from(place).unwrap_or(0)
}

/// The place of box `place`.
fn box_place(place: usize) -> Place {
    let row = u16::try_from(place % ROWS).unwrap_or(0);
    Place {
        x: COLUMNS[place / ROWS],
        y: FIRST_ROW + row * ROW_PITCH,
        w: 256,
        h: 20,
    }
}

/// Whether the screen leaves out the outside of `live`'s pictures: the boxes, the slider's
/// arrows and the exit, each taken from a screen that draws round it a dark rim of its own,
/// which the plain blue here lacks.
fn cut_out(live: &Live<'_>) -> bool {
    matches!(
        live.kind,
        ItemKind::Choice | ItemKind::SliderUp | ItemKind::SliderDown
    ) || live.id == id::SOUND_OPTIONS_EXIT
}

/// An item of the disc made live at `place` with `id`, showing its first picture.
fn moved<'a>(item: &Item<'a>, id: u16, place: Place) -> Live<'a> {
    Live {
        kind: item.kind,
        id,
        place,
        frames: item.frames,
        pictures: item.pictures.clone(),
        cut: Vec::new(),
        shown: picture::FIRST,
        text: Vec::new(),
    }
}

fn shifted(place: Place, down: i32) -> Place {
    Place {
        y: u16::try_from(i32::from(place.y) + down).unwrap_or(place.y),
        ..place
    }
}

impl<'a> FrontEnd<'a> {
    /// The choices the screen offers after the two sound switches, in the order of their
    /// places: the left column's last three rows, then the right column's five. A `None`
    /// leaves its place empty. A [`Request::Choose`] names a choice by its number here.
    pub fn set_choices(&mut self, choices: Vec<Option<Choice>>) {
        self.choices = choices;
        self.choices.truncate(PLACES - SOUND_PLACES);
        if self.screen == Screen::GameOptions {
            self.change_screen(Screen::GameOptions);
        }
    }

    /// Choice `choice` takes value `value`, as when the caller changed it some other way,
    /// with no request.
    pub fn set_chosen(&mut self, choice: usize, value: usize) {
        if let Some(Some(held)) = self.choices.get_mut(choice) {
            held.chosen = value;
            self.redraw_box(choice + SOUND_PLACES);
        }
    }

    /// The screen's items: the sound options screen's animation, status bar and sliders, each
    /// slider moved down by its drop, then the load screen's exit between the columns, then a
    /// box for each switch and choice. The tracks come last, as the sound options screen has
    /// them on its back list.
    fn options_items(&self) -> (Vec<Live<'a>>, usize) {
        let screen = |screen: Screen| self.assets.screens.get(screen.index()).and_then(Option::as_ref);
        let mut front = Vec::new();
        let mut back = Vec::new();
        if let Some(sound) = screen(Screen::SoundOptions) {
            for item in sound.front.iter().chain(&sound.back) {
                let drop = Slider::of(item.id).map(|(slider, _)| SLIDER_DROP[slider.index()]);
                match drop {
                    Some(drop) if item.kind == ItemKind::SliderTrack => {
                        back.push(moved(item, item.id, shifted(item.place, drop)));
                    }
                    Some(drop) => front.push(moved(item, item.id, shifted(item.place, drop))),
                    None if item.id == id::SOUND_OPTIONS_ANIMATION || item.id == id::STATUS_BAR => {
                        front.push(moved(item, item.id, item.place));
                    }
                    None => {}
                }
            }
        }
        if let Some(load) = screen(Screen::Load) {
            if let Some(exit) = load.front.iter().find(|item| item.id == id::LOAD_EXIT) {
                let place = Place {
                    x: EXIT_AT.0,
                    y: EXIT_AT.1,
                    ..exit.place
                };
                front.push(moved(exit, id::SOUND_OPTIONS_EXIT, place));
            }
            if let Some(slot) = load.front.iter().find(|item| item.id == *id::LOAD_SLOTS.start()) {
                for place in (0..PLACES).filter(|place| self.offers(*place)) {
                    let mut live = moved(slot, box_id(place), box_place(place));
                    live.kind = ItemKind::Choice;
                    front.push(live);
                }
            }
        }
        let count = front.len();
        front.extend(back);
        let dark = self.rim_shade();
        for live in front.iter_mut().filter(|live| cut_out(live)) {
            let size = (usize::from(live.place.w), usize::from(live.place.h));
            live.cut = live
                .pictures
                .iter()
                .map(|pixels| pixels.map(|pixels| draw::outside(pixels, size, &dark)))
                .collect();
        }
        (front, count)
    }

    /// Whether a colour lies outside a box's rim when the fill reaches it: colour 0, or a
    /// black, near-black or blue shade, whose red is at most half its brightest part. The
    /// red and yellow rims are not.
    fn rim_shade(&self) -> impl Fn(u8) -> bool + use<'_> {
        move |colour| {
            colour == 0
                || self
                    .palette
                    .get(usize::from(colour))
                    .is_some_and(|&[red, green, blue]| u16::from(red) * 2 <= u16::from(green.max(blue)))
        }
    }

    /// Whether box `place` holds a switch or a choice.
    fn offers(&self, place: usize) -> bool {
        place < SOUND_PLACES || matches!(self.choices.get(place - SOUND_PLACES), Some(Some(_)))
    }

    /// The sound options screen's background with everything below the animation cleared to
    /// its plain blue, the title centred under the animation in the head font and the sliders'
    /// names left of them in the plain font.
    pub(crate) fn options_background(&self) -> Vec<u8> {
        let Some(sound) = self
            .assets
            .screens
            .get(Screen::SoundOptions.index())
            .and_then(Option::as_ref)
        else {
            return Vec::new();
        };
        let mut pixels = sound.background.pixels.to_vec();
        let width = crate::WIDTH;
        if pixels.len() != width * crate::HEIGHT {
            return Vec::new();
        }
        let plain = pixels[PLAIN.1 * width + PLAIN.0];
        for row in CLEARED.1 {
            pixels[row * width + CLEARED.0.start..row * width + CLEARED.0.end].fill(plain);
        }
        let size = (width, crate::HEIGHT);
        let title = self.assets.string(Screen::GameOptions.title());
        let font = self.assets.font(FrontFont::Head);
        let x = i32::try_from(width / 2).unwrap_or(0) - i32::from(font.width(title) >> 1);
        draw::text(&mut pixels, size, font, (x, TITLE_TOP), title);
        let font = self.assets.font(FrontFont::Plain);
        for (slider, name) in [Slider::Music, Slider::Effects].into_iter().zip(SOUND_NAMES) {
            let Some(track) = sound
                .back
                .iter()
                .find(|item| Slider::of(item.id) == Some((slider, SliderPart::Track)))
            else {
                continue;
            };
            let place = shifted(track.place, SLIDER_DROP[slider.index()]);
            let name = units(name);
            let x = LABELS.start + (LABELS.end - LABELS.start) / 2 - i32::from(font.width(&name) >> 1);
            let y = i32::from(place.y) + i32::from(place.h >> 1) - (font.line_height() >> 1);
            draw::text(&mut pixels, size, font, (x, y), &name);
        }
        pixels
    }

    /// The options screen as it is entered: the items made, the screen composed with the
    /// boxes' text, and the sliders set up.
    pub(crate) fn enter_options(&mut self) {
        let (items, front) = self.options_items();
        self.items = items;
        self.front = front;
        self.compose();
        self.set_up_sliders();
    }

    /// Writes every box's text over its resting picture, as drawing the screen leaves them bare.
    pub(crate) fn write_boxes(&mut self) {
        for place in 0..PLACES {
            self.redraw_box(place);
        }
    }

    /// The text of box `place`.
    fn box_text(&self, place: usize) -> Option<Vec<u16>> {
        if place < SOUND_PLACES {
            let on = self.sound_on[place];
            return Some(units(&format!(
                "{}: {}",
                SOUND_NAMES[place],
                SWITCH[usize::from(on)]
            )));
        }
        self.choices.get(place - SOUND_PLACES)?.as_ref().map(Choice::text)
    }

    /// What the status bar says of box `place`.
    pub(crate) fn box_help(&self, id: u16) -> Option<Vec<u16>> {
        let place = usize::from(id.checked_sub(*id::OPTION_BOXES.start())?);
        if place < SOUND_PLACES {
            return Some(units(SOUND_HELP[place]));
        }
        Some(units(&self.choices.get(place - SOUND_PLACES)?.as_ref()?.help))
    }

    /// Box `place` drawn with its text: lit while it is hovered, plain otherwise.
    fn redraw_box(&mut self, place: usize) {
        let (Some(index), Some(text)) = (self.find(box_id(place)), self.box_text(place)) else {
            return;
        };
        self.items[index].text = text;
        if self.hovered == Some(index) {
            self.items[index].shown = picture::PLAIN;
            self.show(index, Some(HOVER));
            self.write(index, self.items[index].text.clone(), TextStyle::Lit, HOVER);
        } else {
            self.items[index].shown = picture::PLAIN;
            self.write(
                index,
                self.items[index].text.clone(),
                TextStyle::Plain,
                picture::PLAIN,
            );
        }
    }

    /// A box's action: its value steps by `by`, round from the last to the first when
    /// `wrap`, held at the ends otherwise, and the caller is asked for the new value.
    pub(crate) fn step_box(&mut self, index: usize, by: isize, wrap: bool) {
        let Some(place) = self.items[index]
            .id
            .checked_sub(*id::OPTION_BOXES.start())
            .map(usize::from)
        else {
            return;
        };
        let (count, now) = if place < SOUND_PLACES {
            (2, usize::from(self.sound_on[place]))
        } else {
            match self.choices.get(place - SOUND_PLACES) {
                Some(Some(choice)) => (choice.values.len(), choice.chosen),
                _ => return,
            }
        };
        let Some(next) = stepped(now, by, count, wrap) else {
            return;
        };
        if place < SOUND_PLACES {
            let on = next == 1;
            self.sound_on[place] = on;
            self.requests.push(if place == 0 {
                Request::MusicOn(on)
            } else {
                Request::EffectsOn(on)
            });
        } else if let Some(Some(choice)) = self.choices.get_mut(place - SOUND_PLACES) {
            choice.chosen = next;
            self.requests.push(Request::Choose {
                choice: place - SOUND_PLACES,
                value: next,
            });
        }
        self.redraw_box(place);
    }

    /// Leaves the game options as their exit does, when they are shown.
    pub fn close_options(&mut self) {
        if self.screen == Screen::GameOptions {
            self.leave_options();
        }
    }

    /// The exit: the caller is asked to write the settings, and the screen gives way to the
    /// main menu, or closes when it was opened on its own.
    pub(crate) fn leave_options(&mut self) {
        self.requests.push(Request::WriteSettings);
        if self.options_only {
            self.closed = true;
        } else {
            self.change_screen(Screen::MainMenu);
        }
    }

    /// The items the keys move between, in order: the two knobs, the boxes column by
    /// column, then the exit.
    fn focus_order(&self) -> Vec<usize> {
        let knobs = [Slider::Music, Slider::Effects]
            .into_iter()
            .filter_map(|slider| self.find(slider.id(SliderPart::Knob)));
        let boxes = (0..PLACES).filter_map(|place| self.find(box_id(place)));
        knobs
            .chain(boxes)
            .chain(self.find(id::SOUND_OPTIONS_EXIT))
            .collect()
    }

    /// The screen's key `code`: Up and Down move the focus, Left and Right step what has it
    /// back or on, Enter and Space step a box on round its values or take the exit, and
    /// Escape takes the exit.
    pub(crate) fn options_key(&mut self, code: Option<u16>) {
        let Some(code) = code else {
            return;
        };
        let focused = self.hovered;
        match code {
            ESCAPE => self.leave_options(),
            UP | DOWN => self.move_focus(if code == UP { -1 } else { 1 }),
            LEFT | RIGHT => {
                let by = if code == LEFT { -1 } else { 1 };
                match focused.map(|index| (index, self.items[index].kind)) {
                    Some((index, ItemKind::SliderKnob)) => {
                        if let Some((slider, _)) = Slider::of(self.items[index].id) {
                            if by < 0 {
                                self.slider_down(slider);
                            } else {
                                self.slider_up(slider);
                            }
                            self.draw_over(index, HOVER);
                        }
                    }
                    Some((index, ItemKind::Choice)) => self.step_box(index, by, false),
                    _ => {}
                }
            }
            ENTER | SPACE => match focused {
                Some(index) if self.items[index].kind == ItemKind::Choice => self.step_box(index, 1, true),
                Some(index) if self.items[index].id == id::SOUND_OPTIONS_EXIT => self.leave_options(),
                _ => {}
            },
            _ => {}
        }
    }

    /// Moves the keys' focus `by` places along [`FrontEnd::focus_order`], held at its ends:
    /// the item that had it is put back, the new one lit and named in the status bar. The
    /// pointer's hover gives way to the keys until the pointer moves.
    fn move_focus(&mut self, by: isize) {
        let order = self.focus_order();
        let at = self
            .hovered
            .and_then(|index| order.iter().position(|&item| item == index));
        let next = match at {
            Some(at) => at.saturating_add_signed(by).min(order.len().saturating_sub(1)),
            None => 0,
        };
        let Some(&next) = order.get(next) else {
            return;
        };
        if self.hovered == Some(next) {
            return;
        }
        if let Some(old) = self.hovered {
            self.put_back(old);
        }
        self.hovered = Some(next);
        self.light(next);
        self.write_status(next);
        self.key_pointer = Some(self.pointer);
    }
}

/// `now` stepped `by` among `count` values, wrapping round when `wrap`, or `None` when it
/// does not move.
fn stepped(now: usize, by: isize, count: usize, wrap: bool) -> Option<usize> {
    if count == 0 {
        return None;
    }
    let next = if wrap {
        now.checked_add_signed(by).map_or(count - 1, |next| next % count)
    } else {
        now.saturating_add_signed(by).min(count - 1)
    };
    (next != now).then_some(next)
}
