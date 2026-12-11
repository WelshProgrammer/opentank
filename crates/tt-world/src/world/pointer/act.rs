//! What the pointer makes of the buttons and of what is under the crane.

use tt_formats::objects::ObjectClass;

use super::{Sign, Under};
use crate::drive::Attack;
use crate::local::input::Buttons;
use crate::marker::MarkerAnimation;
use crate::object::{Flags, Kind, Object, ObjectNumber};
use crate::shade::ShadeTable;
use crate::world::command::{Aim, order_square_of};
use crate::world::{LOCAL_PLAYER, World};

/// The shade a marked object takes: green for one of the player's own tanks, and red for
/// an object under the crane with the target button held.
const OWN_ROW: ShadeTable = ShadeTable::Green;
const TARGET_ROW: ShadeTable = ShadeTable::Red;

/// The kinds over which the pointer hides the marker and leaves its animation as it was:
/// a loose part, and a boulder or a sheep.
const PASSED_OVER: [ObjectClass; 2] = [ObjectClass::TankPart, ObjectClass::BoulderOrSheep];

/// The kinds the marker shows as a target: a receiver and a turret's holder.
const TARGETS: [ObjectClass; 2] = [ObjectClass::Receiver, ObjectClass::TurretHolder];

/// Whose a tank under the crane is, to the player at the keyboard.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Whose {
    /// The player's own.
    Own,
    /// Another player's.
    Theirs,
    /// Nobody's.
    Nobodys,
}

/// Whose `object` is, when it is a tank.
fn whose(object: &Object) -> Option<Whose> {
    (object.kind == Kind::Tank).then_some(match object.owner {
        Some(LOCAL_PLAYER) => Whose::Own,
        Some(_) => Whose::Theirs,
        None => Whose::Nobodys,
    })
}

impl World {
    /// Points at what is under the flyer at `flyer`, with the buttons byte of the step's
    /// input.
    ///
    /// Another player's tank under the crane becomes the marked object, and its radar dish
    /// shows [`MarkerAnimation::UnderTheCrane`]. Then the pointer goes by whether any tank
    /// is chosen (`point_alone` with none, `point_for_tanks` with some). Act is the first
    /// button going down on this step, and counts for nothing while the crane is frozen.
    pub(super) fn point_at(&mut self, flyer: usize, under: Under, buttons: Buttons) {
        let object = match under {
            Under::Object(index) => Some(index),
            Under::Sprite(_) | Under::Ground => None,
        };
        if let Some(tank) = object.filter(|index| whose(&self.sim.objects[*index]) == Some(Whose::Theirs)) {
            self.mark_radar(tank, MarkerAnimation::UnderTheCrane);
            self.local.pointer.marked = Some(tank);
        }
        let frozen = self.crane(LOCAL_PLAYER).is_some_and(|crane| crane.frozen);
        let act = buttons.acts() && !frozen;
        if self.local.selection.tanks().is_empty() {
            if object.is_none() && self.local.pointer.was_over.is_some() {
                self.drop_pointed();
            }
            self.point_alone(object, act, buttons.contains(Buttons::ADD));
        } else {
            self.point_for_tanks(flyer, under, act, buttons);
        }
        self.local.pointer.was_over = object;
    }

    /// With no tank chosen.
    ///
    /// Over open ground or a terrain sprite the marker is hidden, and on the step the
    /// pointer leaves an object the pointer's object is dropped. Act on one of the
    /// player's own tanks chooses it, and on anything else does nothing. Without act:
    ///
    /// - over one of the player's own tanks the marker shows [`Sign::OwnTank`], and the
    ///   tank is marked green and becomes the pointer's object;
    /// - over a loose part, a boulder, a sheep, a receiver or a turret the marker stays as
    ///   it was and the object is picked for the panel;
    /// - over anything else the marker is hidden.
    fn point_alone(&mut self, object: Option<usize>, act: bool, add_button: bool) {
        let Some(index) = object else {
            self.local.pointer.shown = false;
            return;
        };
        let object = &self.sim.objects[index];
        let own = whose(object) == Some(Whose::Own);
        let kept = PASSED_OVER.contains(&object.kind.class()) || TARGETS.contains(&object.kind.class());
        if act {
            if own {
                self.click_tank(index, add_button);
            }
        } else if own {
            self.sign(Sign::OwnTank, true);
            self.mark(index, OWN_ROW);
            self.point_panel_at(ObjectNumber::new(index));
        } else if kept {
            self.pick_for_panel(index);
        } else {
            self.local.pointer.shown = false;
        }
    }

