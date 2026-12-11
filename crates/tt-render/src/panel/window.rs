//! The panel's picture window, `item::WINDOW`, and the strength bars of the pointer's object:
//! the refreshes the world asks for and the window's step of drawing the marked items.

use tt_world::World;
use tt_world::local::panel::{BarTank, Bars, Length, PartBar, Pointing};

use super::{Look, Panel, PanelFlags, button_frame, item};
use crate::frame::Art;

/// The bar colours of an owned tank: entry k is the empty colour and entry k + 8 the full
/// colour, for a k from 0 to 27.
const OWNED_COLOURS: [u8; 36] = [
    62, 108, 124, 74, 147, 85, 110, 193, 54, 102, 114, 66, 138, 78, 105, 193, 62, 108, 124, 74, 147, 85, 105,
    193, 54, 102, 114, 66, 138, 78, 110, 193, 84, 73, 76, 69,
];

/// The empty and full colours of a k of 255, an owned tank on no chain.
const NO_CHAIN: (u8, u8) = (111, 110);

/// The bar colours of a tank nobody owns, empty and full.
const NOBODYS: (u8, u8) = (78, 85);

/// The bar colours after a pick or a hit on a piece of the receiver: empty with an object and
/// without, and full.
const PICKED_EMPTY: u8 = 102;
const NONE_EMPTY: u8 = 193;
const PICKED_FULL: u8 = 193;

/// The rows a bar stands above the bottom of `item::WINDOW` with the high-resolution bit set:
/// the one bar's, and for part i of a tank 18 (i + 1) + 5.
const ONE_BAR_ROWS: i32 = 25;
const PART_BAR_STEP: i32 = 18;
const PART_BAR_EXTRA: i32 = 5;

/// What the surface's 0 gives the window.
const BLANK: u8 = 113;

/// The place of `item::BARS` and the bar colours, the place kept each time the bars take their
/// colours.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub(super) struct BarStyle {
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    pub(super) empty: u8,
    pub(super) full: u8,
}

