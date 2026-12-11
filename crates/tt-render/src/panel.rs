//! The in-game panel down the left of the screen: its items drawn into its own picture, the
//! gauges and the slider, the group buttons, and the border round the map view.
//!
//! The original draws an item into the panel's picture only when the item is marked, so a
//! picture stays until something is drawn over it, and copies to the screen only what
//! changed. Here the panel's picture is kept between frames in the same way and put on the
//! screen whole every frame, which shows the same pixels.

mod gauge;
mod item;
mod models;
mod radar;
#[cfg(test)]
mod tests;
mod window;

use tt_formats::dots::DotPictures;
use tt_formats::objects::Eras;
use tt_formats::palette::Palette;
use tt_formats::panel::{EraPanel, Item, Picture};
use tt_map::ScreenPoint;
use tt_models::Surface;
use tt_world::local::keys::Taken;
use tt_world::local::panel::{Bars, Group, PanelCall, PanelState, Pointing};
use tt_world::{LOCAL_PLAYER, PanelFrame, QuicksandShifts, World};

use self::gauge::Record;
use self::models::Stand;
use self::radar::Radar;
use self::window::BarStyle;
use crate::frame::Art;
use crate::picture::{self, Layout};

/// The map view's left on the screen with the panel shown and hidden, and its top. Its right
/// and bottom are as far in from the picture's: 632 and 472 in the original's.
const VIEW_LEFT_SHOWN: i32 = 168;
const VIEW_LEFT_HIDDEN: i32 = 8;
const VIEW_TOP: i32 = 8;

bitflags::bitflags! {
    /// The panel's 16-bit flags.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
    struct PanelFlags: u16 {
        const BUTTON = 1;
        const WINDOW = 1 << 1;
        const WINDOW_STOCK = 1 << 2;
        const BARS = 1 << 3;
        const STOCK = 1 << 4;
        const CARRIER = 1 << 5;
        /// Unknown: set with [`Self::WINDOW`], [`Self::BARS`] and [`Self::HOPPER`] by the
        /// picture window's refresh and by a whole redraw, and read nowhere by the panel's step.
        const BIT_6 = 1 << 6;
        const PICTURE = 1 << 7;
        const BORDERS = 1 << 8;
        const SLIDER = 1 << 9;
        const HOPPER = 1 << 10;
        /// What a whole redraw sets: every flag from [`Self::WINDOW`] to [`Self::HOPPER`].
        const ALL = Self::WINDOW.bits()
            | Self::WINDOW_STOCK.bits()
            | Self::BARS.bits()
            | Self::STOCK.bits()
            | Self::CARRIER.bits()
            | Self::BIT_6.bits()
            | Self::PICTURE.bits()
            | Self::BORDERS.bits()
            | Self::SLIDER.bits()
            | Self::HOPPER.bits();
        /// What the picture window's refresh sets.
        const REFRESH = Self::WINDOW.bits() | Self::BARS.bits() | Self::BIT_6.bits() | Self::HOPPER.bits();
        /// What switching the lower part to the stock gauge sets.
        const MACHINE = Self::WINDOW_STOCK.bits() | Self::STOCK.bits() | Self::HOPPER.bits();
    }
}

/// What the hopper's and the carrier's gauges count up to.
const HOPPER_MOST: i32 = 6_144;
const CARRIER_MOST: i32 = 1_024;

/// The frames a button shows up and down; frame 1 is unused here.
mod button_frame {
    pub(super) const UP: usize = 0;
    pub(super) const DOWN: usize = 2;
}

/// What the panel's drawing reads of the keyboard player's crane: whether it has a flyer
/// and whether its carrier holds something.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
struct Crane {
    flyer: bool,
    holding: bool,
}

impl Crane {
    fn of(world: &World) -> Self {
        Self {
            flyer: world.flyer(LOCAL_PLAYER).is_some(),
            holding: world.held(LOCAL_PLAYER).is_some(),
        }
    }
}

/// What the panel's drawing reads of the world: the crane, whether there is a pointer's
/// object, and its strength bars.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default)]
struct Look {
    crane: Crane,
    pointed: bool,
    bars: Option<Bars>,
}

impl Look {
    fn of(world: &World, eras: &Eras) -> Self {
        Self {
            crane: Crane::of(world),
            pointed: world.pointed().is_some(),
            bars: world.bars(eras),
        }
    }
}

