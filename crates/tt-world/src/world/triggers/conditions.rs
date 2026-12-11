//! The conditions of a trigger, by their type.

use tt_formats::Fixed;
use tt_formats::level::{Condition, TriggerCondition};

use tt_formats::player::Player;
use tt_formats::report::Scope;
use tt_maths::rounded;

use super::{PLAYERS, Statement, argument};
use crate::machine::Sheep;
use crate::object::{Boulder, GateBits, Kind, ObjectNumber};
use crate::script::steps;
use crate::world::{NO_OWNER, World};

/// The top of the space [`TriggerCondition::ObjectOverRectangle`] looks in: 128 map points.
const CEILING: i32 = 8_388_608;

/// What [`TriggerCondition::ObjectNearPoint`] multiplies its distance by: a hundredth of a
/// map point, as the single-precision float the original holds, 655 over 65,536.
const HUNDREDTH: f32 = 655.0 / 65_536.0;

/// A test of a tank's rank against a value, and the value: what the rank conditions look for.
type RankTest = (fn(u32, u32) -> bool, u32);

/// The square of a 16.16 length as the original works it out on the FPU and rounds it.
fn squared(length: i32) -> i32 {
    rounded(f64::from(length) * f64::from(length) / f64::from(Fixed::ONE.0))
}

impl World {
    /// Whether the object at `index` passes the gate's open test, which reads the bit of
    /// [`GateBits::SHUTS_SQUARE`] in whatever its record starts with: for a gate's holder,
    /// whether it no longer shuts its squares; for a switch, a projectile, a boulder or a
    /// sheep, that bit of its mode, its number or its `byte_0`; and for the magnet, which
    /// keeps only its two requests there, always true. Every other kind gives false, where
    /// the original reads a byte not kept here or, with no record, address 0. On the disc
    /// the condition only ever names a gate.
    pub(in crate::world) fn bit_4_clear(&self, index: usize) -> bool {
        const SHUTS_SQUARE: u8 = GateBits::SHUTS_SQUARE.bits();
        if self.sim.cranes.iter().any(|crane| crane.magnet.index() == index) {
            return true;
        }
        match self.sim.objects[index].kind {
            Kind::GateHolder(gate) => !gate.bits.contains(GateBits::SHUTS_SQUARE),
            Kind::Switch(switch) => u8::from(switch.mode) & SHUTS_SQUARE == 0,
            Kind::Shot(shot) => shot.number.get() & SHUTS_SQUARE == 0,
            Kind::Boulder(Boulder { byte_0, .. }) | Kind::Sheep(Sheep { byte_0, .. }) => {
                byte_0 & SHUTS_SQUARE == 0
            }
            _ => false,
        }
    }

