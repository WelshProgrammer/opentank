//! The chosen tanks and the orders the pointer gives them: the selection's routines, the
//! orders at a target and the move orders.

use tt_formats::objects::Part;

use super::{HUMAN_PLAYER, LOCAL_PLAYER, NO_OWNER, World};
use crate::drive::{Entrant, Load, Square, mask, shut, wheel_class};
use crate::local::panel::PanelCall;
use crate::local::selection::Selection;
use crate::local::speech::Message;
use crate::marker::MarkerAnimation;
use crate::object::{Kind, ObjectNumber};
use crate::order::{Action, Order};

/// The steps an object pulses for when the chosen tanks are sent at it.
const ORDER_PULSE: u8 = 12;

/// What an order's 16-bit values count: 256ths of a map point.
const PLACE_UNIT: i32 = 256;

/// A map point in 16.16.
const POINT: i32 = 65_536;

/// What a tank's own load counts for each thing it carries: 1 for a transmitter
/// and 3 for anything else.
const TRANSMITTER_LOAD: u32 = 1;
const OTHER_LOAD: u32 = 3;

/// What the chosen tanks are sent at.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum Aim {
    /// The object at this place in the world's list.
    Object(usize),
    /// A position in the world.
    Place([i32; 3]),
}

/// A 16.16 value of a position as an order carries it, in 256ths of a map point: over 256
/// toward 0, cut to 16 bits.
fn position_in_256ths(value: i32) -> u16 {
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "the builders keep the low 16 bits"
    )]
    let word = (value / PLACE_UNIT) as u16;
    word
}

/// The square a position is on, as the move orders and the pointer over open ground take
/// it: x and z each divided by a map point towards 0, wrapping at 256.
pub(super) fn order_square_of([x, _, z]: [i32; 3]) -> Square {
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "the routines keep the low 8 bits"
    )]
    let byte = |value: i32| (value / POINT) as u8;
    (byte(x), byte(z))
}

/// The distance a move order of `n` tanks lets each stop within, in 256ths of a map point:
/// 0 for one tank, otherwise 2 × 362 × 2, 3 or 4 for up to 9, up to 25 and more tanks.
pub(super) fn spread(n: usize) -> u16 {
    const ROOT: u16 = 362;
    match n {
        0 | 1 => 0,
        2..=9 => 2 * ROOT * 2,
        10..=25 => 2 * ROOT * 3,
        _ => 2 * ROOT * 4,
    }
}

impl World {
    /// The tanks the player at the keyboard has chosen.
    #[must_use]
    pub fn selection(&self) -> &Selection {
        &self.local.selection
    }

    /// The radar dish of the tank at `tank`: its last part, when that is a
    /// live radar dish.
    pub(super) fn radar_of(&self, tank: usize) -> Option<usize> {
        let last = self.sim.objects.get(tank)?.parts().last()?.index();
        let part = &self.sim.objects[last];
        (!part.gone && matches!(part.kind, Kind::Part(Part::Radar(_)))).then_some(last)
    }

    /// Starts the marker animation `of` gives for the tank's rank on the radar dish of the
    /// tank at `tank`. A tank with no dish shows nothing.
    pub(super) fn mark_radar(&mut self, tank: usize, of: impl FnOnce(u8) -> MarkerAnimation) {
        let rank = self.rank_of(tank);
        if let Some(radar) = self.radar_of(tank) {
            self.sim.objects[radar].marker.start(of(rank).number());
        }
    }

    /// Ends the marker animation on the radar dish of the tank at `tank`.
    pub(super) fn unmark_radar(&mut self, tank: usize) {
        if let Some(radar) = self.radar_of(tank) {
            self.sim.objects[radar].marker.end();
        }
    }

    /// Starts marker animation `animation` on `object`, whose first marker
    /// shows above it from the next frame. A number past the 56 animations starts nothing.
    pub fn start_marker(&mut self, object: ObjectNumber, animation: u8) {
        if let Some(marked) = self.sim.objects.get_mut(object.index()) {
            marked.marker.start(animation);
        }
    }

