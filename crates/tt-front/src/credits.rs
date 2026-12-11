//! The credits: fifteen lines scrolling up through the box, a string at a time.

use tt_formats::sound::FrontSound;

use crate::font::FrontFont;
use crate::id;
use crate::picture::PLAIN;
use crate::strings::{CREDITS_END, CREDITS_FIRST};
use crate::{FrontEnd, Request, Screen, Timer, draw};

/// The lines the credits keep at once.
const LINES: usize = 15;

/// The line the first screenful's strings start at: lines 6 to 14 take them.
const FIRST_LINE: usize = 6;

/// How far below the animation, in pixels, the top line leaves.
const GAP: i32 = 20;

/// The credits' timer's period in milliseconds, and its ticks between scrolls.
const PERIOD: u64 = 25;
const SCROLL_TICKS: u64 = 2;

/// The marks at the start of a heading and of the flashing line.
const HEADING: u16 = b'*' as u16;
const FLASHING: u16 = b'0' as u16;

/// A line: its text and where it is drawn, in drawing-surface pixels.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) struct Line {
    pub(crate) text: Option<Vec<u16>>,
    pub(crate) x: i32,
    pub(crate) y: i32,
}

/// The credits' state: the lines, the next string, the blink and whether the flashing line
/// has been set off, which happens once a session.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) struct Credits {
    pub(crate) lines: Vec<Line>,
    pub(crate) next: u16,
    blink: bool,
    pub(crate) flashed: bool,
    timer: Option<Timer>,
    ticks: u64,
    pub(crate) box_due: bool,
}