    /// Whether `condition` is true: the answer for its type, turned round when the
    /// condition is negated.
    ///
    /// [`TriggerCondition::Condition5`], [`TriggerCondition::Condition9`] and
    /// [`TriggerCondition::ObjectClosed`] are false before the negation, as their routines
    /// answer, and so is a type no condition has. [`TriggerCondition::FlyerInCell`] is false
    /// as well, which is what it gives in play: it looks for player a's flyer in cell (x, z)
    /// of the object grid, and a flyer is never filed there. No retail level uses any of
    /// these. `Condition5`, `Condition9` and a type no condition has are warned of once for
    /// their place in the level, `at`, and the two named ones are logged at debug level once
    /// for theirs.
    pub(super) fn holds(&self, condition: &Condition, at: Statement) -> bool {
        let value = |place: usize| argument(&condition.arguments, place);
        let cell = || (value(1), value(2));
        let answer = match condition.kind {
            TriggerCondition::ObjectDestroyed => self.object_destroyed(value(0)),
            TriggerCondition::FlagSet => self.flag_set(value(0)),
            TriggerCondition::PlayerTankInCell => self.player_tank_in_cell(value(0), cell()),
            TriggerCondition::RankEquals => self.rank_equals(value(0), cell(), value(3)),
            TriggerCondition::RankAbove => self.rank_above(value(0), cell(), value(3)),
            TriggerCondition::RankBelow => self.rank_below(value(0), cell(), value(3)),
            TriggerCondition::PlayerTankOverRectangle => {
                self.player_tank_over_rectangle(value(0), [1, 2, 3, 4].map(value))
            }
            TriggerCondition::ClockAtZero => self.clock_at_zero(),
            TriggerCondition::NoFlyer => self.no_flyer(value(0)),
            TriggerCondition::ObjectInCell => self.object_in_cell(value(0), cell()),
            TriggerCondition::ClockEquals => self.clock_equals(value(0)),
            TriggerCondition::VariableAbove => self.variable_above(value(0), value(1)),
            TriggerCondition::VariableBelow => self.variable_below(value(0), value(1)),
            TriggerCondition::VariableEquals => self.variable_equals(value(0), value(1)),
            TriggerCondition::ButtonHeld => self.button_held(),
            TriggerCondition::GateOpen => self.gate_open(value(0)),
            TriggerCondition::SwitchOn => self.switch_on(value(0)),
            TriggerCondition::TimerRunning => self.timer_running(value(0)),
            TriggerCondition::ObjectOverRectangle => {
                self.object_over_rectangle(value(0), [1, 2, 3, 4].map(value))
            }
            TriggerCondition::DestroyedOrUnowned => self.destroyed_or_unowned(value(0)),
            TriggerCondition::ObjectLoaded => self.object_loaded(value(0)),
            TriggerCondition::TurretTopArrived => self.turret_top_arrived(),
            TriggerCondition::TimerEquals => self.timer_equals(value(0), value(1)),
            TriggerCondition::ObjectOnGround => self.object_on_ground(value(0)),
            TriggerCondition::ObjectNearPoint => self.object_near_point(value(0), cell(), value(3)),
            TriggerCondition::Condition5 | TriggerCondition::Condition9 | TriggerCondition::Other(_) => {
                tt_formats::unknown_id!(
                    Scope::Level,
                    called "trigger condition",
                    u8::from(condition.kind),
                    key = (at.trigger, at.place),
                    trigger = at.trigger,
                    trigger_id = at.id,
                    statement = at.place,
                    negated = condition.negated,
                    arguments = ?condition.arguments
                );
                false
            }
            TriggerCondition::FlyerInCell | TriggerCondition::ObjectClosed => {
                tt_formats::no_op_id!(
                    Scope::Level,
                    "trigger condition",
                    u8::from(condition.kind),
                    name = condition.kind,
                    key = (at.trigger, at.place),
                    trigger = at.trigger,
                    trigger_id = at.id,
                    statement = at.place,
                    negated = condition.negated,
                    arguments = ?condition.arguments
                );
                false
            }
        };
        answer != condition.negated
    }

    /// [`TriggerCondition::ObjectDestroyed`]: whether the alias at `place` is flagged, its
    /// object gone.
    fn object_destroyed(&self, place: u32) -> bool {
        let entry = usize::try_from(place)
            .ok()
            .and_then(|place| self.sim.script.aliases.get(place));
        entry.is_some_and(|entry| entry.lost)
    }

    /// [`TriggerCondition::FlagSet`]: whether flag `n` is not 0.
    fn flag_set(&self, n: u32) -> bool {
        let flag = usize::try_from(n)
            .ok()
            .and_then(|at| self.sim.script.flags.get(at));
        flag.is_some_and(|flag| *flag != 0)
    }

    /// [`TriggerCondition::PlayerTankInCell`]: whether `player`, one of the four, has a tank
    /// filed in `cell` of the object grid.
    fn player_tank_in_cell(&self, player: u32, cell: (u32, u32)) -> bool {
        player < PLAYERS && self.ranked_tank_in(player, cell, None)
    }

    /// [`TriggerCondition::RankEquals`]: whether a tank filed in `cell` is owned by
    /// `player`, the low byte of the first value, and has a rank equal to `v`.
    fn rank_equals(&self, player: u32, cell: (u32, u32), v: u32) -> bool {
        self.rank_in_cell(player, cell, (|rank, v| rank == v, v))
    }

    /// [`TriggerCondition::RankAbove`]: as [`TriggerCondition::RankEquals`], with a rank
    /// above `v` as unsigned 32-bit values.
    fn rank_above(&self, player: u32, cell: (u32, u32), v: u32) -> bool {
        self.rank_in_cell(player, cell, (|rank, v| rank > v, v))
    }

    /// [`TriggerCondition::RankBelow`]: as [`TriggerCondition::RankEquals`], with a rank
    /// below `v` as unsigned 32-bit values.
    fn rank_below(&self, player: u32, cell: (u32, u32), v: u32) -> bool {
        self.rank_in_cell(player, cell, (|rank, v| rank < v, v))
    }

    /// What the rank conditions share: the low byte of `player` is one of the four, and a
    /// tank of that player filed in `cell` passes `test`.
    fn rank_in_cell(&self, player: u32, cell: (u32, u32), test: RankTest) -> bool {
        let player = player & 255;
        player < PLAYERS && self.ranked_tank_in(player, cell, Some(test))
    }

