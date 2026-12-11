//! A tank's drive: asking for a route, following its way points and making for each square
//! in turn.

#[cfg(test)]
mod tests;

use crate::effect::EffectNumber;
use tt_maths::{arcsine_heading, float_term};

use super::power::{Power, Rank};
use tt_formats::era::EraSet;
use tt_formats::trig::TrigTable;

use super::attack::{Attack, Targets};
use super::route::{Ring, Route, RouteFlags};
use super::squares::Held;
use super::{Square, TankNumber, corner, square_of};

bitflags::bitflags! {
    /// A tank's drive and order flags.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, serde::Serialize, serde::Deserialize)]
    pub struct DriveFlags: u32 {
        /// The tank does not act while its wait runs.
        const WAITING = 1 << 1;
        /// The tank's thrust and velocity are held at 0 and its first part's animation is
        /// held. Set on a new tank, by a wait, when a drive ends and when the radar is taken
        /// off; cleared when the follower starts and when the wait ends. A tank beaming in
        /// still falls with it set.
        const HALTED = 1 << 4;
        /// The tank is to make for the next way point.
        const MAKE_FOR = 1 << 5;
        /// The tank is making for a square.
        const MAKING_FOR = 1 << 6;
        /// The settling of a drive clears it. Nothing in opentank sets it and nothing reads
        /// it.
        const UNUSED_7 = 1 << 7;
        /// Set on reaching the square the tank was making for and on starting a search.
        /// Nothing reads it.
        const UNUSED_8 = 1 << 8;
        /// A drive is asked for.
        const DRIVE_ASKED = 1 << 9;
        /// A drive is under way.
        const DRIVING = 1 << 10;
        /// The last drive found no way.
        const NO_WAY = 1 << 11;
        /// The last drive arrived.
        const ARRIVED = 1 << 12;
        /// New targets wait among those asked for.
        const TARGET_SET = 1 << 14;
        /// The weapons are given the targets held.
        const ENGAGING = 1 << 15;
        /// An attack order has come in.
        const ATTACK_ASKED = 1 << 16;
        /// An attack order is being carried out.
        const ATTACKING = 1 << 17;
        /// A stop is asked for, which a new tank has set.
        const STOP_ASKED = 1 << 18;
        /// The tank is stopping.
        const STOPPING = 1 << 19;
        /// [`OrderKind::Hold`](crate::order::OrderKind::Hold) has come in: stand and pick
        /// targets.
        const HOLD_ASKED = 1 << 20;
        /// The hold order is being carried out.
        const HOLDING = 1 << 21;
        /// A move order has come in.
        const MOVE_ASKED = 1 << 22;
        /// A move order is being carried out.
        const MOVING = 1 << 23;
        /// [`OrderKind::UseItem`](crate::order::OrderKind::UseItem) has come in, or the
        /// countdown of a carried item has run out.
        const ITEM_ASKED = 1 << 26;
        /// The use-item order is being carried out. A stop or a hold clears it.
        const USING_ITEM = 1 << 27;
        /// The search for targets is to start.
        const SEARCH_ASKED = 1 << 28;
        /// The tank picks its own targets.
        const SEARCHING = 1 << 29;
        /// An attack out of range or a drive under way starts the search. A new tank has
        /// it set.
        const SEARCHES_ON_THE_WAY = 1 << 30;
        /// The search also takes sheep and loose parts of another era.
        const WIDE_SEARCH = 1 << 31;
        /// What a new tank starts with.
        const NEW = Self::HALTED.bits() | Self::STOP_ASKED.bits() | Self::SEARCHES_ON_THE_WAY.bits();
        const _ = !0;
    }
}

/// How a drive ends.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Outcome {
    /// No way was found: [`DriveFlags::NO_WAY`].
    NoWay,
    /// The tank arrived: [`DriveFlags::ARRIVED`].
    Arrived,
    /// The drive was called off, which leaves neither.
    CalledOff,
}

