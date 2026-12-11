//! The items under the pointer: hover, press and release by type, putting an item back,
//! the status bar and text in an item.

use tt_formats::frontend::ItemKind;
use tt_formats::sound::FrontSound;

use crate::font::TextStyle;
use crate::id;
use crate::picture::{HOVER as HOVER_PICTURE, PLAIN, PRESSED, button, era, level, toggle};
use crate::sliders::SliderPart;
use crate::strings::{self, STRING_STANDARD, STRING_TOUGH};
use crate::{FrontEnd, Request, Screen, draw};

/// Whether the front end has no routine or name for an item kind: [`ItemKind::Kind2`],
/// [`ItemKind::Kind17`] and [`ItemKind::Other`].
pub(crate) fn unknown_kind(kind: ItemKind) -> bool {
    matches!(kind, ItemKind::Kind2 | ItemKind::Kind17 | ItemKind::Other(_))
}

impl FrontEnd<'_> {
    /// Warns, once on this screen for each item and `why`, that item `index` was run with a
    /// `what` the front end has no meaning for: its kind or its id, `id`.
    pub(crate) fn warn_of_item(&self, index: usize, what: &'static str, id: u16, why: &'static str) {
        let item = &self.items[index];
        tt_formats::unknown_id!(
            tt_formats::report::Scope::Screen,
            called what,
            id,
            key = (index, why),
            why,
            screen = ?self.screen,
            item = index,
            item_kind = ?item.kind,
            item_id = item.id,
            place = ?item.place
        );
    }

    /// Draws item `index`'s picture whole, then picture `over` over it with
    /// colour 0 left out. Each leaves out the pixels its picture's cut names.
    pub(crate) fn show(&mut self, index: usize, over: Option<usize>) {
        let item = &self.items[index];
        if let Some(pixels) = item.picture(item.shown) {
            draw::put(
                &mut self.picture,
                item.place,
                pixels,
                (false, item.cut(item.shown)),
            );
        }
        if let Some((pixels, over)) = over.and_then(|over| Some((item.picture(over)?, over))) {
            draw::put(&mut self.picture, item.place, pixels, (true, item.cut(over)));
        }
    }

    /// Draws picture `picture` of item `index` over the screen with colour 0 left out,
    /// and the pixels its cut names, leaving the item's picture as it is.
    pub(crate) fn draw_over(&mut self, index: usize, picture: usize) {
        let item = &self.items[index];
        if let Some(pixels) = item.picture(picture) {
            draw::put(&mut self.picture, item.place, pixels, (true, item.cut(picture)));
        }
    }

    /// Makes `picture` item `index`'s picture and draws it whole.
    pub(crate) fn set_shown(&mut self, index: usize, picture: usize) {
        self.items[index].shown = picture;
        self.show(index, None);
    }

    fn with_hover(&mut self, index: usize, picture: usize) {
        self.items[index].shown = picture;
        self.show(index, Some(HOVER_PICTURE));
    }

    fn sound(&mut self, sound: FrontSound) {
        self.requests.push(Request::Sound(sound));
    }

    /// Hover and clicks. When the pointer moves onto an item, the old one is put back, the new
    /// one is lit and the status bar shows its string, an inert box's and an animation's
    /// included. The hover sound plays unless the item is the status bar, an animation or an
    /// inert box, or the screen loaded this pass. Moving off every item puts the old one back
    /// and leaves the status bar's text alone. The screen's title shows only while the pointer
    /// is over the status bar. The hovered item then takes its presses, releases and actions,
    /// unless it is the status bar.
    ///
    /// While the keys hold the game options' focus the hover stays where they put it until
    /// the pointer moves, and only the item under the pointer takes clicks.
    pub(crate) fn handle_pointer(&mut self) {
        let pointer = self.pointer;
        let under = self.items.iter().position(|item| item.holds(pointer));
        if self.key_pointer == Some(pointer) {
            self.just_loaded = false;
            if let Some(index) = under.filter(|index| self.hovered == Some(*index)) {
                self.hovered_pass(index);
            }
            return;
        }
        self.key_pointer = None;
        if under != self.hovered {
            if let Some(new) = under {
                let item = &self.items[new];
                let quiet =
                    item.id == id::STATUS_BAR || matches!(item.kind, ItemKind::Animation | ItemKind::Inert);
                if !quiet && !self.just_loaded {
                    self.sound(FrontSound::Hover);
                }
            }
            if let Some(old) = self.hovered {
                self.put_back(old);
            }
            self.hovered = under;
            if let Some(new) = under {
                self.light(new);
                self.write_status(new);
            }
        }
        self.just_loaded = false;
        if let Some(index) = self.hovered
            && self.items[index].id != id::STATUS_BAR
        {
            self.hovered_pass(index);
        }
    }

    /// Lights item `index`: its hover picture over it, for the kinds that have one, and a slot's
    /// text in its lit style.
    pub(crate) fn light(&mut self, index: usize) {
        let kind = self.items[index].kind;
        if !matches!(
            kind,
            ItemKind::Kind2
                | ItemKind::SliderTrack
                | ItemKind::Inert
                | ItemKind::Animation
                | ItemKind::Kind17
        ) {
            self.draw_over(index, HOVER_PICTURE);
        }
        if matches!(kind, ItemKind::LoadSlot | ItemKind::SaveSlot | ItemKind::Choice) {
            self.write_slot(index, TextStyle::Lit, HOVER_PICTURE);
        }
    }

    /// The hovered item's pass: its press and release, then its action on a left release, its
    /// drag while the left button stays held, and its right-click action on a right release. A
    /// change of screen ends the pass.
    fn hovered_pass(&mut self, index: usize) {
        let loads = self.loads;
        self.press_release(index);
        let left_release = self.buttons.left_released();
        let right_release = self.buttons.right_released();
        if left_release {
            self.act(index);
        } else if self.buttons.left_dragging() && self.loads == loads {
            self.drag(index);
        }
        if right_release && self.loads == loads {
            self.right_click(index);
        }
    }

    /// The pictures and sounds of a left press and release, by the item's kind. The original
    /// has a routine for [`ItemKind::Animation`] that never runs, since it passes over
    /// animations and [`ItemKind::Kind17`] here.
    fn press_release(&mut self, index: usize) {
        let pressed = self.buttons.left_pressed();
        let released = self.buttons.left_released();
        if !pressed && !released {
            return;
        }
        let (kind, shown) = (self.items[index].kind, self.items[index].shown);
        match (kind, pressed) {
            (ItemKind::Button | ItemKind::SliderUp | ItemKind::SliderDown, true) => {
                self.sound(FrontSound::Press);
                self.set_shown(index, PRESSED);
            }
            (ItemKind::Button | ItemKind::SliderUp | ItemKind::SliderDown, false) => {
                self.sound(FrontSound::Release);
                self.with_hover(index, button::NORMAL);
            }
            (ItemKind::Toggle, true) => {
                match shown {
                    toggle::STANDARD => self.set_shown(index, toggle::STANDARD_PRESSED),
                    toggle::TOUGH => self.set_shown(index, toggle::TOUGH_PRESSED),
                    _ => {}
                }
                self.sound(FrontSound::Press);
            }
            (ItemKind::Toggle, false) => {
                match shown {
                    toggle::STANDARD_PRESSED => self.items[index].shown = toggle::TOUGH,
                    toggle::TOUGH_PRESSED => self.items[index].shown = toggle::STANDARD,
                    _ => {}
                }
                self.show(index, Some(HOVER_PICTURE));
                self.write_status(index);
                self.sound(FrontSound::Release);
            }
            (ItemKind::LevelIcon, true) => {
                let down = match shown {
                    level::OPEN => PRESSED,
                    level::UNWON => level::UNWON_PRESSED,
                    _ => return,
                };
                self.sound(FrontSound::Press);
                self.items[index].shown = down;
                self.draw_over(index, down);
            }
            (ItemKind::LevelIcon, false) => match shown {
                PRESSED => {
                    self.sound(FrontSound::Release);
                    self.with_hover(index, level::OPEN);
                }
                level::UNWON_PRESSED => {
                    self.sound(FrontSound::Release);
                    self.with_hover(index, level::UNWON);
                }
                _ => self.sound(FrontSound::Refused),
            },
            (ItemKind::EraIcon, true) => {
                if shown != PRESSED && shown != era::LOCKED {
                    self.sound(FrontSound::Press);
                    self.with_hover(index, PRESSED);
                }
            }
            (ItemKind::EraIcon, false) => {
                if shown == era::LOCKED {
                    self.sound(FrontSound::Refused);
                } else {
                    self.era_armed = true;
                    self.sound(FrontSound::Release);
                    self.with_hover(index, era::OPEN);
                    self.items[index].shown = HOVER_PICTURE;
                }
            }
            (ItemKind::LoadSlot | ItemKind::SaveSlot | ItemKind::Choice, true) => {
                self.sound(FrontSound::Press);
                self.set_shown(index, PRESSED);
                self.write_slot(index, TextStyle::Lit, HOVER_PICTURE);
            }
            (ItemKind::LoadSlot | ItemKind::SaveSlot | ItemKind::Choice, false) => {
                self.sound(FrontSound::Release);
                self.items[index].shown = PLAIN;
                self.write_slot(index, TextStyle::Plain, PLAIN);
                self.show(index, Some(HOVER_PICTURE));
            }
            (ItemKind::Kind2 | ItemKind::Kind17 | ItemKind::Other(_), _) => {
                let why = if pressed { "pressed" } else { "released" };
                self.warn_of_item(index, "front end item kind", u16::from(kind.raw()), why);
            }
            _ => {}
        }
    }

    /// Puts item `index` back as the pointer leaves it, drawn whole so it covers the hover's
    /// outline. A knob is the exception: its resting picture goes over the screen with colour 0
    /// left out. A pressed or hovered era icon goes back to open, and a locked one stays
    /// locked.
    pub(crate) fn put_back(&mut self, index: usize) {
        let shown = self.items[index].shown;
        match self.items[index].kind {
            ItemKind::Button | ItemKind::SliderUp | ItemKind::SliderDown => {
                self.set_shown(index, button::NORMAL);
            }
            ItemKind::SliderKnob => {
                self.items[index].shown = button::NORMAL;
                self.draw_over(index, button::NORMAL);
            }
            ItemKind::Toggle => {
                let back = match shown {
                    toggle::STANDARD_PRESSED => toggle::STANDARD,
                    toggle::TOUGH_PRESSED => toggle::TOUGH,
                    other => other,
                };
                self.set_shown(index, back);
            }
            ItemKind::LevelIcon => {
                let back = match shown {
                    PRESSED => level::OPEN,
                    level::UNWON_PRESSED => level::UNWON,
                    other => other,
                };
                self.set_shown(index, back);
            }
            ItemKind::EraIcon => {
                let back = match shown {
                    HOVER_PICTURE | PRESSED => era::OPEN,
                    other => other,
                };
                self.set_shown(index, back);
            }
            ItemKind::LoadSlot | ItemKind::SaveSlot | ItemKind::Choice => {
                self.set_shown(index, PLAIN);
                self.write_slot(index, TextStyle::Plain, PLAIN);
            }
            _ => {}
        }
    }

    /// Shows the hovered item's string in the status bar: the string numbered by its id, or the
    /// screen's title over the status bar itself. The toggle shows [`STRING_STANDARD`] or
    /// [`STRING_TOUGH`] by the game it shows. The game options' boxes give their own text, a
    /// slider's track its knob's string, and the main menu's options button the game options'
    /// title.
    pub(crate) fn write_status(&mut self, hovered: usize) {
        let item = &self.items[hovered];
        if item.kind == ItemKind::Choice {
            if let Some(text) = self.box_help(item.id)
                && let Some(bar) = self.find(id::STATUS_BAR)
            {
                self.write(bar, text, TextStyle::Status, button::NORMAL);
            }
            return;
        }
        let number = match item {
            item if item.kind == ItemKind::SliderTrack => item.id.checked_sub(SliderPart::Track.offset()),
            item if self.screen == Screen::MainMenu && item.id == id::MAIN_OPTIONS => {
                Some(strings::TITLE_GAME_OPTIONS)
            }
            item if item.id == id::STATUS_BAR => Some(self.screen.title()),
            item if item.kind == ItemKind::Toggle && item.id == id::MAIN_DIFFICULTY => {
                Some(if matches!(item.shown, toggle::TOUGH | toggle::TOUGH_PRESSED) {
                    STRING_TOUGH
                } else {
                    STRING_STANDARD
                })
            }
            item => Some(item.id),
        };
        if let Some(number) = number {
            self.write_string(number);
        }
    }

    /// Writes string `number` in the status bar.
    pub(crate) fn write_string(&mut self, number: u16) {
        let Some(bar) = self.items.iter().position(|item| item.id == id::STATUS_BAR) else {
            return;
        };
        let text = self.assets.string(number).to_vec();
        self.write(bar, text, TextStyle::Status, button::NORMAL);
    }

    fn write_slot(&mut self, index: usize, style: TextStyle, background: usize) {
        let text = self.items[index].text.clone();
        self.write(index, text, style, background);
    }

    /// Makes `text` item `index`'s text and draws it centred in the item in `style`, over the
    /// item's picture `background`. The halves of the item's and the text's sizes are rounded
    /// down. A text wider than the item is cut at the item's edges.
    pub(crate) fn write(&mut self, index: usize, text: Vec<u16>, style: TextStyle, background: usize) {
        let font = self.assets.font(style.font());
        let item = &mut self.items[index];
        let place = item.place;
        let size = (usize::from(place.w), usize::from(place.h));
        let at = (
            i32::from(place.x) + draw::ORIGIN.0,
            i32::from(place.y) + draw::ORIGIN.1,
        );
        if let Some(pixels) = item.picture(background) {
            draw::copy_onto(&mut self.surface, draw::SURFACE, at, size, pixels, false);
        }
        let x = at.0 + i32::from(place.w >> 1) - i32::from(font.width(&text) >> 1);
        let y = at.1 + i32::from(place.h >> 1) - (font.line_height() >> 1);
        draw::text(&mut self.surface, draw::SURFACE, font, (x, y), &text);
        let area = draw::save_from(&self.surface, draw::SURFACE, at, size);
        draw::put(&mut self.picture, place, &area, (false, item.cut(background)));
        item.text = text;
    }
}