    /// Puts `tank` in the selection: it goes to the end of the list, its radar dish shows
    /// the marker of a chosen tank of its slot and rank, and it becomes the pointer's
    /// object and the one before. The original stores the number without looking for it in
    /// the list; every caller here has looked first.
    pub(super) fn choose_tank(&mut self, tank: ObjectNumber) {
        self.local.selection.add(tank);
        self.mark_chosen(tank.index());
        self.point_at_chosen(tank);
    }

    /// Takes `tank` out of the selection when it is there, ends the marker on
    /// its radar dish and drops it as the pointer's object.
    pub(super) fn drop_chosen(&mut self, tank: ObjectNumber) {
        if self.local.selection.remove(tank) {
            self.unmark_radar(tank.index());
            self.unpoint_chosen(tank);
        }
    }

    /// Empties the selection, a tank at a time from the first, which is what Space does.
    pub fn drop_all(&mut self) {
        while let Some(first) = self.local.selection.tanks().first().copied() {
            self.drop_chosen(first);
        }
        self.tell_panel(PanelCall::Refresh);
    }

    /// Orders each chosen tank to stop ([`Action::Stop`]), in the order of the list, with
    /// no spoken reply and no flash.
    pub(super) fn stop_chosen(&mut self) {
        for tank in self.chosen_tanks() {
            self.give_tank(tank, Action::Stop);
        }
    }

    /// Switches `tank` in or out of the selection, saying [`Message::Chosen`] or
    /// [`Message::Dropped`].
    fn switch_chosen(&mut self, tank: ObjectNumber) {
        if self.local.selection.contains(tank) {
            self.drop_chosen(tank);
            self.speak(tank.index(), Message::Dropped);
        } else {
            self.choose_tank(tank);
            self.speak(tank.index(), Message::Chosen);
        }
    }

    /// The act on one of the player's own tanks. With the add button the tank is switched
    /// in or out and the rest of the list stays. Without it, a tank already chosen is
    /// switched out and the list emptied, and for a tank not yet chosen the list is emptied
    /// and the tank switched in. Emptying the list says nothing.
    pub(super) fn click_tank(&mut self, tank: usize, add_button: bool) {
        let Some(tank) = ObjectNumber::new(tank) else {
            return;
        };
        if add_button {
            self.switch_chosen(tank);
        } else if self.local.selection.contains(tank) {
            self.switch_chosen(tank);
            self.drop_all();
        } else {
            self.drop_all();
            self.switch_chosen(tank);
        }
    }

    /// The chosen tanks that name a live tank with a record to drive by, as places in the
    /// world's list. Nothing takes a freed tank out of the selection, and the order
    /// builders pass over an entry with no object.
    pub(super) fn chosen_tanks(&self) -> Vec<usize> {
        let live = |tank: &&ObjectNumber| {
            let object = self.sim.objects.get(tank.index());
            object.is_some_and(|object| !object.gone && object.kind == Kind::Tank)
        };
        let chosen = self.local.selection.tanks().iter().filter(live);
        chosen.map(|tank| tank.index()).collect()
    }

    /// The rank of the tank at `tank`.
    pub(super) fn rank_of(&self, tank: usize) -> u8 {
        let driver = ObjectNumber::new(tank).and_then(|tank| self.driver(tank));
        driver.map_or(0, |driver| driver.rank.rank)
    }

    /// Whether the tank at `tank` has a range: its farthest range is above 0.
    fn has_range(&self, tank: usize) -> bool {
        let driver = ObjectNumber::new(tank).and_then(|tank| self.driver(tank));
        driver.is_some_and(|driver| driver.ranges.1 > 0)
    }

    /// Whether one of the chosen tanks has a range.
    pub(super) fn any_chosen_has_range(&self) -> bool {
        self.chosen_tanks().into_iter().any(|tank| self.has_range(tank))
    }

    /// The reply to an order: `message` spoken about the first entry of the selection,
    /// whatever that names, with the highest rank among the tanks at `ranked`, or 0 with
    /// none.
    fn reply(&mut self, message: Message, ranked: &[usize]) {
        let rank = |tank: &usize| self.rank_of(*tank);
        let highest = ranked.iter().map(rank).max().unwrap_or(0);
        if let Some(first) = self.local.selection.tanks().first().copied() {
            self.speak_with_rank(first.index(), message, highest);
        }
    }

