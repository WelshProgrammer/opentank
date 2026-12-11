//! The actions of a trigger, by their type.

use tt_formats::Fixed;
use tt_formats::level::{Action, TriggerAction};
use tt_formats::objects::Part;

use tt_formats::player::Player;
use tt_formats::report::Scope;

use super::{Statement, argument};
use crate::create;
use crate::drive::TankNumber;
use crate::drive::attack::Attack;
use crate::drive::follow::DriveFlags;
use crate::drive::route::Ring;
use crate::machine::Sheep;
use crate::object::{Boulder, Flags, Kind, ObjectNumber, Pose};
use crate::order::{self, Order};
use crate::script::{Camera, MarkerRequest, steps};
use crate::world::{CAMPAIGN_PLAYER, HUMAN_PLAYER, Tables, World};

/// How high a tank beams in: 20 map points.
const BEAM_HEIGHT: i32 = 1_310_720;

/// A trigger's whole map point as an order carries it, in 256ths of a map point: times 256,
/// cut to 16 bits.
fn points_in_256ths(point: u32) -> u16 {
    u16::try_from(point.wrapping_mul(256) & u32::from(u16::MAX)).unwrap_or(0)
}

/// The player an action's value names: its low byte.
fn player_of(value: u32) -> Player {
    Player::new(u8::try_from(value & 255).unwrap_or(0))
}

/// Logs an action that does nothing, once for its place in the level, `at`, with `object`,
/// the object of its alias a. A type with no routine does nothing, as do
/// [`TriggerAction::Action66`], `Action68`, `Action69` and `Action74`, and each of these
/// is warned of. [`TriggerAction::ReadObjectPosition`] does nothing here either and is
/// logged at debug level. The original writes the world position of alias a's object into
/// variables b, c and d, reading a lost alias's [`NO_OBJECT`](crate::object::NO_OBJECT) as
/// an object and writing past the 64 variables unchecked.
fn report(action: &Action, at: Statement, object: Option<usize>) {
    if action.kind == TriggerAction::ReadObjectPosition {
        tt_formats::no_op_id!(
            Scope::Level,
            "trigger action",
            u8::from(action.kind),
            name = action.kind,
            key = (at.trigger, at.list, at.place),
            trigger = at.trigger,
            trigger_id = at.id,
            list = ?at.list,
            statement = at.place,
            arguments = ?action.arguments,
            alias_object = ?object
        );
    } else {
        tt_formats::unknown_id!(
            Scope::Level,
            called "trigger action",
            u8::from(action.kind),
            key = (at.trigger, at.list, at.place),
            trigger = at.trigger,
            trigger_id = at.id,
            list = ?at.list,
            statement = at.place,
            arguments = ?action.arguments,
            alias_object = ?object
        );
    }
}