/// Whether `Driver::settle` leaves [`DriveFlags::UNUSED_8`] set.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum AtSquare {
    Bit8,
    Neither,
}

/// A move order as the tank keeps it: the place or the object, and the distance the tank may
/// settle for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, serde::Serialize, serde::Deserialize)]
pub struct MoveTo {
    /// The place's x and z, for a move to a place.
    pub place: (i32, i32),
    /// The object to move to, or `None` for a move to the place.
    pub target: Option<u16>,
    /// The distance the order carried, in 256ths of a map point.
    pub distance: u16,
}

/// What a drive works with besides the tank's own record.
#[derive(Debug)]
pub struct Ground<'a> {
    /// The squares tanks hold.
    pub held: &'a mut Held,
    /// The tank's route record.
    pub route: &'a mut Route,
    /// The tank's number among the tanks.
    pub tank: TankNumber,
    /// The tank's x and z.
    pub position: (i32, i32),
    /// The tank's speed at its full setting, 5.
    pub full_speed: i32,
    /// The trig tables.
    pub trig: &'a TrigTable,
}

/// The way point number that stands for none yet.
const NO_WAY_POINT: u16 = 65_535;

/// How near its square a tank counts as there: half a map point.
const THERE: i32 = 32_768;

/// How much the ring a move order settles for widens on each step the tank is held up.
const RING_STEP: u16 = 362;

/// A length from its two parts, as driving measures one: the root is taken in whole numbers,
/// so the length is only good to a 256th of a map point.
#[must_use]
pub fn distance(across: i32, along: i32) -> i32 {
    let root = squared(across, along).isqrt();
    i32::try_from(root * 256).unwrap_or(i32::MAX)
}

/// The square of a length from its two parts, each square over 65,536.
fn squared(across: i32, along: i32) -> i64 {
    let square = |value: i32| i64::from(value) * i64::from(value) / 65_536;
    square(across) + square(along)
}

/// The square of a length of `value` 256ths of a map point, over 65,536.
fn squared_reach(value: u16) -> i64 {
    squared(i32::from(value) * 256, 0)
}

/// A change the drive asks of a tank's engine parts, in the order it came.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum EngineChange {
    /// The engines are started.
    Start,
    /// A drive ended and asks for the engines to stop, unless the tank's first part is a set
    /// of wheels of class 5.
    Stop,
}

/// What driving reads and writes of a tank.
#[derive(Debug, Clone, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub struct Driver {
    /// The tank's drive and order flags.
    pub flags: DriveFlags,
    /// The thrust the tank's mover made on the step before.
    pub thrust: i32,
    /// The tank is beaming in, and flattens what it lands on.
    pub beaming_in: bool,
    /// A count from 0 to 9 that makes the radar dot of a tank beaming in flash. Only the
    /// radar map reads and writes it.
    pub radar_blink: u8,
    /// The power-ups and their counts.
    pub power: Power,
    /// The rank.
    pub rank: Rank,
    /// The wait in steps.
    pub wait: u16,
    /// The wait a tank that beams in takes again when it lands.
    pub landing_wait: u16,
    /// The effect that stands on the tank's radar dish while it waits.
    pub wait_effect: Option<EffectNumber>,
    /// A part of the tank was destroyed while the player at the keyboard owned it.
    pub part_lost: bool,
    /// The era of the part put on the tank last, or `None` on a new tank.
    pub era: Option<EraSet>,
    /// The nearest and the farthest the tank fires, in 256ths of a map point.
    pub ranges: (u16, u16),
    /// The attack order as it came in.
    pub attack_order: Attack,
    /// The attack being carried out.
    pub attack: Attack,
    /// The targets asked for.
    pub wanted: Targets,
    /// The targets the weapons have.
    pub targets: Targets,
    /// The steps until the tank next looks for a target.
    pub search_wait: u8,
    /// The countdown of a carried item, which a new tank starts at 20.
    pub item_count: u8,
    engines: bool,
    engine_changes: Vec<EngineChange>,
    next: Square,
    making_for: Square,
    asked: (Square, bool),
    taken: (Square, bool),
    way_point: u16,
    heading: u16,
    speed: i32,
    order: MoveTo,
    working: MoveTo,
    ring: u16,
}