/// The two lists of items.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum List {
    Back,
    Front,
}

/// What changes of an item: its place, whether it is marked to draw and the frame it shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct Slot {
    x: i32,
    y: i32,
    draw: bool,
    frame: usize,
}

impl Slot {
    fn of(item: &Item<'_>) -> Self {
        Self {
            x: i32::from(item.place.x),
            y: i32::from(item.place.y),
            draw: false,
            frame: 0,
        }
    }
}

/// The panel of one level.
#[derive(Debug, Clone)]
pub struct Panel<'a> {
    art: &'a EraPanel<'a>,
    shown: bool,
    picture: Vec<u8>,
    back: Vec<Slot>,
    front: Vec<Slot>,
    flags: PanelFlags,
    /// The group shown.
    group: u8,
    /// The item the last key found.
    found: Option<(List, usize)>,
    /// Whether the stock gauge is shown in place of the picture window.
    machine: bool,
    hopper: Record,
    carrier: Record,
    stock: Record,
    /// The carrier gauge's offset kept from the last call.
    kept: i32,
    /// The slider's last place.
    slider: i32,
    /// The picture of `item::WINDOW` itself, which the window's routines clear and fill.
    window: Vec<u8>,
    /// The surface the window's models are drawn on, and their stand-in.
    stand: Stand,
    /// The place of `item::BARS` and the bar colours.
    bar: BarStyle,
    radar: Option<Radar<'a>>,
}

impl<'a> Panel<'a> {
    /// The groups with a button, 0 to 5, which are the panel's items 0 to 5.
    pub const GROUPS: u8 = *item::GROUP_BUTTONS.end() + 1;
    const _GROUPS_MATCH: () = assert!(Self::GROUPS == Group::COUNT);

