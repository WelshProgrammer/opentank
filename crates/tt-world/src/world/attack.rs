//! A tank's attack, hold and stop orders, and how its weapons come by their targets: the
//! attacks on an object and on a place, and the tank's own search for targets.

use tt_formats::Fixed;
use tt_formats::era::EraSet;
use tt_formats::objects::PartKind;
use tt_formats::player::Player;
use tt_formats::trig::TrigTable;
use tt_maths::{float_term, root};

use super::{NO_OWNER, Tables, World};
use crate::drive::power::PowerUps;
use crate::drive::{Attack, DriveFlags, Half, Outcome, RouteFlags, Square, TankNumber, Targets};
use crate::machine::Sheep;
use crate::object::{Kind, NO_OBJECT, ObjectNumber};
use crate::weapon::{Target, WeaponBits};

/// The strength above which a weapon or an engine is never the part a tank is shot at.
const SOUND_PART: i16 = 1_024;

/// A tank that acts, as its step knows it.
#[derive(Clone, Copy)]
pub(super) struct Acting<'a> {
    /// The tank's place in the table of tanks.
    pub(super) number: TankNumber,
    /// The tank's object.
    pub(super) index: usize,
    /// The tank's speed at its full setting.
    pub(super) full_speed: i32,
    pub(super) trig: &'a TrigTable,
}

impl World {
    fn drive_flags(&self, tank: Acting<'_>) -> DriveFlags {
        self.sim.driving.tanks[tank.number.index()].1.flags
    }

    /// Ends the tank's drive.
    fn end_drive_of(&mut self, tank: Acting<'_>, outcome: Outcome) {
        let [x, _, z] = self.sim.objects[tank.index].pose.position;
        if let Some((driver, mut ground)) = self.sim.driving.ground(tank, (x.0, z.0)) {
            driver.end_drive(outcome, &mut ground);
        }
    }

    /// The index of the object an order names by `number`, when that object is live
    /// ([`World::live`]). A number of 512 or more names none.
    pub(super) fn live_index(&self, number: u16) -> Option<usize> {
        let number = ObjectNumber::new(usize::from(number))?;
        self.live(number).map(|_| number.index())
    }

    /// Makes every weapon of the tank drop its target.
    fn drop_targets(&mut self, tank: usize) {
        for part in self.sim.objects[tank].parts().to_vec() {
            let object = &self.sim.objects[part.index()];
            if matches!(object.kind, Kind::Part(part) if part.kind() == PartKind::Weapon) {
                self.drop_target(part.index());
            }
        }
    }

    /// Gives up the targets held: the tank stops engaging, holds no targets, and every
    /// weapon drops its target.
    fn give_up_targets(&mut self, tank: Acting<'_>) {
        let driver = &mut self.sim.driving.tanks[tank.number.index()].1;
        driver.flags.remove(DriveFlags::ENGAGING);
        driver.targets = Targets::NONE;
        self.drop_targets(tank.index);
    }

    /// Stops the tank's own search and gives up the targets held.
    fn stop_searching(&mut self, tank: Acting<'_>) {
        self.sim.driving.tanks[tank.number.index()]
            .1
            .flags
            .remove(DriveFlags::SEARCHING);
        self.give_up_targets(tank);
    }

    /// Clears the orders in `bits` and tidies up after each, whether it was being carried
    /// out or not: clearing the attack gives up the targets and ends the drive, the move
    /// ends the drive, and the hold stops the search. So clearing the attack or the move
    /// ends any drive under way, even halfway along a route. Clearing never asks for the
    /// hold; the callers that want it ask for it themselves.
    fn clear_working(&mut self, tank: Acting<'_>, bits: DriveFlags) {
        self.sim.driving.tanks[tank.number.index()].1.flags.remove(bits);
        if bits.contains(DriveFlags::ATTACKING) {
            self.give_up_targets(tank);
            self.end_drive_of(tank, Outcome::CalledOff);
        }
        if bits.contains(DriveFlags::MOVING) {
            self.end_drive_of(tank, Outcome::CalledOff);
        }
        if bits.contains(DriveFlags::HOLDING) {
            self.stop_searching(tank);
        }
    }