impl Default for Driver {
    fn default() -> Self {
        Self {
            flags: DriveFlags::empty(),
            thrust: 0,
            beaming_in: false,
            radar_blink: 0,
            landing_wait: 0,
            wait_effect: None,
            power: Power::default(),
            rank: Rank::default(),
            wait: 0,
            part_lost: false,
            era: None,
            ranges: (0, 0),
            attack_order: Attack::default(),
            attack: Attack::default(),
            wanted: Targets::default(),
            targets: Targets::default(),
            search_wait: 0,
            item_count: 20,
            engines: false,
            engine_changes: Vec::new(),
            next: (0, 0),
            making_for: (0, 0),
            asked: ((0, 0), false),
            taken: ((0, 0), false),
            way_point: NO_WAY_POINT,
            heading: 0,
            speed: 0,
            order: MoveTo::default(),
            working: MoveTo::default(),
            ring: 0,
        }
    }
}

impl Driver {
    /// The heading the tank's mover is to work towards.
    #[must_use]
    pub fn heading(&self) -> u16 {
        self.heading
    }

    /// The speed the tank's mover is to work towards.
    #[must_use]
    pub fn speed(&self) -> i32 {
        self.speed
    }

    /// Makes the tank wait `steps` longer. A wait that comes to anything but 0 sets
    /// [`DriveFlags::WAITING`] and [`DriveFlags::HALTED`] and the speed wanted to 0. The
    /// original then fetches the tank's radar, and what it does with it is not known.
    pub fn wait_for(&mut self, steps: u16) {
        let wait = self.wait.wrapping_add(steps);
        if wait != 0 {
            self.flags.insert(DriveFlags::WAITING | DriveFlags::HALTED);
            self.wait = wait;
            self.speed = 0;
        }
    }

    /// One step of the tank's wait, run on every step while it is [`DriveFlags::WAITING`], in
    /// the air as on the ground. A wait above 0 loses 1, and one already at 0 ends, clearing
    /// [`DriveFlags::WAITING`] and [`DriveFlags::HALTED`].
    pub fn run_wait(&mut self) {
        if !self.flags.contains(DriveFlags::WAITING) {
            return;
        }
        if self.wait != 0 {
            self.wait -= 1;
        } else {
            self.flags.remove(DriveFlags::WAITING | DriveFlags::HALTED);
        }
    }

    /// Whether the tank's engines have been started. The follower starts them as it starts a
    /// route, and a tank turns only once they are.
    #[must_use]
    pub fn engines_started(&self) -> bool {
        self.engines
    }

    /// Takes the changes to the engine parts the drive has asked for since the last take.
    pub fn take_engine_changes(&mut self) -> Vec<EngineChange> {
        std::mem::take(&mut self.engine_changes)
    }

    /// Marks the engines stopped.
    pub(crate) fn stop_engines(&mut self) {
        self.engines = false;
    }

    /// Marks the engines started, for the tests that need them running.
    #[cfg(test)]
    pub(crate) fn start_engines(&mut self) {
        self.engines = true;
    }

    /// The square the tank is making for.
    #[must_use]
    pub fn making_for(&self) -> Square {
        self.making_for
    }

    /// The number of the way point the tank is making for, or `None` before the first.
    #[cfg(test)]
    pub(crate) fn way_point(&self) -> Option<u16> {
        (self.way_point != NO_WAY_POINT).then_some(self.way_point)
    }

    /// Takes a move order, setting [`DriveFlags::MOVE_ASKED`].
    pub fn order_move(&mut self, order: MoveTo) {
        self.order = order;
        self.flags.insert(DriveFlags::MOVE_ASKED);
    }