impl Panel<'_> {
    /// The picture window's refresh: [`PanelFlags::REFRESH`] is set, and while the lower part
    /// shows the picture window it follows the pointer's object. With one,
    /// [`PanelFlags::BUTTON`] says whether it is chosen, `item::WINDOW_BUTTON` shows that and
    /// `item::WINDOW` is set to draw. With none, [`PanelFlags::BUTTON`] is cleared,
    /// `item::WINDOW_BUTTON` shows frame 0 and `item::WINDOW` is set not to draw. Then the bars
    /// of `item::BARS` take their colours from the tank.
    pub(super) fn refresh(&mut self, pointing: Pointing) {
        self.flags |= PanelFlags::REFRESH;
        if self.machine {
            return;
        }
        if pointing.object {
            self.flags.set(PanelFlags::BUTTON, pointing.chosen);
            self.window_button(pointing.chosen, true);
        } else {
            self.flags.remove(PanelFlags::BUTTON);
            self.window_button(false, false);
        }
        self.mark(item::WINDOW, pointing.object);
        self.tank_colours(pointing);
    }

    /// The refresh for an object the pointer picked: as [`Panel::refresh`], but
    /// `item::WINDOW_BUTTON` shows an object chosen whether it is or not, and the bars take the
    /// colours of a pick.
    pub(super) fn picked(&mut self, pointing: Pointing) {
        self.flags |= PanelFlags::REFRESH;
        if self.machine {
            return;
        }
        if pointing.object {
            self.window_button(true, true);
        } else {
            self.flags.remove(PanelFlags::BUTTON);
            self.window_button(false, false);
        }
        self.mark(item::WINDOW, pointing.object);
        self.picked_colours(pointing.object);
    }

    /// A hit on the pointer's object, a lost part or a hit on a piece of its receiver:
    /// [`PanelFlags::BARS`], or [`PanelFlags::WINDOW`] for a lost part, and the bars' colours.
    pub(super) fn hit(&mut self, bits: PanelFlags, pointing: Pointing, picked: bool) {
        self.flags |= bits;
        if picked {
            self.picked_colours(pointing.object);
        } else {
            self.tank_colours(pointing);
        }
    }

    /// `item::WINDOW_BUTTON` shows frame 0 when not `on`, or frame 2 when `on` with an `object`,
    /// [`PanelFlags::BUTTON`] following, and is set to draw unless it is off with no frame 0.
    pub(super) fn window_button(&mut self, on: bool, object: bool) {
        let Some((list, index)) = self.find(item::WINDOW_BUTTON) else {
            return;
        };
        let frame = if on { button_frame::DOWN } else { button_frame::UP };
        let has = self.frame_of(list, index, frame).is_some();
        if has && (!on || object) {
            self.flags.set(PanelFlags::BUTTON, on);
            self.slots_mut(list)[index].frame = frame;
        }
        if on || has {
            self.slots_mut(list)[index].draw = true;
        }
    }

    /// The place of `item::BARS` is kept, and for a tank the colours: entries k and k + 8 of
    /// [`OWNED_COLOURS`] for an owned tank, k taken unsigned, [`NO_CHAIN`] for a k of 255, and
    /// [`NOBODYS`] for a tank nobody owns. No tank has a k from 28 to 254, where the original
    /// reads past the table, and such a k leaves the colours as they were.
    fn tank_colours(&mut self, pointing: Pointing) {
        self.keep_bar_place();
        match pointing.tank {
            Some(BarTank::Nobodys) => (self.bar.empty, self.bar.full) = NOBODYS,
            Some(BarTank::Owned(u8::MAX)) => (self.bar.empty, self.bar.full) = NO_CHAIN,
            Some(BarTank::Owned(k)) => {
                let k = usize::from(k);
                if let (Some(empty), Some(full)) = (OWNED_COLOURS.get(k), OWNED_COLOURS.get(k + 8)) {
                    (self.bar.empty, self.bar.full) = (*empty, *full);
                }
            }
            None => {}
        }
    }

    /// The place of `item::BARS` is kept, the empty colour is 102 with an object and
    /// 193 without, and the full colour 193.
    fn picked_colours(&mut self, object: bool) {
        self.keep_bar_place();
        self.bar.empty = if object { PICKED_EMPTY } else { NONE_EMPTY };
        self.bar.full = PICKED_FULL;
    }

    fn keep_bar_place(&mut self) {
        if let Some((_, place)) = self.place(item::BARS) {
            (self.bar.x, self.bar.y, self.bar.w, self.bar.h) = (place.x, place.y, place.w, place.h);
        }
    }

    /// The window's step of drawing the marked items with the picture window shown. With
    /// [`PanelFlags::WINDOW`] the window is cleared and, with a pointer's object, filled from
    /// the drawing surface the object's models were drawn on. With [`PanelFlags::BARS`] the
    /// bars are drawn by the object's kind. `item::STOCK_BACK` is set not to draw.
    pub(super) fn draw_window(&mut self, look: &Look) {
        if self.flags.contains(PanelFlags::WINDOW) {
            self.window.fill(0);
            if look.pointed {
                self.shade_window();
            }
            self.flags.remove(PanelFlags::WINDOW);
        }
        if self.flags.contains(PanelFlags::BARS) {
            match &look.bars {
                Some(Bars::One(length)) => self.one_bar(*length),
                Some(Bars::Parts(parts)) => self.part_bars(parts),
                None => {}
            }
            self.flags.remove(PanelFlags::BARS);
        }
        self.mark(item::STOCK_BACK, false);
    }

    /// The window's step of drawing the marked items with the stock gauge shown and
    /// [`PanelFlags::WINDOW_STOCK`]:
    /// `item::WINDOW` is set to draw and cleared, `item::WINDOW_BUTTON` is drawn at once, and the
    /// window is filled from the drawing surface the part-o-matic's view was drawn on.
    pub(super) fn draw_machine_window(&mut self) {
        if !self.flags.contains(PanelFlags::WINDOW_STOCK) {
            return;
        }
        self.mark(item::WINDOW, true);
        self.window.fill(0);
        if let Some((list, index)) = self.find(item::WINDOW_BUTTON) {
            self.draw_item(list, index);
        }
        self.shade_window();
        self.flags.remove(PanelFlags::WINDOW_STOCK);
    }

    /// With the era's three `TBGC` bytes c, dx and dy: the pixel of `item::WINDOW` at
    /// column i and row j takes the byte at the same place in the top-left corner of the
    /// window's drawing surface, 0 turned to 113 and 255 to 0, and then each pixel neither 0
    /// nor c casts c on the pixel dx across and dy down when that is 0.
    pub(super) fn shade_window(&mut self) {
        let (w, h) = self.size(item::WINDOW);
        let [c, dx, dy] = self.art.shadow;
        let surface = self.stand.surface();
        let stride = usize::from(surface.width());
        let columns = usize::try_from(w).unwrap_or(0);
        for (j, row) in self.window.chunks_mut(columns.max(1)).enumerate() {
            for (i, pixel) in row.iter_mut().enumerate() {
                let drawn = surface.pixels().get(j * stride + i).copied().unwrap_or(0);
                *pixel = match drawn {
                    0 => BLANK,
                    u8::MAX => 0,
                    other => other,
                };
            }
        }
        let (dx, dy) = (i32::from(dx), i32::from(dy));
        for j in 0..(h - dy).max(0) {
            for i in 0..(w - dx).max(0) {
                let from = self.window[window_at(w, i, j)];
                let to = window_at(w, i + dx, j + dy);
                if from != 0 && from != c && self.window[to] == 0 {
                    self.window[to] = c;
                }
            }
        }
    }

    /// What the window's step of drawing the marked items draws on the window's surface
    /// before the window takes it: with the stock gauge shown and [`PanelFlags::WINDOW_STOCK`],
    /// the part-o-matic's view; with the picture window shown, [`PanelFlags::WINDOW`] and a
    /// pointer's object, the object's models. The boxes are as wide as `item::WINDOW`.
    pub(super) fn draw_models(&mut self, world: &World, art: &Art<'_>) {
        let (width, _) = self.size(item::WINDOW);
        if self.machine {
            if self.flags.contains(PanelFlags::WINDOW_STOCK) {
                self.stand.draw_machine(art, world, width);
            }
        } else if self.flags.contains(PanelFlags::WINDOW) && world.pointed().is_some() {
            self.stand.draw_object(art, world, width);
        }
    }

    /// One bar, 25 rows above the bottom of `item::WINDOW`, the whole width long.
    fn one_bar(&mut self, length: Length) {
        let w = self.bar.w;
        let filled = match length {
            Length::OutOf1024(v) => share(w, v, 1_024),
            Length::OutOf2048(v) => share(w, v, 2_048),
            Length::Tenth(v) => tenth(w, v),
            Length::Nothing => 0,
        };
        self.bar(ONE_BAR_ROWS, filled, w);
    }

    /// A bar for each part of a tank, its length from the part's strength,
    /// 18 rows apart, half as long when the part says so.
    fn part_bars(&mut self, parts: &[PartBar]) {
        let w = self.bar.w;
        for (rank, part) in (1..).zip(parts) {
            let end = if part.halved { w >> 1 } else { w };
            self.bar(
                PART_BAR_STEP * rank + PART_BAR_EXTRA,
                share(w, part.strength, 1_024),
                end,
            );
        }
    }

    /// A bar `rows` above the bottom of `item::WINDOW`: the full colour up to `filled` and the
    /// empty colour from there to `end`.
    fn bar(&mut self, rows: i32, filled: i32, end: i32) {
        let (_, window_height) = self.size(item::WINDOW);
        let top = (window_height & 255) + self.bar.y - rows;
        let (x, h) = (self.bar.x, self.bar.h);
        self.fill((x, top), (x + filled, top + h), self.bar.full);
        self.fill((x + filled, top), (x + end, top + h), self.bar.empty);
    }

    fn fill(&mut self, (x0, y0): (i32, i32), (x1, y1): (i32, i32), colour: u8) {
        let place = self.art.picture.place;
        let (width, height) = (i32::from(place.w), i32::from(place.h));
        for y in y0.max(0)..y1.min(height) {
            for x in x0.max(0)..x1.min(width) {
                if let Ok(at) = usize::try_from(y * width + x) {
                    self.picture[at] = colour;
                }
            }
        }
    }
}

/// w × v / `out_of`, signed and toward 0, and 0 for a v of 0 or less.
fn share(w: i32, v: i16, out_of: i32) -> i32 {
    if v <= 0 { 0 } else { w * i32::from(v) / out_of }
}

/// w × v × 0.1 cut toward 0, and 0 for a v of 0 or less.
fn tenth(w: i32, v: i16) -> i32 {
    if v <= 0 {
        return 0;
    }
    #[expect(
        clippy::cast_possible_truncation,
        reason = "the routine cuts the product toward 0"
    )]
    let cut = (f64::from(w * i32::from(v)) * 0.1).trunc() as i32;
    cut
}

fn window_at(w: i32, i: i32, j: i32) -> usize {
    usize::try_from(j * w + i).unwrap_or(0)
}