    /// Halts the tank at `tank`, as taking off its radar does: its drive ends, every order
    /// it is carrying out is cleared, its search stops and its targets are given up. It then
    /// asks for the hold and is marked [`DriveFlags::HALTED`].
    pub(super) fn halt(&mut self, tank: usize, trig: &TrigTable) {
        use DriveFlags as F;
        let Some(number) = self.tank_number(tank) else {
            return;
        };
        let acting = Acting {
            number,
            index: tank,
            full_speed: 0,
            trig,
        };
        self.end_drive_of(acting, Outcome::CalledOff);
        self.sim.driving.tanks[number.index()]
            .1
            .flags
            .remove(F::MOVING | F::HOLDING | F::ATTACKING | F::STOPPING | F::USING_ITEM);
        self.stop_searching(acting);
        self.sim.driving.tanks[number.index()]
            .1
            .flags
            .insert(F::HOLD_ASKED | F::HALTED);
    }

    /// Gives up an attack and asks for the hold.
    fn give_up_attack(&mut self, tank: Acting<'_>) {
        self.clear_working(tank, DriveFlags::ATTACKING);
        self.sim.driving.tanks[tank.number.index()]
            .1
            .flags
            .insert(DriveFlags::HOLD_ASKED);
    }

    /// Takes in the hold and attack orders and carries them out, before the move order is
    /// looked at.
    ///
    /// A new hold clears every other order and starts the hold afresh; while holding, the
    /// tank starts searching unless it already is. A new attack clears the move, the hold
    /// and the stop, and asks for its target at once.
    pub(super) fn step_orders(&mut self, tank: Acting<'_>) {
        use DriveFlags as F;
        if self.drive_flags(tank).contains(F::HOLD_ASKED) {
            self.clear_working(
                tank,
                F::STOPPING | F::MOVING | F::ATTACKING | F::HOLDING | F::USING_ITEM,
            );
            let flags = &mut self.sim.driving.tanks[tank.number.index()].1.flags;
            flags.remove(F::HOLD_ASKED);
            flags.insert(F::HOLDING);
        }
        if self.drive_flags(tank).contains(F::HOLDING) && !self.drive_flags(tank).contains(F::SEARCHING) {
            self.sim.driving.tanks[tank.number.index()]
                .1
                .flags
                .insert(F::SEARCH_ASKED);
        }
        if self.drive_flags(tank).contains(F::ATTACK_ASKED) {
            self.clear_working(tank, F::MOVING | F::HOLDING | F::STOPPING);
            let driver = &mut self.sim.driving.tanks[tank.number.index()].1;
            driver.flags.remove(F::ATTACK_ASKED);
            driver.flags.insert(F::ATTACKING | F::TARGET_SET);
            driver.attack = driver.attack_order;
            driver.wanted.first = match driver.attack {
                Attack::Place(place) => Half::Place(place),
                Attack::Object { target, .. } => Half::Object(target),
            };
        }
        if self.drive_flags(tank).contains(F::ATTACKING) {
            match self.sim.driving.tanks[tank.number.index()].1.attack {
                Attack::Place(place) => self.attack_place(tank, place),
                Attack::Object { target, ownerless } => self.attack_object(tank, target, ownerless != 0),
            }
        }
    }

    /// Clears the stop, the hold and the attack when a new move order has come in, before
    /// the driver takes the order.
    pub(super) fn before_move(&mut self, tank: Acting<'_>) {
        use DriveFlags as F;
        if self.drive_flags(tank).contains(F::MOVE_ASKED) {
            self.clear_working(tank, F::STOPPING | F::HOLDING | F::ATTACKING);
        }
    }

    /// Carries out a stop, after the move order has been looked at: it clears the move,
    /// the hold, the attack and the use of an item, and asks for the hold.
    pub(super) fn step_stop(&mut self, tank: Acting<'_>) {
        use DriveFlags as F;
        if !self.drive_flags(tank).intersects(F::STOP_ASKED | F::STOPPING) {
            return;
        }
        self.clear_working(tank, F::MOVING | F::HOLDING | F::ATTACKING | F::USING_ITEM);
        let flags = &mut self.sim.driving.tanks[tank.number.index()].1.flags;
        flags.remove(F::STOP_ASKED | F::STOPPING);
        flags.insert(F::HOLD_ASKED);
    }