    /// Gives up the squares the tank holds and stops it making for a square, leaving
    /// [`DriveFlags::UNUSED_8`] set when `how` says so.
    fn settle(&mut self, how: AtSquare, ground: &mut Ground<'_>) {
        ground.held.free(ground.tank);
        self.flags
            .remove(DriveFlags::UNUSED_7 | DriveFlags::UNUSED_8 | DriveFlags::MAKING_FOR);
        if how == AtSquare::Bit8 {
            self.flags.insert(DriveFlags::UNUSED_8);
        }
    }

    /// Ends a drive with `outcome`. The tank gives up its squares, halts with no thrust and
    /// asks for its engines to stop, and its route's last search is cleared.
    pub fn end_drive(&mut self, outcome: Outcome, ground: &mut Ground<'_>) {
        self.settle(AtSquare::Neither, ground);
        self.flags
            .remove(DriveFlags::NO_WAY | DriveFlags::ARRIVED | DriveFlags::DRIVING);
        match outcome {
            Outcome::NoWay => self.flags.insert(DriveFlags::NO_WAY),
            Outcome::Arrived => self.flags.insert(DriveFlags::ARRIVED),
            Outcome::CalledOff => {}
        }
        self.flags.insert(DriveFlags::HALTED);
        self.thrust = 0;
        ground
            .route
            .flags
            .remove(RouteFlags::ENDED | RouteFlags::FOUND | RouteFlags::OWED);
        self.engine_changes.push(EngineChange::Stop);
    }

    /// Asks for a drive to `square` unless one is asked for or under way. The search for it
    /// starts by forgetting the squares shut to the route.
    ///
    /// Says whether it asked, which is when the original sets the route's two squared
    /// distances.
    pub fn ask_drive(&mut self, square: Square) -> bool {
        let asks = !self
            .flags
            .intersects(DriveFlags::DRIVE_ASKED | DriveFlags::DRIVING);
        if asks {
            self.asked = (square, true);
            self.flags.insert(DriveFlags::DRIVE_ASKED);
        }
        asks
    }

    /// The two squared distances an attack's drive settles between: the square of the
    /// nearest range plus 25 square map points (0 for a range of 0), and the square of the
    /// farthest less 25 (0 when that is smaller). Each square goes through single precision.
    #[must_use]
    pub fn attack_ring(&self) -> Ring {
        const MARGIN: i32 = 1_638_400;
        const WORD: i32 = 256;
        let square = |word: u16| float_term(i32::from(word) * WORD, i32::from(word) * WORD);
        let (nearest, farthest) = (square(self.ranges.0), square(self.ranges.1));
        Ring {
            nearest: if nearest == 0 {
                0
            } else {
                nearest.saturating_add(MARGIN)
            },
            farthest: if farthest < MARGIN { 0 } else { farthest - MARGIN },
        }
    }

    /// One step of the tank's driving: the move order ([`Driver::step_move`]), then the
    /// drive ([`Driver::step_drive`]), whose answer it gives.
    ///
    /// `can_go_on` is [`shut_between`](super::squares::shut_between): whether the tank can
    /// go from one way point on to the next past the squares tanks hold, with the squares
    /// that refuse it when it cannot.
    pub fn step(
        &mut self,
        ground: &mut Ground<'_>,
        can_go_on: impl Fn(&Held, Square, Square) -> Result<(), Vec<Square>>,
    ) -> bool {
        self.step_move(ground);
        self.step_drive(ground, can_go_on)
    }

    /// Takes an attack order, setting [`DriveFlags::ATTACK_ASKED`].
    pub fn order_attack(&mut self, order: Attack) {
        self.attack_order = order;
        self.flags.insert(DriveFlags::ATTACK_ASKED);
    }

    /// Whether the squared distance `d` is in range: no nearer than the nearest range and no
    /// farther than the farthest.
    #[must_use]
    pub fn in_range(&self, d: i32) -> bool {
        let d = i64::from(d);
        squared_reach(self.ranges.0) <= d && d <= squared_reach(self.ranges.1)
    }

