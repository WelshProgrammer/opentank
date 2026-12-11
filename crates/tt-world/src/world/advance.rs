//! What the local seat gives the world: the inputs of a step, the report of a frame and what
//! the frame saw, each taken by one entry that makes the world's calls in a fixed order.

use super::{Name, PanelFrame, Tables, World};
use crate::local::input::Buttons;
use crate::local::panel::Group;
use crate::local::steer::{Pressed, Steering};
use crate::local::view::MapView;
use crate::magnet::Button;

/// What the local seat gives one step of the world.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Inputs {
    /// Whether a spoken message is playing as the step starts.
    pub speaking: bool,
    /// The keys that steer the crane, with the directions the last step's key code added.
    pub keys: Pressed,
    /// The pair of pushes the step's input record makes.
    pub push: [i32; 2],
    /// The buttons of the step's input record, with what was pressed and released since the
    /// last step.
    pub buttons: Buttons,
}

/// What the local seat's frame tells the world on each pass, paused or not.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FrameReport {
    /// The map view of the frame, which the drawing's pass over the instances tests.
    pub view: MapView,
    /// Whether a spoken message is playing once the step's sounds have been started.
    pub speaking: bool,
    /// Whether the whole screen is drawn again at the end of the panel's step.
    pub redrawn: bool,
    /// The group whose button the pass's key code pressed on the panel.
    pub pressed: Option<Group>,
}

/// What a frame saw of the world once the frame pass had changed it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Observed<'a> {
    /// The objects the frame gave to the drawing, each by when it was made among the
    /// instances, with whether its model or picture reached the picture.
    pub drawn: &'a [(u64, bool)],
    /// The liquid systems of the pools of quicksand found in view with their stage above 0.
    pub stirred: &'a [u8],
}

impl World {
    /// One step of the world with the local seat's `inputs`. The keys and the pushes steer
    /// the local player's crane with `steering`, the second button switches its magnet with
    /// `button`, the buttons held are noted for the triggers that test them, the pointer
    /// steps, and then the world takes its step ([`World::step`]). The order is the
    /// original's.
    pub fn advance(
        &mut self,
        inputs: Inputs,
        steering: &mut Steering,
        button: &mut Button,
        tables: &Tables<'_>,
    ) {
        self.set_speaking(inputs.speaking);
        self.steer(steering, inputs.keys, inputs.push, tables.trig);
        self.switch_magnet(button, inputs.buttons);
        self.hold_buttons(
            inputs.buttons.contains(Buttons::ACT),
            inputs.buttons.contains(Buttons::MAGNET),
        );
        self.step_pointer(inputs.buttons, tables);
        self.step(tables);
    }

    /// The world's part of drawing a frame, run after every pass, paused or not. It passes
    /// over the instances in the report's view ([`World::drawing_pass`]), moves the pop-ups
    /// on, takes the panel's step with the group the report says was pressed, and draws the
    /// whole screen again ([`World::draw_again`]) when the report asks. Gives what the
    /// panel's half of its step draws from, which nothing in the redraw changes.
    ///
    /// The radar map's plot, run from the panel's step, watches the part-o-matics a second
    /// time in the frame and steps the beaming tanks' counts. A world with no panel steps as
    /// one with the panel shown.
    pub fn report_frame(&mut self, report: &FrameReport, tables: &Tables<'_>) -> PanelFrame {
        self.drawing_pass(tables, &report.view);
        self.advance_pop_ups();
        self.set_speaking(report.speaking);
        let panel = self.step_panel(report.pressed);
        if report.redrawn {
            self.draw_again(tables, &report.view);
        }
        panel
    }

    /// Takes what a frame `observed` once the frame pass had changed the world: which
    /// objects were drawn ([`World::note_drawn`]) and which quicksand was stirred
    /// ([`World::note_stirred`]). Gives the name to draw over the map, if any
    /// ([`World::name_frame`]).
    pub fn note_frame(&mut self, observed: Observed<'_>) -> Option<Name> {
        let name = self.name_frame();
        self.note_drawn(observed.drawn);
        self.note_stirred(observed.stirred);
        name
    }
}