impl World {
    /// Runs `action` by its type. Those that touch only the triggers' own state are
    /// [`crate::script::Script`]'s to run. Those that work on alias a's object (destroying
    /// it, gates, switches, opening, closing and markers) do nothing when it has no live
    /// object, and the types [`report`] logs do nothing at all.
    pub(super) fn act(&mut self, action: &Action, at: Statement, tables: &Tables<'_>) {
        let value = |place: usize| argument(&action.arguments, place);
        let object = self.alias_object(value(0));
        let script = &mut self.sim.script;
        match (action.kind, object) {
            (TriggerAction::DestroyObject, Some(object)) => self.destroy(object),
            (TriggerAction::AddToVariable, _) => script.add_to_variable(value(0), value(1)),
            (TriggerAction::SubtractFromVariable, _) => script.subtract_from_variable(value(0), value(1)),
            (TriggerAction::SetVariable, _) => script.set_variable(value(0), value(1).cast_signed()),
            (TriggerAction::SetFlag, _) => script.set_flag(value(0)),
            (TriggerAction::ClearFlag, _) => script.clear_flag(value(0)),
            (TriggerAction::ToggleFlag, _) => script.toggle_flag(value(0)),
            (TriggerAction::ShowText, _) => script.show_text(value(0)),
            (TriggerAction::ClearAndShowText, _) => script.clear_and_show_text(value(0)),
            (TriggerAction::EnableTrigger, _) => script.enable_trigger(value(0)),
            (TriggerAction::DisableTrigger, _) => script.disable_trigger(value(0)),
            (TriggerAction::EnableTriggerRange, _) => script.enable_trigger_range(value(0), value(1)),
            (TriggerAction::DisableTriggerRange, _) => script.disable_trigger_range(value(0), value(1)),
            (TriggerAction::Jump, _) => script.jump(value(0)),
            (TriggerAction::Call, _) => script.call(value(0)),
            (TriggerAction::Return, _) => script.r#return(),
            (TriggerAction::SubtractFromClock, _) => script.subtract_from_clock(value(0)),
            (TriggerAction::AddToClock, _) => script.add_to_clock(value(0)),
            (TriggerAction::SetClock, _) => script.set_clock(value(0)),
            (TriggerAction::StopClock, _) => script.stop_clock(),
            (TriggerAction::StartClock, _) => script.start_clock(),
            (TriggerAction::CameraToFlyer, _) => script.camera_to_flyer(),
            (TriggerAction::CameraFollowObject, _) => self.camera_follow_object(value(0)),
            (TriggerAction::CameraToPoint, _) => script.camera_to_point(value(0), value(1)),
            (TriggerAction::StopTriggers, _) => script.stop_triggers(),
            (TriggerAction::SetTimer, _) => script.set_timer(value(0), value(1)),
            (TriggerAction::ReadTimer, _) => script.read_timer(value(0), value(1)),
            (TriggerAction::StartTimer, _) => script.start_timer(value(0)),
            (TriggerAction::StopTimer, _) => script.stop_timer(value(0)),
            (TriggerAction::SubtractFromTimer, _) => script.subtract_from_timer(value(0), value(1)),
            (TriggerAction::AddToTimer, _) => script.add_to_timer(value(0), value(1)),
            (TriggerAction::SetEraMovie, _) => script.set_era_movie(value(0)),
            (TriggerAction::PlaySample, _) => script.play_sample(value(3), value(4)),
            (TriggerAction::SetCraneControl, _) => self.set_crane_control(value(0)),
            (TriggerAction::OrderStop, _) => self.order_stop(value(0)),
            (TriggerAction::OrderHold, _) => self.order_hold(value(0)),
            (TriggerAction::OrderAttackPlace, _) => self.order_attack_place(value(0), (value(1), value(2))),
            (TriggerAction::OrderAttackObject, _) => self.order_attack_object(value(0), value(1)),
            (TriggerAction::OrderMoveToPoint, _) => self.order_move_to_point(value(0), (value(1), value(2))),
            (TriggerAction::OrderMoveToObject, _) => self.order_move_to_object(value(0), value(1)),
            (TriggerAction::OrderUseItem, _) => self.order_use_item(value(0)),
            (TriggerAction::DeclareWinner, _) => self.declare_winner(player_of(value(0))),
            (TriggerAction::OpenGate, Some(object)) => self.ask_gate(object, true),
            (TriggerAction::CloseGate, Some(object)) => self.ask_gate(object, false),
            (TriggerAction::PressSwitch, Some(object)) => self.press_switch(object),
            (TriggerAction::CloseObject, Some(object)) => self.close_object(object, tables),
            (TriggerAction::OpenObject, Some(object)) => self.open_object(object, tables.trig),
            (TriggerAction::BeamTankIn, _) => self.beam_tank_in(action, tables),
            (TriggerAction::CountPlayerTanks, _) => self.count_player_tanks(value(0), value(1)),
            (TriggerAction::ClearCell, _) => self.clear_cell(value(0), value(1)),
            (TriggerAction::ClearCells, _) => self.clear_cells((value(0), value(1)), (value(2), value(3))),
            (TriggerAction::CountFreeObjects, _) => self.count_free_objects(value(0)),
            (TriggerAction::StartMarker, Some(object)) => self.start_marker_by_trigger(object, value(1)),
            (TriggerAction::EndMarker, Some(object)) => self.end_marker_by_trigger(object),
            (TriggerAction::AddScore, _) => {
                self.add_score(value(1).cast_signed(), value(5) != 0, (value(2), value(4)));
            }
            (TriggerAction::DropTurretTop, _) => self.drop_turret_top(),
            (
                TriggerAction::DestroyObject
                | TriggerAction::OpenGate
                | TriggerAction::CloseGate
                | TriggerAction::PressSwitch
                | TriggerAction::CloseObject
                | TriggerAction::OpenObject
                | TriggerAction::StartMarker
                | TriggerAction::EndMarker,
                None,
            ) => {}
            (
                TriggerAction::Action66
                | TriggerAction::Action68
                | TriggerAction::Action69
                | TriggerAction::Action74
                | TriggerAction::ReadObjectPosition
                | TriggerAction::Other(_),
                _,
            ) => report(action, at, object),
        }
    }