    /// Whether the squared distance `d` is well within range: under the farthest range less 2
    /// map points.
    #[must_use]
    pub fn well_in_range(&self, d: i32) -> bool {
        const MARGIN: i32 = 512;
        let reach = (i32::from(self.ranges.1) - MARGIN) * 256;
        i64::from(d) < squared(reach, 0)
    }

    /// One step of the move order: one that has come in becomes the one carried out, and a
    /// move to a place goes on. The world steps a move to an object ([`Driver::moving_to`]).
    pub fn step_move(&mut self, ground: &mut Ground<'_>) {
        if self.flags.contains(DriveFlags::MOVE_ASKED) {
            self.flags.remove(DriveFlags::MOVE_ASKED);
            self.flags.insert(DriveFlags::MOVING);
            self.working = self.order;
            self.ring = 0;
        }
        if self.flags.contains(DriveFlags::MOVING) && self.working.target.is_none() {
            self.move_to_place(ground);
        }
    }

    /// The object of the move to an object being carried out, which the world steps.
    #[must_use]
    pub fn moving_to(&self) -> Option<u16> {
        self.working
            .target
            .filter(|_| self.flags.contains(DriveFlags::MOVING))
    }

    /// Ends the move order and calls off the drive.
    pub fn end_move(&mut self, ground: &mut Ground<'_>) {
        self.flags.remove(DriveFlags::MOVING);
        self.end_drive(Outcome::CalledOff, ground);
    }

    /// One step of the drive: a drive asked for starts, one under way goes on, and the tank
    /// makes for its next square. True on the step the tank starts to follow a new route,
    /// when the original starts the material animations of its engines.
    pub fn step_drive(
        &mut self,
        ground: &mut Ground<'_>,
        can_go_on: impl Fn(&Held, Square, Square) -> Result<(), Vec<Square>>,
    ) -> bool {
        let before_the_first = self.way_point == NO_WAY_POINT;
        if self.flags.contains(DriveFlags::DRIVE_ASKED) {
            self.end_drive(Outcome::CalledOff, ground);
            self.taken = self.asked;
            self.flags.remove(DriveFlags::DRIVE_ASKED);
            self.flags.insert(DriveFlags::DRIVING);
        }
        if self.flags.contains(DriveFlags::DRIVING) {
            self.drive(ground, can_go_on);
        }
        if self.flags.contains(DriveFlags::MAKE_FOR) {
            self.settle(AtSquare::Neither, ground);
            ground.held.claim(ground.tank, self.next);
            self.flags.remove(DriveFlags::MAKE_FOR);
            self.flags.insert(DriveFlags::MAKING_FOR);
            self.making_for = self.next;
        }
        if self.flags.contains(DriveFlags::MAKING_FOR) {
            self.make_for(ground);
        }
        before_the_first && self.way_point != NO_WAY_POINT
    }

    /// One step of a move to a place, which is over once the drive has arrived. Until then it
    /// asks for a drive to the place's square, settles for as near as the ring it has widened
    /// to, and may start looking for targets on the way.
    fn move_to_place(&mut self, ground: &mut Ground<'_>) {
        if self.flags.contains(DriveFlags::ARRIVED) {
            self.end_move(ground);
            return;
        }
        if self.ask_drive(square_of(self.working.place.0, self.working.place.1)) {
            ground.route.ring.nearest = 0;
        }
        ground.route.ring.farthest = i32::try_from(squared_reach(self.ring)).unwrap_or(i32::MAX);
        self.search_on_the_way();
    }

    /// Asks for a search for targets from a drive or an attack out of range, when the tank
    /// [`DriveFlags::SEARCHES_ON_THE_WAY`] and is not already searching.
    pub fn search_on_the_way(&mut self) {
        let flags = self.flags;
        if flags.contains(DriveFlags::SEARCHES_ON_THE_WAY) && !flags.contains(DriveFlags::SEARCHING) {
            self.flags.insert(DriveFlags::SEARCH_ASKED);
        }
    }

