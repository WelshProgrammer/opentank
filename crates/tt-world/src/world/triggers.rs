//! Running a level's triggers once a step: the aliases whose objects are
//! gone, the conditions of each trigger that is on, one of its two lists of actions, and
//! the timers.

mod actions;
mod conditions;

use tt_formats::level::{Alias, Argument, ArgumentType, Mode, TankType, Trigger};
use tt_formats::player::Player;
use tt_formats::report::Scope;

use tt_formats::Fixed;

use super::{LOCAL_PLAYER, Tables, World};
use crate::object::NO_OBJECT;
use crate::object::ObjectNumber;
use crate::script::{Camera, Script};

/// The players a condition or an action may name.
const PLAYERS: u32 = Player::COUNT as u32;

/// The place [`TriggerAction::Return`](tt_formats::level::TriggerAction::Return) gives when
/// its stack is empty.
const BEFORE_THE_FIRST: i32 = -1;

/// The cells along a side of the object grid.
const CELLS: usize = 64;

/// Which of a trigger's lists a statement is in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum List {
    Conditions,
    First,
    Second,
}

/// Where a condition or an action sits, for the warning about an unknown one: its trigger's
/// place in the level's list and id, which of the trigger's lists it is in, and its place
/// there.
#[derive(Debug, Clone, Copy)]
struct Statement {
    trigger: usize,
    id: u32,
    list: List,
    place: usize,
}

/// Argument `place` of a condition or an action, or 0 for one the level did not give.
fn argument(arguments: &[Argument], place: usize) -> u32 {
    arguments.get(place).map_or(0, |argument| argument.value)
}

impl World {
    /// Gives the world its level's triggers, aliases and tank types, as the original's
    /// loader of each does. A world that is given none runs none. An argument of
    /// [`ArgumentType::Type7`], which no level uses, is warned of.
    pub fn load_script(&mut self, triggers: &[Trigger], aliases: &[Alias], tank_types: &[TankType]) {
        self.sim.script = Script::new(triggers, aliases, tank_types);
        for (at, trigger) in triggers.iter().enumerate() {
            let in_list = |list: List| move |(place, arguments)| (list, place, arguments);
            let conditions = trigger.conditions.iter().map(|condition| &condition.arguments);
            let first = trigger.actions.iter().map(|action| &action.arguments);
            let second = trigger.second_actions.iter().map(|action| &action.arguments);
            let statements = (conditions.enumerate().map(in_list(List::Conditions)))
                .chain(first.enumerate().map(in_list(List::First)))
                .chain(second.enumerate().map(in_list(List::Second)));
            for (list, place, arguments) in statements {
                let typed = arguments.iter().enumerate();
                for (argument, _) in typed.filter(|(_, argument)| argument.kind == ArgumentType::Type7) {
                    tt_formats::unknown_id!(
                        Scope::Level,
                        wanted "trigger argument type",
                        ArgumentType::Type7.raw(),
                        key = (at, list, place, argument),
                        trigger = at,
                        trigger_id = trigger.id,
                        list = ?list,
                        statement = place,
                        argument,
                        arguments = ?arguments
                    );
                }
            }
        }
    }

    /// The state of the level's triggers.
    #[must_use]
    pub fn script(&self) -> &Script {
        &self.sim.script
    }

    /// The place the camera looks at, by what a trigger last asked of it, or `None` when
    /// there is no such place:
    ///
    /// - with nothing asked, or after [`CameraToFlyer`], a step ahead of the keyboard
    ///   player's flyer and half way down from it to the ground, rounded toward 0; `None`
    ///   when that player has no crane. Each level's set-up starts here;
    /// - after [`CameraFollowObject`], or the top of a part-o-matic's turret taking off,
    ///   the world position of the object asked for, whatever has become of it; `None`
    ///   past the last object;
    /// - after [`CameraToPoint`], the map point asked for at the ground's height there.
    ///
    /// [`CameraToFlyer`]: tt_formats::level::TriggerAction::CameraToFlyer
    /// [`CameraFollowObject`]: tt_formats::level::TriggerAction::CameraFollowObject
    /// [`CameraToPoint`]: tt_formats::level::TriggerAction::CameraToPoint
    #[must_use]
    pub fn camera_place(&self) -> Option<[i32; 3]> {
        let ground = |x: i32, z: i32| self.sim.map.ground_at(Fixed(x), Fixed(z)).height.0;
        match self.sim.script.camera {
            None | Some(Camera::Flyer) => {
                let flyer = self.flyer(LOCAL_PLAYER)?;
                let [x, y, z] = flyer.pose.position.map(|part| part.0);
                let [across, _, along] = flyer.velocity.map(|part| part.0);
                Some([
                    x.wrapping_add(across),
                    y.midpoint(ground(x, z)),
                    z.wrapping_add(along),
                ])
            }
            Some(Camera::Object(number)) => self
                .sim
                .objects
                .get(usize::from(number))
                .map(|object| object.world.translation()),
            Some(Camera::Point { x, z }) => {
                let (x, z) = (x.wrapping_mul(Fixed::ONE.0), z.wrapping_mul(Fixed::ONE.0));
                Some([x, ground(x, z), z])
            }
        }
    }