impl FrontEnd<'_> {
    fn item_place(&self, id: u16) -> Option<tt_formats::panel::Place> {
        self.find(id).map(|index| self.items[index].place)
    }

    /// The foot of the credits' animation: its y plus its height.
    fn credits_foot(&self) -> i32 {
        self.item_place(id::CREDITS_ANIMATION)
            .map_or(0, |place| i32::from(place.y) + i32::from(place.h))
    }

    /// The spacing of the lines: 1 more than the plain font's height.
    pub(crate) fn line_spacing(&self) -> i32 {
        1 + self.assets.font(FrontFont::Plain).line_height()
    }

    /// The x on the surface that centres `text`, in the plain font, in the box.
    fn centred(&self, text: &[u16]) -> i32 {
        let place = self.item_place(id::CREDITS_BOX).unwrap_or_default();
        i32::from(place.x) + draw::ORIGIN.0 + i32::from(place.w >> 1)
            - i32::from(self.assets.font(FrontFont::Plain).width(text) >> 1)
    }

    /// Opens the credits: the lines started, the box drawn and the 25 ms timer started.
    pub(crate) fn show_credits(&mut self) {
        self.change_screen(Screen::Credits);
        self.start_credits();
        self.credits.box_due = true;
        self.credits.timer = Some(Timer::new(PERIOD, self.now));
        self.credits.ticks = 0;
    }

    /// The credits' timer stopped.
    pub(crate) fn stop_credits(&mut self) {
        self.credits.timer = None;
    }

    /// The ticks of the credits' timer since the last pass.
    pub(crate) fn count_credit_ticks(&mut self) {
        if let Some(timer) = &mut self.credits.timer {
            self.credits.ticks += timer.ticks(self.now);
        }
    }

    /// Starts the credits. Lines 6 to 14 take the first nine strings and the rest are empty.
    /// Line k sits 20 pixels and k line spacings below the animation, centred in the box. When
    /// the last line starts with `*`, every line is centred as if its first character were
    /// gone. The original starts a line later with the second string, so the first, a
    /// heading, never shows there.
    fn start_credits(&mut self) {
        let mut lines = vec![Line::default(); LINES];
        for (line, number) in lines[FIRST_LINE..].iter_mut().zip(CREDITS_FIRST..) {
            line.text = Some(self.assets.string(number).to_vec());
        }
        let skip = lines[LINES - 1]
            .text
            .as_ref()
            .is_some_and(|text| text.first() == Some(&HEADING));
        let (foot, spacing) = (self.credits_foot(), self.line_spacing());
        for (line, k) in lines.iter_mut().zip(0..) {
            line.y = foot + GAP + draw::ORIGIN.1 + k * spacing;
            line.x = line.text.as_ref().map_or(0, |text| {
                let measured = if skip {
                    text.get(1..).unwrap_or_default()
                } else {
                    text
                };
                self.centred(measured)
            });
        }
        self.credits.lines = lines;
        self.credits.next = CREDITS_FIRST + u16::try_from(LINES - FIRST_LINE).unwrap_or(0);
    }

    /// On every second tick of the timer, every line not yet at the top of the surface moves up
    /// 1 pixel. Once the top line is 20 pixels below the animation a new line comes in at the
    /// bottom. Once the strings have run out and the last line gets there, the credits start
    /// again. Then the box is drawn.
    pub(crate) fn scroll_credits(&mut self, keys: &mut dyn FnMut() -> Option<u16>) {
        if self.screen != Screen::Credits || self.credits.ticks < SCROLL_TICKS {
            return;
        }
        self.credits.ticks = 0;
        for line in &mut self.credits.lines {
            if line.y > 0 {
                line.y -= 1;
            }
        }
        let leave = self.credits_foot() + GAP;
        let lines = &self.credits.lines;
        if lines[0].y <= leave && self.credits.next < CREDITS_END {
            self.add_credit_line();
        } else if self.credits.next >= CREDITS_END && lines[LINES - 1].y <= leave {
            self.start_credits();
        }
        self.draw_credits(keys);
    }

    /// Drops the top line and adds the next string at the bottom, centred without a leading
    /// `*`, 14 line spacings below the animation. The 20-pixel gap the first lines have is
    /// left out here.
    fn add_credit_line(&mut self) {
        self.credits.lines.remove(0);
        let text = self.assets.string(self.credits.next).to_vec();
        let measured = text.strip_prefix(&[HEADING]).unwrap_or(&text);
        let x = self.centred(measured);
        let y = self.credits_foot() + draw::ORIGIN.1 + 14 * self.line_spacing();
        self.credits.lines.push(Line {
            text: Some(text),
            x,
            y,
        });
        self.credits.next += 1;
    }

    /// Draws the credits' box, flipping the blink. Until the flashing line is set off, one key
    /// is taken from `keys`, and the right arrow plays sound 5 and sets it off. A heading
    /// (`*`) is drawn without its mark in the lit font, and any other line in the plain font.
    /// The flashing line (`*0`) is drawn without its marks in the plain font, and once set off
    /// it is centred, in the head font while the blink is on. Only the box goes to the screen.
    pub(crate) fn draw_credits(&mut self, keys: &mut dyn FnMut() -> Option<u16>) {
        self.credits.box_due = false;
        self.credits.blink = !self.credits.blink;
        if !self.credits.flashed && keys() == Some(crate::key::RIGHT) {
            self.requests.push(Request::Sound(FrontSound::Sample5));
            self.credits.flashed = true;
        }
        let Some(index) = self.find(id::CREDITS_BOX) else {
            return;
        };
        let place = self.items[index].place;
        let size = (usize::from(place.w), usize::from(place.h));
        let at = (
            i32::from(place.x) + draw::ORIGIN.0,
            i32::from(place.y) + draw::ORIGIN.1,
        );
        if let Some(pixels) = self.items[index].picture(PLAIN) {
            draw::copy_onto(&mut self.surface, draw::SURFACE, at, size, pixels, false);
        }
        for line in &self.credits.lines {
            let Some(text) = &line.text else {
                continue;
            };
            let (font, text, x) = match text.as_slice() {
                [HEADING, FLASHING, rest @ ..] => {
                    if self.credits.flashed {
                        let font = if self.credits.blink {
                            FrontFont::Head
                        } else {
                            FrontFont::Plain
                        };
                        let width = i32::from(self.assets.font(font).width(rest));
                        (font, rest, at.0 + ((i32::from(place.w) - width) >> 1))
                    } else {
                        (FrontFont::Plain, rest, line.x)
                    }
                }
                [HEADING, rest @ ..] => (FrontFont::Lit, rest, line.x),
                whole => (FrontFont::Plain, whole, line.x),
            };
            draw::text(
                &mut self.surface,
                draw::SURFACE,
                self.assets.font(font),
                (x, line.y),
                text,
            );
        }
        let area = draw::save_from(&self.surface, draw::SURFACE, at, size);
        draw::put(&mut self.picture, place, &area, (false, None));
    }
}