    /// One step of a drive under way. It waits while a search is owed, asks for one when none
    /// has ended, follows the way found unless the tank is making for a square, and ends the
    /// drive when no way was found. The wait never happens, as [`RouteFlags::OWED`] is set and
    /// cleared within one search ([`Routes::step`](super::route::Routes::step)), so a tank
    /// whose search has not had its turn asks afresh on each step.
    fn drive(
        &mut self,
        ground: &mut Ground<'_>,
        can_go_on: impl Fn(&Held, Square, Square) -> Result<(), Vec<Square>>,
    ) {
        let flags = ground.route.flags;
        if flags.contains(RouteFlags::OWED) {
            return;
        }
        if !flags.contains(RouteFlags::ENDED) {
            let (square, forgets_shut) = self.taken;
            ground.route.ask(ground.position, corner(square), forgets_shut);
            self.way_point = NO_WAY_POINT;
            self.flags.insert(DriveFlags::UNUSED_8);
        } else if !flags.contains(RouteFlags::FOUND) {
            self.end_drive(Outcome::NoWay, ground);
        } else if !self.flags.contains(DriveFlags::MAKING_FOR) {
            self.follow(ground, can_go_on);
        }
    }

    /// The follower. Whether the tank can go on is asked of `can_go_on`. When it cannot, the
    /// drive arrives if the tank is within the ring a move order settles for, finds no way if
    /// the next way point is the last, and otherwise shuts the squares that refused it to the
    /// route and asks for a new drive to the same place.
    fn follow(
        &mut self,
        ground: &mut Ground<'_>,
        can_go_on: impl Fn(&Held, Square, Square) -> Result<(), Vec<Square>>,
    ) {
        self.settle(AtSquare::Neither, ground);
        if self.way_point == NO_WAY_POINT {
            self.flags.remove(DriveFlags::HALTED);
            self.engines = true;
            self.engine_changes.push(EngineChange::Start);
            self.way_point = 0;
        }
        let at = usize::from(self.way_point);
        let last = ground.route.way.len().saturating_sub(1);
        if at >= last {
            self.end_drive(Outcome::Arrived, ground);
            return;
        }
        let (this, next) = (ground.route.way[at], ground.route.way[at + 1]);
        let refused = match can_go_on(ground.held, this, next) {
            Ok(()) => {
                self.flags.insert(DriveFlags::MAKE_FOR);
                self.next = next;
                self.way_point += 1;
                return;
            }
            Err(refused) => refused,
        };
        if self.flags.intersects(DriveFlags::MOVE_ASKED | DriveFlags::MOVING) {
            let (x, z) = ground.route.place;
            let apart = squared(
                x.wrapping_sub(ground.position.0),
                z.wrapping_sub(ground.position.1),
            );
            if apart <= squared_reach(self.working.distance) {
                self.ring = self.ring.saturating_add(RING_STEP).min(self.working.distance);
                if apart <= squared_reach(self.ring) {
                    self.end_drive(Outcome::Arrived, ground);
                    return;
                }
            }
        }
        if at + 1 == last {
            self.end_drive(Outcome::NoWay, ground);
            return;
        }
        self.flags.insert(DriveFlags::HALTED);
        for square in refused {
            ground.route.shut_also(square);
        }
        self.end_drive(Outcome::CalledOff, ground);
        self.asked = (square_of(ground.route.place.0, ground.route.place.1), false);
        self.flags.insert(DriveFlags::DRIVE_ASKED);
    }

    /// One step of making for a square. Within half a map point of its corner the tank is
    /// there. Otherwise its mover is to head for the corner at the smaller of the distance
    /// and the tank's full speed.
    fn make_for(&mut self, ground: &mut Ground<'_>) {
        let (x, z) = corner(self.making_for);
        let across = x.wrapping_sub(ground.position.0);
        let along = z.wrapping_sub(ground.position.1);
        let apart = distance(across, along);
        if apart <= THERE {
            self.settle(AtSquare::Bit8, ground);
        } else {
            self.heading = arcsine_heading(along, across, apart, ground.trig);
            self.speed = apart.min(ground.full_speed);
        }
    }
}