    /// With tanks chosen.
    ///
    /// - With the target button held, the marker is hidden unless a chosen tank has a
    ///   range. With one, act sends the chosen tanks at the object, even a tank nobody owns
    ///   ([`Attack::ATTACKS_OWNERLESS`]), or at the place, and starts the flash. Without act
    ///   the marker shows [`Sign::Target`] and an object under the crane is marked red.
    /// - Over an object, act goes by its kind and no act sets the marker.
    /// - Over open ground the pointer's object goes back to the one before, and the marker
    ///   shows only when a chosen tank may be sent to the flyer's square. Act sends them
    ///   there and starts the flash, and without act the marker shows [`Sign::Ground`].
    fn point_for_tanks(&mut self, flyer: usize, under: Under, act: bool, buttons: Buttons) {
        let object = match under {
            Under::Object(index) => Some(index),
            Under::Sprite(_) | Under::Ground => None,
        };
        let position = self.position_under(flyer, under);
        if buttons.contains(Buttons::TARGET) {
            self.local.pointer.shown = self.any_chosen_has_range();
            if !self.local.pointer.shown {
                return;
            }
            if act {
                self.order_at(
                    object.map_or(Aim::Place(position), Aim::Object),
                    Attack::ATTACKS_OWNERLESS,
                );
                self.local.pointer.flashing = true;
            } else {
                self.sign(Sign::Target, true);
                if let Some(index) = object {
                    self.mark(index, TARGET_ROW);
                }
            }
            return;
        }
        match object {
            Some(index) if act => self.act_on(index, position, buttons.contains(Buttons::ADD)),
            Some(index) => self.hover_for_tanks(index),
            None => {
                self.point_panel_at(None);
                let here = order_square_of(self.sim.objects[flyer].world.translation());
                self.local.pointer.shown = self.any_chosen_may_enter(here);
                if !self.local.pointer.shown {
                    return;
                }
                if act {
                    self.order_move(position);
                    self.local.pointer.flashing = true;
                } else {
                    self.sign(Sign::Ground, true);
                }
            }
        }
    }

    /// Act on the object at `index` with tanks chosen, by its kind:
    ///
    /// - one of the player's own tanks is chosen or dropped ([`World::click_tank`]);
    /// - another player's tank, a receiver, a turret and another player's part-o-matic
    ///   are attacked with [`Attack::SPARES_OWNERLESS`], a receiver picked for the panel
    ///   first;
    /// - any other object [`Flags::LOADED_BY_TANKS`] is moved to.
    ///
    /// Each order starts the flash. A tank nobody owns, the player's own part-o-matic and
    /// anything else get nothing.
    fn act_on(&mut self, index: usize, position: [i32; 3], add_button: bool) {
        let object = &self.sim.objects[index];
        let (tank, kind, flags) = (whose(object), object.kind, object.flags);
        let attacked = match (tank, kind) {
            (Some(Whose::Own), _) => {
                self.click_tank(index, add_button);
                return;
            }
            (Some(Whose::Nobodys), _) => return,
            (Some(Whose::Theirs), _) => true,
            (None, Kind::Machine(machine)) => machine.owner != LOCAL_PLAYER,
            (None, Kind::Receiver(_)) => {
                self.pick_for_panel(index);
                true
            }
            (None, kind) => TARGETS.contains(&kind.class()),
        };
        if attacked {
            self.order_at(Aim::Object(index), Attack::SPARES_OWNERLESS);
        } else if !matches!(kind, Kind::Machine(_)) && flags.contains(Flags::LOADED_BY_TANKS) {
            self.order_move(position);
        } else {
            return;
        }
        self.local.pointer.flashing = true;
    }

    /// The marker over the object at `index` with tanks chosen and no act:
    ///
    /// | Object | Sign | Shown |
    /// |---|---|---|
    /// | one of the player's own tanks, marked green | [`Sign::OwnTank`] | yes |
    /// | another player's tank, marked red | [`Sign::Target`] | yes |
    /// | a tank nobody owns | [`Sign::NoOrder`] | no |
    /// | a loose part, a boulder or a sheep | as it was | no |
    /// | a receiver or a turret | [`Sign::Target`] | yes |
    /// | any other [`Flags::LOADED_BY_TANKS`] | [`Sign::Load`] | yes |
    /// | any other | [`Sign::NoOrder`] | no |
    ///
    /// A tank becomes the pointer's object, and a loose part, a boulder, a sheep, a
    /// receiver or a turret is picked for the panel.
    fn hover_for_tanks(&mut self, index: usize) {
        let object = &self.sim.objects[index];
        let class = object.kind.class();
        let tank = whose(object).is_some();
        match whose(object) {
            Some(Whose::Own) => {
                self.sign(Sign::OwnTank, true);
                self.mark(index, OWN_ROW);
            }
            Some(Whose::Theirs) => {
                self.sign(Sign::Target, true);
                self.mark(index, TARGET_ROW);
            }
            None if PASSED_OVER.contains(&class) => {
                self.local.pointer.shown = false;
                self.pick_for_panel(index);
            }
            None if TARGETS.contains(&class) => {
                self.sign(Sign::Target, true);
                self.pick_for_panel(index);
            }
            None if object.flags.contains(Flags::LOADED_BY_TANKS) => self.sign(Sign::Load, true),
            Some(Whose::Nobodys) | None => self.sign(Sign::NoOrder, false),
        }
        if tank {
            self.point_panel_at(ObjectNumber::new(index));
        }
    }
}