    /// Whether some tank filed in `cell` of the object grid has `player` for its owner, and
    /// with `rank` a rank that passes the test against v too, live or not.
    fn ranked_tank_in(&self, player: u32, (x, z): (u32, u32), rank: Option<RankTest>) -> bool {
        self.filed_in(x, z).iter().any(|number| {
            let object = &self.sim.objects[number.index()];
            let owned =
                object.kind == Kind::Tank && object.owner.map(|owner| u32::from(owner.raw())) == Some(player);
            let ranked = |(test, v): RankTest| {
                let driver = self.driver(*number);
                driver.is_some_and(|driver| test(u32::from(driver.rank.rank), v))
            };
            owned && rank.is_none_or(ranked)
        })
    }

    /// [`TriggerCondition::PlayerTankOverRectangle`]: whether some tank on the list of
    /// `player`, by its low byte, overlaps the rectangle the four values give as
    /// [`TriggerCondition::ObjectOverRectangle`] works it out ([`World::over_rectangle`]).
    /// The list holds the tanks with the player's radar on. It is read from its last
    /// entry, and no entry is tested for a live object, so a destroyed tank counts until it
    /// is freed. A player that is none of the four or that the level does not have gives
    /// false.
    fn player_tank_over_rectangle(&self, player: u32, rectangle: [u32; 4]) -> bool {
        let Some(list) = u8::try_from(player & 255)
            .ok()
            .map(Player::new)
            .filter(|player| self.player_era(*player).is_some())
            .and_then(|player| self.sim.tank_lists.get(player.index()))
        else {
            return false;
        };
        list.iter()
            .rev()
            .any(|tank| self.over_rectangle(tank.index(), rectangle))
    }

    /// [`TriggerCondition::ClockAtZero`]: whether the clock is 0.
    fn clock_at_zero(&self) -> bool {
        self.sim.script.clock == 0
    }

    /// [`TriggerCondition::NoFlyer`]: whether `player` has no flyer.
    fn no_flyer(&self, player: u32) -> bool {
        !self.has_flyer(player)
    }

    /// Whether `player` has a flyer: one of the four players, with a crane
    /// whose flyer is a live object that was not freed on this step.
    fn has_flyer(&self, player: u32) -> bool {
        let mut cranes = self.sim.cranes.iter();
        let crane = cranes.find(|crane| player < PLAYERS && u32::from(crane.player.raw()) == player);
        crane.is_some_and(|crane| self.live(crane.flyer).is_some())
    }

    /// [`TriggerCondition::ObjectInCell`]: whether the object of the alias at
    /// `place` is filed in `cell` of the object grid.
    fn object_in_cell(&self, place: u32, (x, z): (u32, u32)) -> bool {
        let object = self.alias_object(place).and_then(ObjectNumber::new);
        object.is_some_and(|object| self.filed_in(x, z).contains(&object))
    }

    /// [`TriggerCondition::ClockEquals`]: whether the clock equals `t`
    /// seconds in steps.
    fn clock_equals(&self, t: u32) -> bool {
        self.sim.script.clock == steps(t)
    }

    /// [`TriggerCondition::VariableAbove`]: whether variable `a` is greater
    /// than variable `b`.
    fn variable_above(&self, a: u32, b: u32) -> bool {
        self.sim.script.variable(a) > self.sim.script.variable(b)
    }

    /// [`TriggerCondition::VariableBelow`]: whether variable `a` is less than
    /// variable `b`.
    fn variable_below(&self, a: u32, b: u32) -> bool {
        self.sim.script.variable(a) < self.sim.script.variable(b)
    }

    /// [`TriggerCondition::VariableEquals`]: whether variable `a` equals
    /// variable `b`.
    fn variable_equals(&self, a: u32, b: u32) -> bool {
        self.sim.script.variable(a) == self.sim.script.variable(b)
    }

    /// [`TriggerCondition::ButtonHeld`]: whether the first or the second
    /// button of the input record is held ([`World::hold_buttons`]).
    fn button_held(&self) -> bool {
        self.sim.script.buttons.contains(&true)
    }

    /// [`TriggerCondition::GateOpen`]: whether the object of the alias at `place` passes
    /// [`World::bit_4_clear`], which for a gate's holder means the gate is open.
    fn gate_open(&self, place: u32) -> bool {
        self.alias_object(place)
            .is_some_and(|index| self.bit_4_clear(index))
    }

    /// [`TriggerCondition::SwitchOn`]: whether the object of the alias at
    /// `place` is a switch that is on.
    fn switch_on(&self, place: u32) -> bool {
        self.alias_object(place)
            .is_some_and(|index| matches!(self.sim.objects[index].kind, Kind::Switch(switch) if switch.on))
    }

    /// [`TriggerCondition::TimerRunning`]: whether timer `n` is running.
    fn timer_running(&self, n: u32) -> bool {
        let timer = usize::try_from(n)
            .ok()
            .and_then(|at| self.sim.script.timers.get(at));
        timer.is_some_and(|timer| timer.running)
    }