    /// The orders at a target.
    ///
    /// An object aimed at pulses for 12 steps, or each of its parts for a tank. Each chosen
    /// tank with a range is then ordered to attack the object, passing `ownerless`, or the
    /// place; a tank aimed at itself is told to stop. The reply is [`Message::Attack`].
    pub(super) fn order_at(&mut self, aim: Aim, ownerless: u8) {
        if let Aim::Object(index) = aim {
            let object = &self.sim.objects[index];
            let pulsed = match object.kind {
                Kind::Tank => object.parts().iter().map(|part| part.index()).collect(),
                _ => vec![index],
            };
            for part in pulsed {
                self.pulse(part, ORDER_PULSE);
            }
        }
        let ranged: Vec<usize> = self
            .chosen_tanks()
            .into_iter()
            .filter(|tank| self.has_range(*tank))
            .collect();
        for tank in &ranged {
            let action = match aim {
                Aim::Object(index) if index == *tank => Action::Stop,
                Aim::Object(index) => Action::AttackObject {
                    target: u16::try_from(index).unwrap_or(u16::MAX),
                    ownerless,
                },
                Aim::Place([x, y, z]) => Action::AttackPlace {
                    x: position_in_256ths(x),
                    y: position_in_256ths(y),
                    z: position_in_256ths(z),
                },
            };
            self.give_tank(*tank, action);
        }
        self.reply(Message::Attack, &ranged);
    }

    /// Queues `action` for the tank at `tank` as an order of the player at the keyboard.
    fn give_tank(&mut self, tank: usize, action: Action) {
        if let Some(number) = ObjectNumber::new(tank) {
            self.give(Order {
                player: LOCAL_PLAYER,
                object: number.raw(),
                action,
            });
        }
    }

    /// Whether the tank at `tank` may be sent to `square`: it has wheels
    /// under it and the square is open to it.
    pub(super) fn may_enter(&self, tank: usize, square: Square) -> bool {
        let driving = &self.sim.driving;
        let entrant = ObjectNumber::new(tank).and_then(|tank| self.entrant(tank));
        entrant.is_some_and(|entrant| {
            !shut(
                &driving.squares,
                &driving.held,
                square,
                entrant.number,
                entrant.mask,
                entrant.load,
            )
        })
    }

    /// What `shut` needs of the tank at `tank`: its number among the tank records, its mask
    /// and its load. `None` when it has no wheels under it.
    pub(super) fn entrant(&self, tank: ObjectNumber) -> Option<Entrant> {
        let found = self.tank_number(tank.index());
        let (Some(number), Some(class)) = (found, self.wheels_of(tank).and_then(wheel_class)) else {
            return None;
        };
        let object = &self.sim.objects[tank.index()];
        let owner = object.owner.unwrap_or(NO_OWNER);
        let carried = object
            .cargo()
            .iter()
            .map(|thing| match self.sim.objects[thing.index()].kind {
                Kind::Transmitter(_) => TRANSMITTER_LOAD,
                _ => OTHER_LOAD,
            });
        let load = Load {
            away: owner.is_player() && owner != HUMAN_PLAYER,
            carried: carried.sum(),
        };
        Some(Entrant {
            number,
            mask: mask(class, owner, true),
            load,
        })
    }

    /// Whether one of the chosen tanks may be sent to `square`.
    pub(super) fn any_chosen_may_enter(&self, square: Square) -> bool {
        self.chosen_tanks()
            .into_iter()
            .any(|tank| self.may_enter(tank, square))
    }

    /// The move orders to `position`: every chosen tank that may enter the position's
    /// square is ordered there ([`Action::MoveToPlace`]), to stop within the distance
    /// [`spread`] gives for how many they are. The reply is [`Message::Move`].
    pub(super) fn order_move(&mut self, position: [i32; 3]) {
        let square = order_square_of(position);
        let able: Vec<usize> = self
            .chosen_tanks()
            .into_iter()
            .filter(|tank| self.may_enter(*tank, square))
            .collect();
        let [x, _, z] = position;
        let action = Action::MoveToPlace {
            x: position_in_256ths(x),
            z: position_in_256ths(z),
            distance: spread(able.len()),
        };
        for tank in &able {
            self.give_tank(*tank, action);
        }
        self.reply(Message::Move, &able);
    }
}