    /// The squared distance along the ground from the tank to (`x`, `z`), over 65,536.
    fn squared_distance(&self, tank: usize, [x, _, z]: [i32; 3]) -> i32 {
        let own = self.sim.objects[tank].world.translation();
        let (across, along) = (own[0].wrapping_sub(x), own[2].wrapping_sub(z));
        float_term(across, across).wrapping_add(float_term(along, along))
    }

    /// What an attack does once its target is in range: a tank well within range ends its
    /// drive as arrived, and one that is searching stops and asks for `wanted` instead.
    fn close_in(&mut self, tank: Acting<'_>, d: i32, wanted: Half) {
        if self.sim.driving.tanks[tank.number.index()].1.well_in_range(d) {
            self.end_drive_of(tank, Outcome::Arrived);
        }
        if self.drive_flags(tank).contains(DriveFlags::SEARCHING) {
            self.stop_searching(tank);
            let driver = &mut self.sim.driving.tanks[tank.number.index()].1;
            driver.flags.insert(DriveFlags::TARGET_SET);
            driver.wanted = Targets {
                first: wanted,
                second: Half::NONE,
            };
        }
    }

    /// What an attack does while its target is out of range: the tank may start looking
    /// for targets of its own, and asks for a drive to `square` unless one is asked for or
    /// under way. The drive ends once the tank is within its range of the target.
    fn drive_at(&mut self, tank: Acting<'_>, square: Square) {
        let driver = &mut self.sim.driving.tanks[tank.number.index()].1;
        driver.search_on_the_way();
        let ring = driver.attack_ring();
        if driver.ask_drive(square)
            && let Some(route) = self.sim.driving.routes.record_mut(tank.number)
        {
            route.ring = ring;
        }
    }

    /// The attack on a place, which counts as in range once the drive has arrived.
    fn attack_place(&mut self, tank: Acting<'_>, place: [i32; 3]) {
        let d = self.squared_distance(tank.index, place);
        let driver = &self.sim.driving.tanks[tank.number.index()].1;
        if driver.in_range(d) || driver.flags.contains(DriveFlags::ARRIVED) {
            self.close_in(tank, d, Half::Place(place));
        } else {
            self.drive_at(tank, target_square_of(place));
        }
    }

    /// The attack on an object.
    ///
    /// The attack is given up when the object is not live, or is a tank nobody owns and the
    /// order does not allow that. Out of range the tank drives to the object's square. When
    /// the target is a tank that is driving and the attacker's own last route search found
    /// a way, the attacker drives to the end of its own route instead, as the original does.
    fn attack_object(&mut self, tank: Acting<'_>, target: u16, ownerless_ok: bool) {
        let Some(target_at) = self.live_index(target) else {
            self.give_up_attack(tank);
            return;
        };
        let object = &self.sim.objects[target_at];
        let is_tank = object.kind == Kind::Tank;
        if is_tank && object.owner.is_none_or(|owner| owner == NO_OWNER) && !ownerless_ok {
            self.give_up_attack(tank);
            return;
        }
        let place = object.world.translation();
        let d = self.squared_distance(tank.index, place);
        if self.sim.driving.tanks[tank.number.index()].1.in_range(d) {
            self.close_in(tank, d, Half::Object(target));
            return;
        }
        let driving = ObjectNumber::new(target_at)
            .and_then(|target| self.driver(target))
            .is_some_and(|driver| driver.flags.contains(DriveFlags::DRIVING));
        let own_route = self.sim.driving.routes.record(tank.number);
        let found = own_route.filter(|route| route.flags.contains(RouteFlags::FOUND));
        let square = match found.filter(|_| is_tank && driving) {
            Some(route) => target_square_of([route.place.0, 0, route.place.1]),
            None => target_square_of(place),
        };
        self.drive_at(tank, square);
    }