    /// The panel of `art` as a level's set-up leaves it: shown and drawn whole.
    ///
    /// The group shown, the kept offset, the slider's place and the stock gauge are 0. The
    /// carrier's gauge is empty: `item::CARRIER_EMPTY` is marked, the record takes
    /// `item::CARRIER_EMPTY_FILL`'s place moved down by its height with no pixels, and
    /// `item::CARRIER_MARK` stands at the bottom of `item::CARRIER_EMPTY_FILL`. The lower part
    /// shows what the world's [`PanelState`] says, which at the set-up is the stock gauge when
    /// the world has a first part-o-matic.
    ///
    /// The radar map's ground picture is made from `world` in the colours of `palette`, its
    /// quicksand shifted by `shifts` ([`World::quicksand_shifts`]), and its dots are cut from
    /// `dots`. The picture window's models are drawn with `drawn`, the strength bars with the
    /// eras of `eras`.
    #[must_use]
    pub fn new(
        art: &'a EraPanel<'a>,
        (world, shifts): (&World, &QuicksandShifts),
        (dots, palette): (DotPictures<'a>, &Palette),
        (drawn, eras): (&Art<'_>, &Eras),
    ) -> Self {
        let mut panel = Self::build(art, world.panel().machine);
        panel.radar = Some(Radar::new(dots, palette, (world, shifts)));
        panel.redraw(&Look::of(world, eras), Some((world, drawn)));
        panel
    }

    /// The panel as [`Panel::new`] leaves it, drawn with no world: the crane is `crane`,
    /// and nothing is pointed at.
    #[cfg(test)]
    fn set_up(art: &'a EraPanel<'a>, machine: bool, crane: Crane) -> Self {
        let mut panel = Self::build(art, machine);
        let look = Look {
            crane,
            ..Look::default()
        };
        panel.redraw(&look, None);
        panel
    }

    fn build(art: &'a EraPanel<'a>, machine: bool) -> Self {
        let window = art
            .front
            .iter()
            .chain(&art.back)
            .find(|item| item.number == item::WINDOW)
            .map_or(0, |item| item.place.area());
        let mut panel = Self {
            art,
            shown: true,
            picture: art.picture.pixels.to_vec(),
            back: art.back.iter().map(Slot::of).collect(),
            front: art.front.iter().map(Slot::of).collect(),
            flags: PanelFlags::empty(),
            group: 0,
            found: None,
            machine,
            hopper: Record::default(),
            carrier: Record::default(),
            stock: Record::default(),
            kept: 0,
            slider: 0,
            window: vec![0; window],
            stand: Stand::default(),
            bar: BarStyle::default(),
            radar: None,
        };
        panel.flags |= PanelFlags::CARRIER;
        panel.mark(item::CARRIER_EMPTY, true);
        if let Some((_, empty)) = panel.place(item::CARRIER_EMPTY_FILL) {
            panel.carrier = Record {
                x: empty.x,
                y: empty.y + empty.h,
                w: empty.w,
                h: empty.h,
                source: None,
            };
            let mark = panel.size(item::CARRIER_MARK).1;
            panel.move_item(item::CARRIER_MARK, None, Some(empty.y + empty.h - (mark >> 1)));
        }
        panel.call(PanelCall::Stock(0), Pointing::default());
        panel
    }

    /// Whether the panel is shown.
    #[must_use]
    pub fn is_shown(&self) -> bool {
        self.shown
    }

    /// The group shown.
    #[must_use]
    pub fn group(&self) -> u8 {
        self.group
    }

    /// Key code 20, T, once the world has switched the panel ([`World::switch_panel`]): the
    /// panel is shown or hidden as the world says and everything is drawn again, the
    /// window's models with `art` and the strength bars with the eras of `eras`.
    pub fn switch(&mut self, world: &World, art: &Art<'_>, eras: &Eras) {
        self.shown = world.panel().shown;
        self.redraw(&Look::of(world, eras), Some((world, art)));
    }

    /// The panel set to what the world's [`PanelState`] says and drawn whole again from
    /// `world`, as a load leaves it, the strength bars with the eras of `eras`. The lower
    /// part switches as Tab switches it when the state has the other one. The world's choice
    /// of tanks is left alone.
    pub fn show(&mut self, world: &World, art: &Art<'_>, eras: &Eras) {
        self.set_view(world.panel(), world.pointing(), world.hopper(LOCAL_PLAYER));
        self.redraw(&Look::of(world, eras), Some((world, art)));
    }

    fn set_view(&mut self, state: PanelState, pointing: Pointing, hopper: i16) {
        let old = self.group;
        self.shown = state.shown;
        self.group = state.group.raw();
        self.swap_buttons(self.group, old);
        if state.machine != self.machine {
            self.set_machine(state.machine, pointing, hopper);
        }
    }

    /// Key codes 51 and 52, "," and "." with no modifier: the radar map zooms out or in.
    pub fn zoom(&mut self, closer: bool) {
        if let Some(radar) = &mut self.radar {
            radar.zoom(closer);
        }
    }

    /// Key code 15, Tab, once the world has switched the lower part ([`World::switch_lower`]):
    /// the lower part shows the picture window or the stock gauge as the world says. Switching
    /// to the gauge sets `PanelFlags::MACHINE`, shows the window's object chosen on
    /// `item::WINDOW_BUTTON`, sets `item::STOCK_BACK` to draw and tells the panel the hopper
    /// strength. Switching back refreshes the picture window.
    pub fn tab(&mut self, world: &World) {
        let machine = world.panel().machine;
        if machine != self.machine {
            self.set_machine(machine, world.pointing(), world.hopper(LOCAL_PLAYER));
        }
    }

    /// The lower part switched to the stock gauge when `machine` is set and back to the
    /// picture window otherwise, as Tab switches it, with the keyboard player's hopper at
    /// `hopper`.
    fn set_machine(&mut self, machine: bool, pointing: Pointing, hopper: i16) {
        self.machine = machine;
        if machine {
            self.flags |= PanelFlags::MACHINE;
            self.window_button(true, pointing.object);
            self.mark(item::STOCK_BACK, true);
            self.call(PanelCall::Hopper(hopper), pointing);
        } else {
            self.call(PanelCall::Refresh, pointing);
        }
    }

    /// The panel's half of its step after a frame, paused or not, from what the world's half
    /// gave in `frame` ([`World::report_frame`]): the world's calls are taken in the order they
    /// came, each with what the world then said of the pointer's object, and
    /// `PanelFlags::BORDERS` is cleared.
    /// With the panel shown the radar map is drawn when the world plotted its dots, with the
    /// map view at `view`, and the marked items are drawn, the strength bars with the eras of
    /// `eras`.
    ///
    /// The group a button chose went down with [`Panel::press`]. The calls, the buttons, the
    /// radar and the borders flag each touch their own part of the panel, so taking the calls
    /// together leaves what the original's order does.
    pub fn step(&mut self, world: &World, frame: &PanelFrame, view: ScreenPoint, art: &Art<'_>, eras: &Eras) {
        for (call, pointing) in &frame.calls {
            self.call(*call, *pointing);
        }
        self.flags.remove(PanelFlags::BORDERS);
        if !self.shown {
            return;
        }
        if let (Some(radar), Some(dots)) = (&mut self.radar, &frame.dots) {
            radar.redraw(dots, world, view, art.painter());
        }
        self.flags.remove(PanelFlags::PICTURE);
        let look = Look::of(world, eras);
        if look.crane.flyer {
            self.draw_models(world, art);
        }
        self.draw_marked(&look);
    }

    /// Puts the panel, or with it hidden the border alone, round the map view on `surface`.
    /// Everything outside the map view is cleared to 0 first, as the original's screen has
    /// it: the panel's picture is copied over that with pixel 0 left alone, and
    /// the border's pictures are copied whole.
    ///
    /// On a surface that holds a picture larger than the original's ([`Layout::of`]) the
    /// panel and the radar stand at its left edge, centred from top to bottom, and each
    /// border reaches the larger picture's edges: the pieces along the right and bottom move
    /// with those edges, and a piece that runs along an edge stretches, its two ends kept
    /// and its middle repeated between.
    pub fn draw(&self, surface: &mut Surface) {
        let layout = Layout::of(surface);
        let width = i32::from(layout.width());
        let height = i32::from(layout.height());
        let left = if self.shown {
            VIEW_LEFT_SHOWN
        } else {
            VIEW_LEFT_HIDDEN
        };
        let (top, right, bottom) = (VIEW_TOP, width - VIEW_LEFT_HIDDEN, height - VIEW_TOP);
        let down = layout.panel_top();
        for y in 0..height {
            for x in 0..width {
                if !(left..right).contains(&x) || !(top..bottom).contains(&y) {
                    put(surface, (x, y), 0);
                }
            }
        }
        let borders = if self.shown {
            let place = self.art.picture.place;
            let w = i32::from(place.w);
            for (index, pixel) in self.picture.iter().enumerate() {
                let index = i32::try_from(index).unwrap_or(i32::MAX);
                if *pixel != 0 {
                    let at = (
                        i32::from(place.x) + index % w,
                        i32::from(place.y) + down + index / w,
                    );
                    put(surface, at, *pixel);
                }
            }
            &self.art.borders_shown
        } else {
            &self.art.borders_hidden
        };
        for border in borders {
            put_border(surface, border, layout);
        }
        if self.shown
            && let Some(radar) = &self.radar
        {
            radar.draw(surface, down);
        }
    }

    /// The panel's picture.
    #[must_use]
    pub fn picture(&self) -> &[u8] {
        &self.picture
    }

    /// The whole panel drawn again: with the panel shown every item is marked and redrawn and
    /// the whole picture goes to the screen. The border is drawn either way, with
    /// `PanelFlags::BORDERS` set first.
    ///
    /// The redraw marks every item of both lists and sets `item::SLIDER_FILL`,
    /// `item::STOCK_FILL` and `item::HOPPER_FILL` not to draw, and `item::STOCK_FILL` and
    /// `item::STOCK_BACK` too while the lower part shows the picture window. It then swaps the
    /// group buttons, sets `PanelFlags::ALL` and draws the marked items, the window's models
    /// first when `drawing` gives the world and the art.
    fn redraw(&mut self, look: &Look, drawing: Option<(&World, &Art<'_>)>) {
        if self.shown {
            for slot in self.back.iter_mut().chain(&mut self.front) {
                slot.draw = true;
            }
            for number in [item::SLIDER_FILL, item::STOCK_FILL, item::HOPPER_FILL] {
                self.hide(number);
            }
            if !self.machine {
                self.hide(item::STOCK_FILL);
                self.hide(item::STOCK_BACK);
            }
            self.swap_buttons(self.group, self.group);
            self.flags |= PanelFlags::ALL;
            if let Some((world, art)) = drawing.filter(|_| look.crane.flyer) {
                self.draw_models(world, art);
            }
            self.draw_marked(look);
            self.flags.remove(PanelFlags::PICTURE);
            if let Some(radar) = &mut self.radar {
                radar.covered();
            }
        }
        self.flags.remove(PanelFlags::BORDERS);
    }

    /// One of the world's calls, with what the world says of the pointer's object.
    fn call(&mut self, call: PanelCall, pointing: Pointing) {
        match call {
            PanelCall::Refresh => self.refresh(pointing),
            PanelCall::Picked => self.picked(pointing),
            PanelCall::Hit => self.hit(PanelFlags::BARS, pointing, false),
            PanelCall::Lost => self.hit(PanelFlags::WINDOW, pointing, false),
            PanelCall::PieceHit => self.hit(PanelFlags::BARS, pointing, true),
            PanelCall::Hopper(strength) => self.set_hopper(strength),
            PanelCall::Carrier(strength) => self.set_carrier(strength),
            PanelCall::Stock(stock) => self.set_stock(stock),
            PanelCall::Slider(progress) => self.set_slider(progress),
        }
    }

    /// The hopper's gauge from the keyboard player's hopper `strength`. `PanelFlags::HOPPER`
    /// and `item::HOPPER_BACK` are set, the record shows `item::HOPPER_FILL` from the scale's
    /// offset down, and `item::HOPPER_MARK` stands at the top of the fill.
    fn set_hopper(&mut self, strength: i16) {
        self.flags |= PanelFlags::HOPPER;
        self.mark(item::HOPPER_BACK, true);
        let Some((_, fill)) = self.place(item::HOPPER_FILL) else {
            return;
        };
        let off = gauge::offset(self.size(item::CARRIER_FILL).1, i32::from(strength), HOPPER_MOST);
        self.hopper = fill.cut(item::HOPPER_FILL, off);
        let mark = self.size(item::HOPPER_MARK).1;
        self.move_item(item::HOPPER_MARK, None, Some(fill.y + off - (mark >> 1)));
    }

    /// The carrier's gauge, from what it holds or `None` once it lets go, with
    /// `PanelFlags::CARRIER` set. With an object, `item::CARRIER_HELD` is set to draw and
    /// `item::CARRIER_EMPTY` not, and the record shows `item::CARRIER_FILL` from the offset of
    /// the object's strength. With none, `item::CARRIER_EMPTY` is set to draw and
    /// `item::CARRIER_HELD` not, and the record shows `item::CARRIER_EMPTY_FILL` from the
    /// offset kept from the last call. `item::CARRIER_MARK` stands at the record's top.
    fn set_carrier(&mut self, strength: Option<i16>) {
        self.flags |= PanelFlags::CARRIER;
        let height = self.size(item::CARRIER_FILL).1;
        let (fill, off) = if let Some(strength) = strength {
            self.mark(item::CARRIER_HELD, true);
            self.mark(item::CARRIER_EMPTY, false);
            let off = gauge::offset(height, i32::from(strength), CARRIER_MOST);
            (item::CARRIER_FILL, off)
        } else {
            self.mark(item::CARRIER_EMPTY, true);
            self.mark(item::CARRIER_HELD, false);
            (item::CARRIER_EMPTY_FILL, self.kept)
        };
        if let Some((_, place)) = self.place(fill) {
            self.carrier = place.cut(fill, off);
        }
        self.kept = if strength.is_some() { off } else { 0 };
        let mark = self.size(item::CARRIER_MARK).1;
        self.move_item(item::CARRIER_MARK, None, Some(self.carrier.y - (mark >> 1)));
    }

    /// The stock gauge. `PanelFlags::WINDOW_STOCK` and `PanelFlags::STOCK` are set,
    /// `item::STOCK_BACK` is set to draw while the lower part shows the stock gauge, and the
    /// record shows the bottom of `item::STOCK_FILL` to the height the stock fills.
    fn set_stock(&mut self, stock: u16) {
        self.flags |= PanelFlags::WINDOW_STOCK | PanelFlags::STOCK;
        if self.machine {
            self.mark(item::STOCK_BACK, true);
        }
        if let Some((_, fill)) = self.place(item::STOCK_FILL) {
            let filled = gauge::stock_fill(fill.h, stock);
            self.stock = fill.cut(item::STOCK_FILL, fill.h - filled);
        }
    }

    /// The slider. When its place for `progress` differs from the last, `PanelFlags::SLIDER`
    /// is set, `item::SLIDER_BACK` is set to draw, and `item::SLIDER_MARK` moves across by the
    /// difference and is set to draw.
    fn set_slider(&mut self, progress: u16) {
        let width = self.size(item::SLIDER_FILL).0;
        let place = gauge::slider(width, i32::from(progress));
        if place == self.slider {
            return;
        }
        self.flags |= PanelFlags::SLIDER;
        self.mark(item::SLIDER_BACK, true);
        let moved = place - self.slider;
        if let Some((list, index)) = self.find(item::SLIDER_MARK) {
            let slot = &mut self.slots_mut(list)[index];
            slot.x += moved;
            slot.draw = true;
        }
        self.slider = place;
    }

    /// The panel's first part of its step: the button whose ids hold the key `code`. The
    /// button found the step before goes back up unless it is this one or the group shown;
    /// the one found now goes down unless it is the group shown. A group button found is
    /// given back for the world to choose ([`FrameReport`](tt_world::FrameReport)), and its
    /// group is shown with the buttons swapped.
    pub fn press(&mut self, code: Option<Taken>) -> Option<Group> {
        let group = self.find_button(code).and_then(Group::new)?;
        let old = self.group;
        self.group = group.raw();
        self.swap_buttons(self.group, old);
        Some(group)
    }

    fn find_button(&mut self, code: Option<Taken>) -> Option<u8> {
        let whole = code.and_then(Taken::whole);
        let found = whole.and_then(|whole| self.find_id(whole));
        if let Some((list, index)) = self.found
            && Some((list, index)) != found
            && self.is_button(list, index)
            && self.number(list, index) != self.group
        {
            self.show_frame(list, index, button_frame::UP);
        }
        let group = found
            .filter(|(list, index)| self.is_button(*list, *index))
            .map(|(list, index)| {
                if self.number(list, index) != self.group {
                    self.show_frame(list, index, button_frame::DOWN);
                }
                self.number(list, index)
            });
        self.found = found;
        group.filter(|group| *group < Self::GROUPS)
    }

    /// Group `old`'s button goes up and `group`'s down, both set to draw.
    fn swap_buttons(&mut self, group: u8, old: u8) {
        for (number, frame) in [(old, button_frame::UP), (group, button_frame::DOWN)] {
            if let Some((list, index)) = self.find(number) {
                self.show_frame(list, index, frame);
            }
        }
    }

    /// The marked items drawn with the panel shown, while the keyboard player has a flyer.
    /// The hopper, the window (the picture window, or the stock gauge while the lower part
    /// shows it), the slider and the carrier each go by their flag; the slider's is cleared
    /// and marks nothing. `PanelFlags::STOCK` is cleared only while the stock gauge shows, as
    /// the world's half drops the pointer's object then.
    fn draw_marked(&mut self, look: &Look) {
        if !look.crane.flyer {
            return;
        }
        if look.crane.holding {
            self.hide(item::CARRIER_EMPTY);
        } else {
            self.hide(item::CARRIER_HELD);
        }
        self.draw_list(List::Back);
        if self.flags.contains(PanelFlags::HOPPER) {
            self.mark(item::HOPPER_MARK, true);
            self.copy(self.hopper);
            self.flags.remove(PanelFlags::HOPPER);
        }
        if self.machine {
            self.draw_machine_window();
        } else {
            self.draw_window(look);
        }
        self.flags.remove(PanelFlags::SLIDER);
        if self.flags.contains(PanelFlags::CARRIER) {
            self.copy(self.carrier);
            self.hide(item::CARRIER_FILL);
            self.hide(item::CARRIER_EMPTY_FILL);
            self.flags.remove(PanelFlags::CARRIER);
        }
        self.draw_list(List::Front);
        if self.machine && self.flags.contains(PanelFlags::STOCK) {
            self.copy(self.stock);
            self.flags.remove(PanelFlags::STOCK);
        }
    }

    /// Each marked item of `list` is drawn and unmarked.
    fn draw_list(&mut self, list: List) {
        for index in 0..self.slots(list).len() {
            if self.slots(list)[index].draw {
                self.draw_item(list, index);
                self.slots_mut(list)[index].draw = false;
            }
        }
    }

    /// The item's frame into the panel's picture at its place, pixel 0 left alone.
    /// An item its data flags as hidden is never drawn. `item::WINDOW` draws its own picture.
    fn draw_item(&mut self, list: List, index: usize) {
        let item = &self.items(list)[index];
        let slot = self.slots(list)[index];
        if item.hidden {
            return;
        }
        let (w, h) = (i32::from(item.place.w), i32::from(item.place.h));
        if item.number == item::WINDOW {
            let window = std::mem::take(&mut self.window);
            self.blit((slot.x, slot.y, w, h), |at| window.get(at).copied());
            self.window = window;
            return;
        }
        let Some(pixels) = item.frames.get(slot.frame).copied().flatten() else {
            return;
        };
        self.blit((slot.x, slot.y, w, h), |at| pixels.get(at).copied());
    }

    /// The record's pixels into the panel's picture, its rows packed one after another, pixel 0
    /// left alone. A pixel the record names outside its item's frame is left out.
    fn copy(&mut self, record: Record) {
        let Some((number, start)) = record.source else {
            return;
        };
        let Some(pixels) = self
            .find(number)
            .and_then(|(list, index)| self.frame_of(list, index, 0))
        else {
            return;
        };
        let start = i64::from(start);
        self.blit((record.x, record.y, record.w, record.h), |at| {
            let at = start + i64::try_from(at).ok()?;
            pixels.get(usize::try_from(at).ok()?).copied()
        });
    }

    /// Copies `w` × `h` pixels, the one at `i` read from `pixel(i)`, into the panel's picture
    /// at (`x`, `y`), leaving out pixel 0 and what falls outside the picture.
    fn blit(&mut self, (x, y, w, h): (i32, i32, i32, i32), pixel: impl Fn(usize) -> Option<u8>) {
        let place = self.art.picture.place;
        let (width, height) = (i32::from(place.w), i32::from(place.h));
        for row in 0..h.max(0) {
            for column in 0..w.max(0) {
                let (px, py) = (x + column, y + row);
                let read = usize::try_from(row * w + column).ok().and_then(&pixel);
                if let Some(value) = read.filter(|value| *value != 0)
                    && (0..width).contains(&px)
                    && (0..height).contains(&py)
                    && let Ok(at) = usize::try_from(py * width + px)
                {
                    self.picture[at] = value;
                }
            }
        }
    }

    fn items(&self, list: List) -> &'a [Item<'a>] {
        match list {
            List::Back => &self.art.back,
            List::Front => &self.art.front,
        }
    }

    fn slots(&self, list: List) -> &[Slot] {
        match list {
            List::Back => &self.back,
            List::Front => &self.front,
        }
    }

    fn slots_mut(&mut self, list: List) -> &mut [Slot] {
        match list {
            List::Back => &mut self.back,
            List::Front => &mut self.front,
        }
    }

    fn number(&self, list: List, index: usize) -> u8 {
        self.items(list)[index].number
    }

    fn frame_of(&self, list: List, index: usize, frame: usize) -> Option<&'a [u8]> {
        self.items(list)[index].frames.get(frame).copied().flatten()
    }

    /// Buttons are the group buttons and the ally buttons.
    fn is_button(&self, list: List, index: usize) -> bool {
        let number = self.number(list, index);
        item::GROUP_BUTTONS.contains(&number) || item::ALLY_BUTTONS.contains(&number)
    }

    /// The first item numbered `number` on the front list, or failing that on
    /// the back list.
    fn find(&self, number: u8) -> Option<(List, usize)> {
        [List::Front, List::Back].into_iter().find_map(|list| {
            let items = self.items(list);
            items
                .iter()
                .position(|item| item.number == number)
                .map(|index| (list, index))
        })
    }

    /// The first item with `id` among its ids, front list first.
    fn find_id(&self, id: u16) -> Option<(List, usize)> {
        [List::Front, List::Back].into_iter().find_map(|list| {
            let items = self.items(list);
            items
                .iter()
                .position(|item| item.ids.contains(&id))
                .map(|index| (list, index))
        })
    }

    /// The place of the first item numbered `number`, as it now stands.
    fn place(&self, number: u8) -> Option<(List, Place)> {
        let (list, index) = self.find(number)?;
        let (item, slot) = (&self.items(list)[index], self.slots(list)[index]);
        Some((
            list,
            Place {
                x: slot.x,
                y: slot.y,
                w: i32::from(item.place.w),
                h: i32::from(item.place.h),
            },
        ))
    }

    /// The width and height of the first item numbered `number`, 0 for none.
    fn size(&self, number: u8) -> (i32, i32) {
        self.place(number).map_or((0, 0), |(_, place)| (place.w, place.h))
    }

    fn move_item(&mut self, number: u8, x: Option<i32>, y: Option<i32>) {
        if let Some((list, index)) = self.find(number) {
            let slot = &mut self.slots_mut(list)[index];
            slot.x = x.unwrap_or(slot.x);
            slot.y = y.unwrap_or(slot.y);
        }
    }

    /// Marks the first item numbered `number` to draw or not.
    fn mark(&mut self, number: u8, draw: bool) {
        if let Some((list, index)) = self.find(number) {
            self.slots_mut(list)[index].draw = draw;
        }
    }

    /// The first item numbered `number` is set not to draw.
    fn hide(&mut self, number: u8) {
        self.mark(number, false);
    }

    fn show_frame(&mut self, list: List, index: usize, frame: usize) {
        let slot = &mut self.slots_mut(list)[index];
        slot.frame = frame;
        slot.draw = true;
    }
}

/// A box on the screen as the panel works it out: an item's place as it now stands, or a box
/// of the column the models are drawn in. Its left column, top row, width and height.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct Place {
    x: i32,
    y: i32,
    w: i32,
    h: i32,
}