    /// [`TriggerAction::CameraFollowObject`]: the camera is asked for the object
    /// of the alias at `place`, by the number the alias holds.
    fn camera_follow_object(&mut self, place: u32) {
        self.sim.script.camera = Some(Camera::Object(self.alias_number(place)));
    }

    /// [`TriggerAction::StartMarker`]: marker animation `animation` starts on the
    /// object picked for the object at `index` ([`World::marked`]), which the world also
    /// lists for its caller.
    fn start_marker_by_trigger(&mut self, index: usize, animation: u32) {
        if let Some(object) = self.marked(index) {
            self.sim.script.markers.push(MarkerRequest::Start {
                object: object.raw(),
                animation,
            });
            if let (Some(marked), Ok(n)) = (self.sim.objects.get_mut(object.index()), u8::try_from(animation))
            {
                marked.marker.start(n);
            }
        }
    }

    /// [`TriggerAction::EndMarker`]: the marker animation of the object picked for
    /// the object at `index` ends ([`World::marked`]), which the world also lists for its
    /// caller.
    fn end_marker_by_trigger(&mut self, index: usize) {
        if let Some(object) = self.marked(index) {
            self.sim
                .script
                .markers
                .push(MarkerRequest::End { object: object.raw() });
            if let Some(marked) = self.sim.objects.get_mut(object.index()) {
                marked.marker.end();
            }
        }
    }

    /// The object a marker animation goes on for the object at `index`: the top part of a
    /// tank, the hopper of a part-o-matic, fence half F0 of a gate, the ring of petals of a
    /// receiver, and any other object itself. `None` for a tank with no parts, where the
    /// original reads the word before its list.
    fn marked(&self, index: usize) -> Option<ObjectNumber> {
        let object = &self.sim.objects[index];
        match object.kind {
            Kind::Tank => object.parts().last().copied(),
            Kind::Machine(machine) => machine.hopper,
            Kind::GateHolder(gate) => gate.halves[0],
            Kind::Receiver(receiver) => receiver.middle,
            _ => ObjectNumber::new(index),
        }
    }

    /// [`TriggerAction::CountPlayerTanks`]: variable `b` becomes the number of player `a`'s
    /// tanks, those with a radar of the player's on, one that is destroyed counting until
    /// the sweep frees it. A number that is none of the four players leaves the variable
    /// alone.
    fn count_player_tanks(&mut self, a: u32, b: u32) {
        let count = usize::try_from(a)
            .ok()
            .and_then(|player| self.sim.tank_lists.get(player))
            .and_then(|list| i32::try_from(list.len()).ok());
        if let Some(count) = count {
            self.sim.script.set_variable(b, count);
        }
    }

    /// [`TriggerAction::CountFreeObjects`]: variable `a` becomes the numbers left
    /// for objects.
    fn count_free_objects(&mut self, a: u32) {
        let room = ObjectNumber::MAX.saturating_sub(self.live_objects());
        self.sim.script.set_variable(a, i32::try_from(room).unwrap_or(0));
    }