    /// [`TriggerCondition::ObjectOverRectangle`]: whether the object of the
    /// alias at `place` is over the rectangle of map points the four values give
    /// ([`World::over_rectangle`]).
    fn object_over_rectangle(&self, place: u32, rectangle: [u32; 4]) -> bool {
        self.alias_object(place)
            .is_some_and(|index| self.over_rectangle(index, rectangle))
    }

    /// [`TriggerCondition::DestroyedOrUnowned`]: whether the object of the
    /// alias at `place` has been destroyed, or is a tank with no owner.
    fn destroyed_or_unowned(&self, place: u32) -> bool {
        let unowned = |index: usize| {
            let tank = &self.sim.objects[index];
            tank.kind == Kind::Tank && tank.owner.is_none_or(|owner| owner == NO_OWNER)
        };
        self.object_destroyed(place) || self.alias_object(place).is_some_and(unowned)
    }

    /// [`TriggerCondition::ObjectLoaded`]: whether the object of the alias at
    /// `place` is loaded on a tank: its parent is a live tank that lists it among what it
    /// has loaded.
    fn object_loaded(&self, place: u32) -> bool {
        self.alias_object(place).is_some_and(|index| {
            let parent = self.sim.objects[index]
                .parent
                .map(|parent| &self.sim.objects[parent.index()]);
            parent.is_some_and(|tank| {
                let listed = tank.cargo().iter().any(|loaded| loaded.index() == index);
                !tank.gone && tank.kind == Kind::Tank && listed
            })
        })
    }

    /// [`TriggerCondition::TimerEquals`]: whether timer `n` equals `t`
    /// seconds in steps.
    fn timer_equals(&self, n: u32, t: u32) -> bool {
        let timer = usize::try_from(n)
            .ok()
            .and_then(|at| self.sim.script.timers.get(at));
        timer.is_some_and(|timer| timer.left == steps(t))
    }

    /// [`TriggerCondition::ObjectOnGround`]: whether the object of the alias
    /// at `place` stands and is on the ground.
    fn object_on_ground(&self, place: u32) -> bool {
        self.alias_object(place)
            .is_some_and(|index| !self.sim.objects[index].aloft)
    }

    /// Whether the object at `index` overlaps the rectangle of whole map points the four
    /// arguments give, from its first x and z to its last, which reaches from y of 0 to 128
    /// map points up.
    ///
    /// The object's own space is flat, at y of 0, and runs along x from its world x less
    /// the lowest x of its model's box to its world x plus the highest, and the same
    /// along z. The lowest x and z of a box are below 0 as a rule, so the space is
    /// narrower than the box, as the original has it. The two overlap when no lowest
    /// value of either is above the other's highest.
    fn over_rectangle(&self, index: usize, [first_x, first_z, last_x, last_z]: [u32; 4]) -> bool {
        let object = &self.sim.objects[index];
        let [x, _, z] = object.world.translation();
        let bounds = object.model_bounds;
        let point = |whole: u32| whole.cast_signed().wrapping_shl(16);
        let own = [
            (
                x.wrapping_sub(bounds.lowest[0].0),
                x.wrapping_add(bounds.highest[0].0),
            ),
            (0, 0),
            (
                z.wrapping_sub(bounds.lowest[2].0),
                z.wrapping_add(bounds.highest[2].0),
            ),
        ];
        let rectangle = [
            (point(first_x), point(last_x)),
            (0, CEILING),
            (point(first_z), point(last_z)),
        ];
        let apart = |(own, other): (&(i32, i32), &(i32, i32))| own.0 > other.1 || other.0 > own.1;
        !own.iter().zip(&rectangle).any(apart)
    }

    /// [`TriggerCondition::ObjectNearPoint`]: whether the object of the alias
    /// at `place` is within `hundredths` of a map point of the map point (`b`, `c`), by its
    /// world x and z. The squares of the two differences and of the radius are each worked
    /// out as floats and rounded, and the object is within when the sum of the first two is
    /// no more than the third.
    fn object_near_point(&self, place: u32, (b, c): (u32, u32), hundredths: u32) -> bool {
        self.alias_object(place).is_some_and(|index| {
            let [x, _, z] = self.sim.objects[index].world.translation();
            let point = |whole: u32| whole.cast_signed().wrapping_shl(16);
            let radius = rounded(f64::from(point(hundredths)) * f64::from(HUNDREDTH));
            let (dx, dz) = (x.wrapping_sub(point(b)), z.wrapping_sub(point(c)));
            squared(dx).wrapping_add(squared(dz)) <= squared(radius)
        })
    }
}