impl Place {
    /// The record that shows the item numbered `number` from `off` rows down: the rows from
    /// there to the bottom, the first pixel `off` rows into its frame 0.
    fn cut(self, number: u8, off: i32) -> Record {
        Record {
            x: self.x,
            y: self.y + off,
            w: self.w,
            h: self.h - off,
            source: Some((number, off * self.w)),
        }
    }
}

/// Puts `pixel` at (`x`, `y`) of the screen on `surface`.
fn put(surface: &mut Surface, (x, y): (i32, i32), pixel: u8) {
    let width = i32::from(surface.width());
    let (x, y) = (x + i32::from(picture::LEFT), y + i32::from(picture::TOP));
    if (0..width).contains(&x)
        && (0..i32::from(surface.height())).contains(&y)
        && let Ok(at) = usize::try_from(y * width + x)
    {
        surface.pixels_mut()[at] = pixel;
    }
}

/// A border's picture copied whole onto the screen at its place.
///
/// In a picture of `layout` larger than the original's, a border in the original's last 8
/// columns or rows moves with the right or bottom edge, and one that runs along an edge to
/// within 8 of its end stretches by as much as the picture grew that way: its first half
/// stays at its start, its second half moves to its new end, and its middle column or row
/// is repeated between them.
fn put_border(surface: &mut Surface, picture: &Picture<'_>, layout: Layout) {
    const EDGE: i32 = 8;
    let place = picture.place;
    let (x, y, w, h) = (
        i32::from(place.x),
        i32::from(place.y),
        i32::from(place.w),
        i32::from(place.h),
    );
    let (original_w, original_h) = (i32::from(picture::WIDTH), i32::from(picture::HEIGHT));
    let grown = (
        i32::from(layout.width()) - original_w,
        i32::from(layout.height()) - original_h,
    );
    let x = if x >= original_w - EDGE { x + grown.0 } else { x };
    let y = if y >= original_h - EDGE { y + grown.1 } else { y };
    let new_w = if w > h && x + w >= original_w - EDGE {
        w + grown.0
    } else {
        w
    };
    let new_h = if h > w && y + h >= original_h - EDGE {
        h + grown.1
    } else {
        h
    };
    let row_length = usize::from(place.w);
    for j in 0..new_h {
        for i in 0..new_w {
            let source = stretched(j, h, new_h) * row_length + stretched(i, w, new_w);
            if let Some(&pixel) = picture.pixels.get(source) {
                put(surface, (x + i, y + j), pixel);
            }
        }
    }
}

/// The place along a strip `length` long that place `at` of it stretched to `stretched`
/// shows: its first half where it was, its second half at the new end, and its middle
/// between.
fn stretched(at: i32, length: i32, stretched: i32) -> usize {
    let half = length / 2;
    let from = if at < half {
        at
    } else if at >= stretched - (length - half) {
        at - (stretched - length)
    } else {
        half
    };
    usize::try_from(from).unwrap_or(0)
}