    /// [`TriggerAction::ClearCells`]: every cell from `first` to `last` of the
    /// object grid is cleared ([`World::clear_cell`]).
    fn clear_cells(&mut self, first: (u32, u32), last: (u32, u32)) {
        for x in first.0..=last.0 {
            for z in first.1..=last.1 {
                self.clear_cell(x, z);
            }
        }
    }

    /// [`TriggerAction::ClearCell`]: clears cell (`x`, `z`) of the object grid. Every
    /// boulder or sheep filed in it whose `byte_0` is 1, and boulder 0 with a `byte_0` of
    /// 0, is marked as destroyed for the sweep to free, and every terrain sprite in use on
    /// its four map points is hit for twice its strength.
    ///
    /// `byte_0` is 0 until [`TriggerAction::OpenGate`] or [`TriggerAction::CloseGate`]
    /// names the object, so boulders go and sheep stay unless `OpenGate` alone has named
    /// them.
    fn clear_cell(&mut self, x: u32, z: u32) {
        let filed: Vec<usize> = self.filed_in(x, z).iter().map(|number| number.index()).collect();
        for index in filed {
            let cleared = match self.sim.objects[index].kind {
                Kind::Boulder(Boulder { byte_0, number }) => byte_0 == 1 || (byte_0, number) == (0, 0),
                Kind::Sheep(Sheep { byte_0, .. }) => byte_0 == 1,
                _ => false,
            };
            if cleared {
                self.sim.objects[index].flags.insert(Flags::DESTROYED);
            }
        }
        let points = |cell: u32| [cell.wrapping_mul(2), cell.wrapping_mul(2).wrapping_add(1)];
        let (across, along) = (points(x), points(z));
        let mut destroyed = Vec::new();
        for (number, sprite) in self.sim.sprites.iter_mut().enumerate() {
            let (px, pz) = sprite.point();
            let on_cell = across.contains(&u32::from(px)) && along.contains(&u32::from(pz));
            if sprite.in_use() && on_cell && sprite.harm(sprite.strength().wrapping_mul(2)) {
                destroyed.push(number);
            }
        }
        for number in destroyed {
            self.leave_sprite(number);
        }
    }

    /// How many objects are live.
    fn live_objects(&self) -> usize {
        self.sim.objects.iter().filter(|object| !object.gone).count()
    }

    /// [`TriggerAction::DeclareWinner`]: player `player` wins. The winner becomes
    /// that player, even with one declared already, and the crane of the player at the
    /// keyboard takes no more move orders. The jingle is the caller's to play.
    pub fn declare_winner(&mut self, player: Player) {
        self.sim.script.winner = Some(player);
        self.freeze_crane(true);
    }

    /// The movie the level's triggers ask for as `player` wins: the value of the first
    /// [`TriggerAction::SetEraMovie`] in a list of actions that also has `player` win.
    pub(in crate::world) fn movie_of_a_win(&self, player: Player) -> Option<u32> {
        let wins = |action: &Action| {
            action.kind == TriggerAction::DeclareWinner && player_of(argument(&action.arguments, 0)) == player
        };
        self.sim
            .script
            .triggers
            .iter()
            .flat_map(|trigger| [&trigger.actions, &trigger.second_actions])
            .filter(|list| list.iter().any(wins))
            .flat_map(|list| list.iter())
            .find(|action| action.kind == TriggerAction::SetEraMovie)
            .map(|action| argument(&action.arguments, 0))
    }

    /// [`TriggerAction::SetCraneControl`]: the crane of the player at the
    /// keyboard takes move orders again when `a` is not 0, and takes none when `a` is 0.
    fn set_crane_control(&mut self, a: u32) {
        self.freeze_crane(a == 0);
    }

    /// Freezes or frees the crane of the player at the keyboard, which takes no move
    /// orders while frozen.
    fn freeze_crane(&mut self, frozen: bool) {
        if let Some(crane) = self
            .sim
            .cranes
            .iter_mut()
            .find(|crane| crane.player == CAMPAIGN_PLAYER)
        {
            crane.frozen = frozen;
        }
    }