    /// Starts and runs the tank's own search, then hands the targets it holds to its
    /// weapons.
    pub(super) fn step_targets(&mut self, tank: Acting<'_>, tables: &Tables<'_>) {
        use DriveFlags as F;
        if self.drive_flags(tank).contains(F::SEARCH_ASKED) {
            self.stop_searching(tank);
            let wait = self.search_wait();
            let driver = &mut self.sim.driving.tanks[tank.number.index()].1;
            driver.flags.remove(F::SEARCH_ASKED);
            driver.flags.insert(F::SEARCHING);
            driver.search_wait = wait;
        }
        if self.drive_flags(tank).contains(F::SEARCHING) {
            self.search_for_target(tank, tables);
        }
        if self.drive_flags(tank).contains(F::TARGET_SET) {
            let driver = &mut self.sim.driving.tanks[tank.number.index()].1;
            driver.flags.remove(F::TARGET_SET);
            driver.flags.insert(F::ENGAGING);
            driver.targets = driver.wanted;
            self.drop_targets(tank.index);
        }
        if self.drive_flags(tank).contains(F::ENGAGING) {
            self.engage(tank);
        }
    }

    /// The steps until a searching tank next looks: (r mod 20 + 20) / 2, 10 to 19.
    fn search_wait(&mut self) -> u8 {
        u8::try_from(u16::midpoint(self.sim.random.draw() % 20, 20)).unwrap_or(u8::MAX)
    }

    /// The tank's own search for a target, every 10 to 19 steps.
    ///
    /// It looks first for an enemy tank that is not beaming in. With none, a tank with
    /// [`DriveFlags::WIDE_SEARCH`] looks for a white sheep whose `byte_0` is 0 (no trigger has
    /// marked it), and then for a loose part of an era that is neither its own nor the shared
    /// one. Each search takes the nearest within the tank's ranges. A target found is asked
    /// for unless the weapons have it already; with none, the targets are given up.
    ///
    /// No two players are allies, since nothing reachable in the original sets one. A tank
    /// nobody owns has no enemies, and any other tank's enemies are every other owner's
    /// tanks. Sheep and parts are searched in the order of
    /// [`counted::Counted`](super::counted::Counted).
    fn search_for_target(&mut self, tank: Acting<'_>, tables: &Tables<'_>) {
        let driver = &mut self.sim.driving.tanks[tank.number.index()].1;
        if driver.search_wait != 0 {
            driver.search_wait -= 1;
            return;
        }
        let wide = driver.flags.contains(DriveFlags::WIDE_SEARCH);
        let wait = self.search_wait();
        self.sim.driving.tanks[tank.number.index()].1.search_wait = wait;
        let player = |owner: Option<Player>| owner.filter(|owner| *owner != NO_OWNER);
        let owner = player(self.sim.objects[tank.index].owner);
        let enemies = self.tanks().filter(|&other| {
            let theirs = player(self.sim.objects[other].owner);
            let enemy = owner.is_some() && theirs.is_some() && theirs != owner;
            enemy && !self.is_beaming_in(other)
        });
        let sheep = self.sim.counted.sheep().filter(|&other| {
            matches!(self.sim.objects[other].kind, Kind::Sheep(sheep) if sheep.byte_0 == 0 && sheep.blackness == Sheep::WHITE)
        });
        let era = self.tank_era(tank.index);
        let parts = self.sim.counted.parts().filter(|&other| {
            let object = &self.sim.objects[other];
            let Kind::Part(part) = object.kind else {
                return false;
            };
            let of_part = self.era_of(part, tables);
            object.parent.is_none() && of_part != era && of_part != EraSet::Shared.raw()
        });
        let best = self
            .nearest_in_range(tank, enemies)
            .or_else(|| self.nearest_in_range(tank, sheep.filter(|_| wide)))
            .or_else(|| self.nearest_in_range(tank, parts.filter(|_| wide)));
        let found = best.and_then(|other| u16::try_from(other).ok());
        let driver = &mut self.sim.driving.tanks[tank.number.index()].1;
        driver.wanted.first = Half::Object(found.unwrap_or(NO_OBJECT));
        match found {
            Some(number) if driver.targets.first.word() == number => {}
            Some(_) => {
                self.give_up_targets(tank);
                self.sim.driving.tanks[tank.number.index()]
                    .1
                    .flags
                    .insert(DriveFlags::TARGET_SET);
            }
            None => self.give_up_targets(tank),
        }
    }

