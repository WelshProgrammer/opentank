//! The world's half of the panel's step, which runs on every drawn frame, paused or not:
//! the calls to the panel taken with what the world says of the pointer's object, the group
//! a button chose, the part-o-matic watch, the radar map's plot and the picture window's two
//! changes to the pointer's object. Whoever draws the panel takes what it gives.

use super::{Dot, LOCAL_PLAYER, World};
use crate::local::panel::{Group, PanelCall, PanelState, Pointing};

/// What the world's half of the panel's step gives whoever draws the panel.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PanelFrame {
    /// The world's calls to the panel in the order they were made, each with what the world
    /// said of the pointer's object as it was taken.
    pub calls: Vec<(PanelCall, Pointing)>,
    /// The radar map's dots in the order they are drawn, when a redraw was due with the
    /// panel shown.
    pub dots: Option<Vec<Dot>>,
}

impl World {
    /// What the panel is set to show, and the radar map's clock.
    #[must_use]
    pub fn panel(&self) -> PanelState {
        self.local.panel
    }

    /// The panel set to `state`, as a quicksave's load leaves it.
    pub fn set_panel(&mut self, state: PanelState) {
        self.local.panel = state;
    }

    /// Key code 20, T: the panel is shown or hidden. Shown, it is drawn whole, which marks
    /// the stock gauge to draw.
    pub fn switch_panel(&mut self) {
        self.local.panel.shown = !self.local.panel.shown;
        if self.local.panel.shown {
            self.local.stock_marked = true;
        }
    }

    /// Key code 15, Tab: while the keyboard player has a part-o-matic the lower part
    /// switches between the picture window and the stock gauge, and switched to the gauge
    /// it marks the gauge to draw. Says whether it switched.
    pub fn switch_lower(&mut self) -> bool {
        if self.part_o_matic(LOCAL_PLAYER).is_none() {
            return false;
        }
        self.local.panel.machine = !self.local.panel.machine;
        if self.local.panel.machine {
            self.local.stock_marked = true;
        }
        true
    }

    /// What the world says of the pointer's object to a refresh of the picture window.
    #[must_use]
    pub fn pointing(&self) -> Pointing {
        Pointing {
            object: self.pointed().is_some(),
            chosen: self.pointed_is_chosen(),
            tank: self.bar_tank(),
        }
    }

    /// The world's half of the panel's step, in the original's order, with `pressed` the
    /// group whose button the frame's key code pressed.
    ///
    /// 1. With the panel shown the radar's toggle flips, which makes a redraw due every
    ///    other frame.
    /// 2. The calls to the panel are taken.
    /// 3. A group pressed is shown and chosen ([`World::choose_group`]), and the calls are
    ///    taken.
    /// 4. The part-o-matic watch runs ([`World::watch_machines`]), and the calls are taken.
    /// 5. With the panel shown a redraw that is due is no longer and the radar map's dots
    ///    are plotted ([`World::radar_dots`]), and either way the calls are taken.
    /// 6. With the panel shown, the pointer's last object is forgotten if the last step
    ///    freed it ([`World::forget_freed_pointed`]). Then, when the keyboard player has a
    ///    flyer and the lower part shows a stock gauge marked to draw, the mark is cleared
    ///    and the pointer's object dropped ([`World::clear_pointed`]).
    ///
    /// The stock gauge is marked to draw by a call telling the stock, by Tab switching to
    /// the gauge and by the panel drawn whole while shown, which the level's set-up and a
    /// load do.
    pub(crate) fn step_panel(&mut self, pressed: Option<Group>) -> PanelFrame {
        let mut frame = PanelFrame::default();
        let shown = self.local.panel.shown;
        if shown {
            let radar = &mut self.local.panel.radar;
            let was = radar.toggle;
            radar.toggle = !was;
            if was {
                radar.due = true;
            }
        }
        self.take_calls(&mut frame.calls);
        if let Some(group) = pressed {
            self.local.panel.group = group;
            self.choose_group(group.raw());
            self.take_calls(&mut frame.calls);
        }
        self.watch_machines();
        self.take_calls(&mut frame.calls);
        if shown {
            if self.local.panel.radar.due {
                self.local.panel.radar.due = false;
                frame.dots = Some(self.radar_dots());
            }
            self.take_calls(&mut frame.calls);
            self.forget_freed_pointed();
            let flyer = self.flyer(LOCAL_PLAYER).is_some();
            if flyer && self.local.panel.machine && self.local.stock_marked {
                self.local.stock_marked = false;
                self.clear_pointed();
            }
        }
        frame
    }

    /// The calls to the panel since they were last taken, each with what the world says of
    /// the pointer's object now, onto `calls`. A call telling the stock marks the stock
    /// gauge to draw.
    fn take_calls(&mut self, calls: &mut Vec<(PanelCall, Pointing)>) {
        let pointing = self.pointing();
        for call in std::mem::take(&mut self.local.panel_calls) {
            if matches!(call, PanelCall::Stock(_)) {
                self.local.stock_marked = true;
            }
            calls.push((call, pointing));
        }
    }
}