    /// [`TriggerAction::OrderStop`]: the object of the alias at `place`, by its low 16
    /// bits, stops ([`order::Action::Stop`]).
    fn order_stop(&mut self, place: u32) {
        self.order_by_trigger(self.alias_number(place & 65_535), order::Action::Stop);
    }

    /// [`TriggerAction::OrderHold`]: the object of the alias at `place`, by its low 16
    /// bits, stands and fires on what comes ([`order::Action::Hold`]).
    fn order_hold(&mut self, place: u32) {
        self.order_by_trigger(self.alias_number(place & 65_535), order::Action::Hold);
    }

    /// [`TriggerAction::OrderAttackPlace`]: the object of the alias at `place`, as for
    /// [`TriggerAction::OrderStop`], goes after the place (b, the ground's height there, c)
    /// in world units, each value divided by 256 toward 0 and cut to 16 bits, so whole map
    /// points as [`TriggerAction::OrderMoveToPoint`] takes them send it to the map's corner.
    fn order_attack_place(&mut self, place: u32, (b, c): (u32, u32)) {
        let (across, along) = (b.cast_signed(), c.cast_signed());
        let height = self.sim.map.ground_at(Fixed(across), Fixed(along)).height.0;
        let in_place = |value: i32| {
            let [low, high, ..] = (value / 256).to_le_bytes();
            u16::from_le_bytes([low, high])
        };
        let action = order::Action::AttackPlace {
            x: in_place(across),
            y: in_place(height),
            z: in_place(along),
        };
        self.order_by_trigger(self.alias_number(place & 65_535), action);
    }

    /// [`TriggerAction::OrderAttackObject`]: the object of the alias at `place` goes after
    /// the object of the alias at `target` ([`Attack::SPARES_OWNERLESS`]).
    fn order_attack_object(&mut self, place: u32, target: u32) {
        let target = self.alias_number(target);
        let action = order::Action::AttackObject {
            target,
            ownerless: Attack::SPARES_OWNERLESS,
        };
        self.order_by_trigger(self.alias_number(place), action);
    }

    /// [`TriggerAction::OrderMoveToPoint`]: the object of the alias at `place` moves right
    /// up to the point (x, z) in whole map points, and its route record's two squared
    /// distances both become 0.
    fn order_move_to_point(&mut self, place: u32, (x, z): (u32, u32)) {
        let object = self.alias_number(place);
        let tank = self.alias_object(place).and_then(|index| self.tank_number(index));
        if let Some(route) = tank.and_then(|tank| self.sim.driving.routes.record_mut(tank)) {
            route.ring = Ring::default();
        }
        let (x, z) = (points_in_256ths(x), points_in_256ths(z));
        self.order_by_trigger(object, order::Action::MoveToPlace { x, z, distance: 0 });
    }

    /// [`TriggerAction::OrderMoveToObject`]: the object of the alias at `place` moves right
    /// up to the object of the alias at `target`.
    fn order_move_to_object(&mut self, place: u32, target: u32) {
        let target = self.alias_number(target);
        let action = order::Action::MoveToObject { target, distance: 0 };
        self.order_by_trigger(self.alias_number(place), action);
    }

    /// [`TriggerAction::OrderUseItem`]: the tank the object of the alias at `place` is on
    /// uses its item ([`order::Action::UseItem`]).
    fn order_use_item(&mut self, place: u32) {
        let parent = self
            .alias_object(place)
            .and_then(|index| self.sim.objects[index].parent);
        let Some(tank) = parent.filter(|parent| self.sim.objects[parent.index()].kind == Kind::Tank) else {
            return;
        };
        let number = u16::try_from(tank.index()).unwrap_or(u16::MAX);
        self.order_by_trigger(number, order::Action::UseItem);
    }

    /// Gives `object` an order a trigger built, for the player at the keyboard and queued as
    /// any other order. Nothing is given to an object numbered [`ObjectNumber::MAX`] or
    /// more, which an alias whose object is gone names.
    fn order_by_trigger(&mut self, object: u16, action: order::Action) {
        if usize::from(object) < ObjectNumber::MAX {
            self.give(Order {
                player: CAMPAIGN_PLAYER,
                object,
                action,
            });
        }
    }