    /// The nearest of `others` to the tank that is farther than its nearest range and
    /// nearer than its farthest, the first of those equally near.
    fn nearest_in_range(&self, tank: Acting<'_>, others: impl Iterator<Item = usize>) -> Option<usize> {
        let (nearest, farthest) = self.sim.driving.tanks[tank.number.index()].1.ranges;
        let own = self.sim.objects[tank.index].world.translation();
        let reach = |value: u16| i32::from(value) * 256;
        let mut best: Option<(i32, usize)> = None;
        for other in others {
            let at = self.sim.objects[other].world.translation();
            let (across, along) = (at[0].wrapping_sub(own[0]), at[2].wrapping_sub(own[2]));
            let square = i64::from(float_term(across, across)) + i64::from(float_term(along, along));
            let apart = root(square);
            let in_range = reach(nearest) < apart && apart < reach(farthest);
            if in_range && best.is_none_or(|(least, _)| apart < least) {
                best = Some((apart, other));
            }
        }
        best.map(|(_, other)| other)
    }

    /// Gives the weapons the targets held, by the sort of the first half.
    ///
    /// A place goes to every weapon without a target. For objects, each half counts only
    /// when it names a live object: with neither, or during a ceasefire, the targets are
    /// given up. Otherwise the weapons are aimed at the first, and keep the targets they
    /// have when the second is live.
    fn engage(&mut self, tank: Acting<'_>) {
        let driver = &self.sim.driving.tanks[tank.number.index()].1;
        let targets = driver.targets;
        let ceasefire = driver.power.bits.contains(PowerUps::CEASEFIRE);
        match targets.first {
            Half::Place(place) => {
                for part in self.sim.objects[tank.index].parts().to_vec() {
                    let object = &mut self.sim.objects[part.index()];
                    let weapon = matches!(object.kind, Kind::Part(part) if part.kind() == PartKind::Weapon);
                    if weapon && !object.weapon.bits.contains(WeaponBits::HAS_TARGET) {
                        object.weapon.bits.insert(WeaponBits::NEW_TARGET);
                        object.weapon.new_target = Target::Place(place.map(Fixed));
                    }
                }
            }
            Half::Object(_) => {
                let first = self.live_index(targets.first.word());
                let second = self.live_index(targets.second.word());
                if (first.is_none() && second.is_none()) || ceasefire {
                    self.give_up_targets(tank);
                } else {
                    self.aim_weapons(tank.index, first, second.is_some());
                }
            }
        }
    }

    /// The part of the tank at `tank` that is shot at: its weapon with the least strength,
    /// then its engine with the least, each only at 1,024 or below and the first of equals;
    /// then its first part when that is a set of wheels; then its last when that is a radar
    /// dish.
    pub(super) fn part_to_shoot(&self, tank: usize) -> Option<usize> {
        let parts = self.sim.objects[tank].parts();
        let kind_of = |part: &ObjectNumber| match self.sim.objects[part.index()].kind {
            Kind::Part(part) => Some(part.kind()),
            _ => None,
        };
        let weakest = |kind: PartKind| {
            let mut least = SOUND_PART + 1;
            let mut found = None;
            for part in parts.iter().filter(|part| kind_of(part) == Some(kind)) {
                let strength = self.sim.objects[part.index()].strength;
                if strength < least {
                    least = strength;
                    found = Some(part.index());
                }
            }
            found
        };
        let ends = |part: Option<&ObjectNumber>, kind: PartKind| {
            part.filter(|part| kind_of(part) == Some(kind))
                .map(|part| part.index())
        };
        weakest(PartKind::Weapon)
            .or_else(|| weakest(PartKind::Engine))
            .or_else(|| ends(parts.first(), PartKind::Wheels))
            .or_else(|| ends(parts.last(), PartKind::Radar))
    }
}

/// The map square of a place, as the attack and the move to an object take it. Each of x
/// and z is divided by 65,536 towards 0, and is 0 when it falls off the map's 256 squares.
pub(super) fn target_square_of([x, _, z]: [i32; 3]) -> Square {
    crate::drive::square_of(x, z)
}
