//! The crane's magnet: the button that asks for a switch, the request a switch order
//! leaves, the state the magnet's step keeps, and the sums of choosing a target and
//! pulling it.

#[cfg(test)]
mod tests;

use tt_formats::Fixed;
use tt_formats::player::Player;
use tt_maths::{float_term, float_term_of_singles, rounded};

use crate::local::input::Buttons;
use crate::object::ObjectNumber;
use crate::order::{Action, Order};

/// The switch button from step to step, which acts on the step [`Buttons::MAGNET`] goes
/// down.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, serde::Serialize, serde::Deserialize)]
pub struct Button {
    held: bool,
}

impl Button {
    /// One step with `buttons`: whether the switch button has gone down since the step
    /// before.
    pub fn pressed(&mut self, buttons: Buttons) -> bool {
        let held = buttons.contains(Buttons::MAGNET);
        let pressed = held && !self.held;
        self.held = held;
        pressed
    }
}

/// The switch order built for `flyer`, the flyer of `player`.
#[must_use]
pub fn switch_order(flyer: ObjectNumber, player: Player) -> Order {
    Order {
        player,
        object: flyer.raw(),
        action: Action::SwitchMagnet,
    }
}

bitflags::bitflags! {
    /// What has been asked of a magnet.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, serde::Serialize, serde::Deserialize)]
    pub struct Requests: u8 {
        /// Switch, which a switch order sets.
        const SWITCH = 1 << 0;
        /// Switch when the magnet's state differs from the value it is compared with.
        const COMPARE = 1 << 1;
    }
}

/// Which way a magnet has just been switched.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Switched {
    /// From off to on.
    On,
    /// From on to off.
    Off,
}

/// A magnet's state: the requests, whether it is on, and the value a
/// [`Requests::COMPARE`] request compares that with.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, serde::Serialize, serde::Deserialize)]
pub struct Magnet {
    requests: Requests,
    on: bool,
    compared: u8,
}

impl Magnet {
    /// Whether the magnet is on.
    #[must_use]
    pub fn is_on(&self) -> bool {
        self.on
    }

    /// The requests not yet taken up.
    #[must_use]
    pub fn requests(&self) -> Requests {
        self.requests
    }

    /// Adds `requests` to what has been asked of the magnet.
    pub fn ask(&mut self, requests: Requests) {
        self.requests |= requests;
    }

    /// [`TriggerAction::PressSwitch`](tt_formats::level::TriggerAction::PressSwitch) on the
    /// magnet: sets the bit of value 2 in the compared value, which then differs from the
    /// magnet's state, 0 or 1.
    pub fn press(&mut self) {
        self.compared |= 2;
    }

    /// The switching of the magnet's step, and which way it went when it did.
    ///
    /// A [`Requests::COMPARE`] is cleared and becomes a [`Requests::SWITCH`] when the state
    /// differs from the compared value. A [`Requests::SWITCH`] is cleared and the magnet
    /// changes over.
    pub fn step(&mut self) -> Option<Switched> {
        if self.requests.contains(Requests::COMPARE) {
            self.requests.remove(Requests::COMPARE);
            if u8::from(self.on) != self.compared {
                self.requests.insert(Requests::SWITCH);
            }
        }
        if !self.requests.contains(Requests::SWITCH) {
            return None;
        }
        self.requests.remove(Requests::SWITCH);
        self.on = !self.on;
        Some(if self.on { Switched::On } else { Switched::Off })
    }
}

/// The distance across the ground within which a magnet takes an object, as [`distance`]
/// measures it: 4 map points squared.
pub const REACH: i32 = 262_144;

/// What the best distance of a search starts at.
pub const FARTHEST: i32 = 8_388_608;

/// How far across the ground an object at the world position `object` is from a magnet at
/// `magnet`, when the magnet can take it: the object is below the magnet and the squares of
/// the x and z differences ([`float_term_of_singles`]) add up to less than [`REACH`]. `None`
/// for an object above the magnet, level with it or too far off.
#[must_use]
pub fn distance(magnet: [i32; 3], object: [i32; 3]) -> Option<i32> {
    let [dx, _, dz] = [0, 1, 2].map(|axis| magnet[axis].wrapping_sub(object[axis]));
    let across = float_term_of_singles(dx, dx).wrapping_add(float_term_of_singles(dz, dz));
    (object[1] < magnet[1] && across < REACH).then_some(across)
}

/// The point a magnet pulls its target to: the magnet's world position less `reach` along
/// `y_axis`, the y column of its world matrix.
#[must_use]
pub fn pull_point(position: [i32; 3], y_axis: [i32; 3], reach: i32) -> [i32; 3] {
    [0, 1, 2].map(|axis| position[axis].wrapping_add(float_term(reach.wrapping_neg(), y_axis[axis])))
}

/// The velocity the pull gives a target at the world position `target`: half of what
/// separates it from `point` on each axis, rounded down.
#[must_use]
pub fn pull(point: [i32; 3], target: [i32; 3]) -> [i32; 3] {
    [0, 1, 2].map(|axis| point[axis].wrapping_sub(target[axis]).div_euclid(2))
}

/// The velocity a carrier takes when an object is hung from it: on each axis, the
/// weighted mean of the object's velocity and the carrier's ([`float_term_of_singles`],
/// then [`rounded`]). Nothing tests the weights: two that add up to 0 give −2,147,483,648 on
/// every axis.
#[must_use]
pub fn shared_velocity(carrier: (i32, [i32; 3]), object: (i32, [i32; 3])) -> [i32; 3] {
    let weight = carrier.0.wrapping_add(object.0);
    let shared = |axis: usize| {
        let moving = float_term_of_singles(object.1[axis], object.0)
            .wrapping_add(float_term_of_singles(carrier.1[axis], carrier.0));
        rounded(f64::from(moving) / f64::from(weight) * f64::from(Fixed::ONE.0))
    };
    [0, 1, 2].map(shared)
}