    /// One step of the triggers.
    ///
    /// The aliases whose objects have gone are flagged first. Then the triggers run from
    /// the first until
    /// [`TriggerAction::StopTriggers`](tt_formats::level::TriggerAction::StopTriggers)
    /// stops them or as many have been come to as the level has, counting those that are
    /// off. One that is on tests its conditions and runs its first list of actions when
    /// they pass and its second when they fail. The trigger an action of the list jumped
    /// to last comes next, and otherwise the one after. Last the timers count down.
    ///
    /// The original never tests the place it has come to. The place before the first
    /// ([`BEFORE_THE_FIRST`]) counts here as a trigger that does nothing, followed by the
    /// first; the original reads a record from before its table there. A place past the
    /// last trigger ends the run, where the original reads on past its table.
    pub(super) fn run_triggers(&mut self, tables: &Tables<'_>) {
        self.flag_lost_aliases();
        self.sim.script.texts.clear();
        self.sim.script.heard.clear();
        self.sim.script.markers.clear();
        self.sim.script.stopped = false;
        let triggers = std::mem::take(&mut self.sim.script.triggers);
        let mut place = 0_i32;
        for _ in 0..triggers.len() {
            if self.sim.script.stopped {
                break;
            }
            let Some(at) = usize::try_from(place).ok().filter(|at| *at < triggers.len()) else {
                if place != BEFORE_THE_FIRST {
                    break;
                }
                place = 0;
                continue;
            };
            if !self.sim.script.off[at] {
                self.sim.script.current = at;
                let trigger = &triggers[at];
                let (list, actions) = if self.passes(at, trigger) {
                    (List::First, &trigger.actions)
                } else {
                    (List::Second, &trigger.second_actions)
                };
                for (place, action) in actions.iter().enumerate() {
                    let statement = Statement {
                        trigger: at,
                        id: trigger.id,
                        list,
                        place,
                    };
                    self.act(action, statement, tables);
                }
            }
            place = self.sim.script.jump.take().unwrap_or(place.wrapping_add(1));
        }
        self.sim.script.triggers = triggers;
        self.sim.script.count_timers();
    }

    /// Says which of the two buttons of the input record are held, each by the mouse or by
    /// its key, for
    /// [`TriggerCondition::ButtonHeld`](tt_formats::level::TriggerCondition::ButtonHeld),
    /// which is true while either is. The world keeps what it was last told.
    pub fn hold_buttons(&mut self, first: bool, second: bool) {
        self.sim.script.buttons = [first, second];
    }

    /// Flags each alias whose object was freed on this step or is no longer a live object:
    /// its number becomes [`NO_OBJECT`] and the count of live aliases drops. A number held
    /// for an object the world does not make counts as live.
    fn flag_lost_aliases(&mut self) {
        for place in 0..self.sim.script.aliases.len() {
            let entry = self.sim.script.aliases[place];
            if entry.lost {
                continue;
            }
            let number = ObjectNumber::new(usize::from(entry.object));
            let stands = number.is_some_and(|number| self.live(number).is_some());
            if !stands {
                let entry = &mut self.sim.script.aliases[place];
                entry.lost = true;
                entry.object = NO_OBJECT;
                self.sim.script.live_aliases = self.sim.script.live_aliases.saturating_sub(1);
            }
        }
    }

    /// Whether the conditions of `trigger`, at place `at` in the level's list, pass: with
    /// none it passes, in [`Mode::Any`] one true condition is enough, and in [`Mode::All`]
    /// all must be true. They are tested in order until the answer is known.
    fn passes(&self, at: usize, trigger: &Trigger) -> bool {
        let mut conditions = trigger.conditions.iter().enumerate();
        let holds = |(place, condition)| {
            let statement = Statement {
                trigger: at,
                id: trigger.id,
                list: List::Conditions,
                place,
            };
            self.holds(condition, statement)
        };
        match trigger.mode {
            _ if trigger.conditions.is_empty() => true,
            Mode::Any => conditions.any(holds),
            Mode::All => conditions.all(holds),
        }
    }

    /// The object an alias names: the live object numbered by the entry at `place` of
    /// the alias table.
    pub(super) fn alias_object(&self, place: u32) -> Option<usize> {
        let entry = usize::try_from(place)
            .ok()
            .and_then(|place| self.sim.script.aliases.get(place))?;
        let index = usize::from(entry.object);
        self.sim
            .objects
            .get(index)
            .filter(|object| !object.gone)
            .map(|_| index)
    }

    /// The objects filed in cell (`x`, `z`) of the object grid, none for a cell
    /// off it.
    fn filed_in(&self, x: u32, z: u32) -> &[ObjectNumber] {
        match (usize::try_from(x), usize::try_from(z)) {
            (Ok(x), Ok(z)) if x < CELLS && z < CELLS => self.sim.grid.cell_at(x, z),
            _ => &[],
        }
    }

    /// The number the alias at `place` holds, [`NO_OBJECT`] once its object is gone or for
    /// a place past the table.
    pub(super) fn alias_number(&self, place: u32) -> u16 {
        let entry = usize::try_from(place)
            .ok()
            .and_then(|place| self.sim.script.aliases.get(place));
        entry.map_or(NO_OBJECT, |entry| entry.object)
    }
}