    /// The place of the tank at `index` in the table of tanks, which numbers its route
    /// record.
    pub(in crate::world) fn tank_number(&self, index: usize) -> Option<TankNumber> {
        let mut tanks = self.sim.driving.tanks.iter();
        let number = tanks.position(|(object, _)| object.is_some_and(|object| object.index() == index))?;
        TankNumber::from_index(number)
    }

    /// [`TriggerAction::BeamTankIn`]: a tank of type a beams in for player b over
    /// the corner of square (c, d), to wait e seconds once it has landed.
    ///
    /// Nothing is made unless the type's parts and the tank fit in the numbers left. The
    /// tank is built from the type's parts in order, a radar taking the action's player in
    /// place of the type's, and a part that cannot be made or put on frees the tank. It
    /// starts 20 map points up, takes the wait, is marked as beaming in, and cannot be
    /// harmed, nor can its parts ([`Flags::INVULNERABLE`]). The tank of any player but the
    /// one at the keyboard searches on its way and widely, loses its stop, and is sent
    /// against the part-o-matic of the player at the keyboard when there is one.
    ///
    /// Nothing at all happens while cheat mode's switch to disable beam-in tanks is on.
    fn beam_tank_in(&mut self, action: &Action, tables: &Tables<'_>) {
        if self.beams_nothing_in() {
            return;
        }
        let value = |place: usize| argument(&action.arguments, place);
        let player = player_of(value(1));
        let kind = usize::try_from(value(0) & 255).unwrap_or(0);
        let Some(parts) = self
            .sim
            .script
            .tank_types
            .get(kind)
            .map(|kind| kind.parts.clone())
        else {
            return;
        };
        if parts.len() + 1 > ObjectNumber::MAX.saturating_sub(self.live_objects()) {
            return;
        }
        let corner = |square: u32| Fixed(square.cast_signed().wrapping_shl(16));
        let pose = Pose {
            position: [corner(value(2)), Fixed(BEAM_HEIGHT), corner(value(3))],
            ..Pose::NEW
        };
        let Some(tank) = self.make_tank(pose, tables) else {
            return;
        };
        for part in parts {
            let part = match part {
                Part::Radar(_) => Part::Radar(player.raw()),
                other => other,
            };
            let made =
                create::loose_part(self, part, tables).and_then(|object| self.add(object, tables.trig));
            let put = made.is_some_and(|part| self.put_on(tank.index(), part.index(), tables));
            if !put {
                if let Some(part) = made {
                    self.destroy(part.index());
                }
                self.destroy(tank.index());
                self.free(tank.index(), tables);
                return;
            }
        }
        self.place(tank.index(), pose, tables.trig);
        let wait = u16::try_from(steps(value(4)).clamp(0, i32::from(u16::MAX))).unwrap_or(0);
        let machine = self.part_o_matic(CAMPAIGN_PLAYER);
        let parts: Vec<usize> = self.sim.objects[tank.index()]
            .parts()
            .iter()
            .map(|part| part.index())
            .collect();
        for index in std::iter::once(tank.index()).chain(parts) {
            self.sim.objects[index].flags.insert(Flags::INVULNERABLE);
        }
        let Some(driver) = self.driver_at(tank.index()) else {
            return;
        };
        driver.wait_for(wait);
        driver.beaming_in = true;
        driver.landing_wait = wait;
        if player != HUMAN_PLAYER {
            driver
                .flags
                .insert(DriveFlags::SEARCHES_ON_THE_WAY | DriveFlags::WIDE_SEARCH);
            driver.flags.remove(DriveFlags::STOP_ASKED);
            if let Some(target) = machine {
                driver.order_attack(Attack::Object {
                    target: u16::try_from(target.index()).unwrap_or(u16::MAX),
                    ownerless: Attack::SPARES_OWNERLESS,
                });
            }
        }
    }
}
