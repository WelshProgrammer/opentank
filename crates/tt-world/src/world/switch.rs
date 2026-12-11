//! Switches: the step that takes a press and the two ways one changes.

use super::World;
use crate::effect::{Picture, picture};
use crate::object::{Kind, Switch, SwitchMode};
use crate::sound::Sample;

impl Switch {
    /// The picture animation a switch starts as it turns on, and as it turns off or is
    /// made: the pair [`picture::switch`] gives its kind. A kind above 4 starts none.
    pub(crate) fn picture(&self) -> Option<Picture> {
        picture::switch(self.kind, self.on).and_then(Picture::start)
    }

    /// One step of a switch, which says whether it is to turn on (`Some(true)`), turn off
    /// (`Some(false)`) or stay.
    ///
    /// - Once: a press is taken, and turns on a switch that is off.
    /// - Toggle: a press is taken, and with the count at 0 it turns the switch over
    ///   and the count becomes the time. Then a count that is not 0 loses 1.
    /// - Timed: a press is taken, and turns on a switch that is off with the count at
    ///   the time. A switch that is on is turned off on the step that finds its count at
    ///   0, and loses 1 from it otherwise.
    /// - Any other mode keeps its press and stays, and is warned of. The switch's object
    ///   number is not to hand here, so two such switches of the same kind and time share
    ///   one warning.
    pub(crate) fn step(&mut self) -> Option<bool> {
        let pressed = std::mem::take(&mut self.pressed);
        match self.mode {
            SwitchMode::Once => (pressed && !self.on).then_some(true),
            SwitchMode::Toggle => {
                let turned = (pressed && self.count == 0).then(|| {
                    self.count = self.time;
                    !self.on
                });
                self.count = self.count.saturating_sub(1);
                turned
            }
            SwitchMode::Timed => {
                if pressed && !self.on {
                    self.count = self.time;
                    return Some(true);
                }
                if !self.on {
                    return None;
                }
                if self.count == 0 {
                    return Some(false);
                }
                self.count -= 1;
                None
            }
            SwitchMode::Other(mode) => {
                tt_formats::unknown_id!(
                    tt_formats::report::Scope::Level,
                    called "switch mode",
                    mode,
                    key = (self.kind, self.time),
                    kind = self.kind,
                    on = self.on,
                    pressed,
                    time = self.time,
                    count = self.count
                );
                self.pressed = pressed;
                None
            }
        }
    }
}

impl World {
    /// The step of the switch at `index`. One that turns on plays
    /// [`Sample::SWITCH_TURNS_ON`], and one that turns off makes no sound. Either starts
    /// the picture animation of the new state, where the switch's kind has one.
    pub(super) fn step_switch(&mut self, index: usize, mut switch: Switch) {
        let turned = switch.step();
        if let Some(on) = turned {
            switch.on = on;
            if let Some(picture) = switch.picture() {
                self.sim.objects[index].picture = Some(picture);
            }
        }
        self.sim.objects[index].kind = Kind::Switch(switch);
        if turned == Some(true) {
            self.play(Sample::SWITCH_TURNS_ON, index);
        }
    }

    /// Presses the switch at `index` for its next step to take, as
    /// [`TriggerAction::PressSwitch`](tt_formats::level::TriggerAction::PressSwitch) does.
    /// A magnet keeps the press for a
    /// [`Requests::COMPARE`](crate::magnet::Requests::COMPARE) request to find. Any other
    /// object ignores it.
    pub(crate) fn press_switch(&mut self, index: usize) {
        if let Some(crane) = self
            .sim
            .cranes
            .iter_mut()
            .find(|crane| crane.magnet.index() == index)
        {
            crane.switch.press();
        } else if let Kind::Switch(switch) = &mut self.sim.objects[index].kind {
            switch.pressed = true;
        }
    }
}
