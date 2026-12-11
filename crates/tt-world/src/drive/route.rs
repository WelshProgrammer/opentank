//! The search for a way and the routes it runs over, one search a step.

#[cfg(test)]
mod tests;

use tt_random::Random;

use super::{SIDE, Square, TankNumber, square_of};

/// The step table: for each square the number of steps from the start, or one of two marks.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct StepTable {
    steps: Vec<u16>,
    size: (u8, u8),
}

/// The eight directions as [`direction`] numbers them, by the x and z each steps: 0 is −z and
/// they turn through +x.
const STEPS: [(i8, i8); 8] = [
    (0, -1),
    (1, -1),
    (1, 0),
    (1, 1),
    (0, 1),
    (-1, 1),
    (-1, 0),
    (-1, -1),
];

/// The order the neighbours of a square are tried in, as turns from the direction of the
/// target (a table the original's code fills).
const TURNS: [usize; 8] = [0, 1, 7, 2, 6, 4, 3, 5];

/// The squares that must not be shut for the tank's block of 2 by 2 to move in each
/// direction, as offsets from the square the tank is on.
pub(super) const CLEAR: [&[(i8, i8)]; 8] = [
    &[(-1, -2), (0, -2)],
    &[(-1, -2), (0, -2), (1, -2), (1, 0)],
    &[(1, -1)],
    &[(1, -1), (1, 0), (0, 1), (-1, 1)],
    &[(-1, 1)],
    &[(-2, -1), (-2, 0), (-2, 1), (0, 1)],
    &[(-2, -1), (-2, 0)],
    &[(-2, 0), (-2, -1), (-2, -2), (-1, -2), (0, -2)],
];

/// The squares the way back tests in each direction in place of [`CLEAR`]: the same but
/// for directions 0 and 6, which test only the square at (−1, −1).
pub(super) const CLEAR_BACK: [&[(i8, i8)]; 8] = [
    &[(-1, -1)],
    CLEAR[1],
    CLEAR[2],
    CLEAR[3],
    CLEAR[4],
    CLEAR[5],
    &[(-1, -1)],
    CLEAR[7],
];

/// Which of the two walks over the step table a neighbour is looked for in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Walk {
    /// The spread.
    Spread,
    /// The way back.
    Back,
}

/// How many squares a list of the spread holds, and how many way points a route.
const LIST_ROOM: usize = 511;
const WAY_POINTS: usize = 512;

/// The direction from one square towards another. A square is taken to lie towards −z of
/// itself. No caller asks it of one square: the read-back compares the
/// square with the start first, and the spread draws a random direction there instead.
pub(super) fn direction(from: Square, to: Square) -> usize {
    let sign = |from: u8, to: u8| (i16::from(to) - i16::from(from)).signum();
    let towards = (sign(from.0, to.0), sign(from.1, to.1));
    STEPS
        .iter()
        .position(|(x, z)| (i16::from(*x), i16::from(*z)) == towards)
        .unwrap_or(0)
}

/// The squared distances a square may be from the target to count as close enough, in 16.16
/// square map points.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, serde::Serialize, serde::Deserialize)]
pub struct Ring {
    /// The least.
    pub nearest: i32,
    /// The most.
    pub farthest: i32,
}

impl Ring {
    /// Whether `square` is close enough to `target`, one square apart counting as 65,536.
    #[must_use]
    pub fn holds(self, square: Square, target: Square) -> bool {
        const SQUARE: i64 = 65_536;
        let apart = |from: u8, to: u8| i64::from(to) - i64::from(from);
        let (across, along) = (apart(square.0, target.0), apart(square.1, target.1));
        let distance = (across * across + along * along) * SQUARE;
        (i64::from(self.nearest)..=i64::from(self.farthest)).contains(&distance)
    }
}

impl StepTable {
    /// The mark of a square the spread has not reached.
    pub const UNREACHED: u16 = 65_535;
    /// The mark of a square that is shut.
    pub const SHUT: u16 = 65_534;

    /// The table filled for a map of `size`: every square `is_shut` refuses is shut and the
    /// rest are not reached, and then every square of `also_shut` is shut. A tank with no
    /// first part gets `|_| true`.
    #[must_use]
    pub fn new(size: (u8, u8), is_shut: impl Fn(Square) -> bool, also_shut: &[Square]) -> Self {
        let mut table = Self {
            steps: vec![Self::UNREACHED; SIDE * SIDE],
            size,
        };
        for z in 0..size.1 {
            for x in 0..size.0 {
                if is_shut((x, z)) {
                    table.set((x, z), Self::SHUT);
                }
            }
        }
        for square in also_shut {
            table.set(*square, Self::SHUT);
        }
        table
    }

    /// A square's value.
    #[must_use]
    pub fn at(&self, (x, z): Square) -> u16 {
        let at = usize::from(z) * SIDE + usize::from(x);
        self.steps.get(at).copied().unwrap_or(Self::SHUT)
    }

    fn set(&mut self, (x, z): Square, value: u16) {
        if let Some(entry) = self.steps.get_mut(usize::from(z) * SIDE + usize::from(x)) {
            *entry = value;
        }
    }

    fn offset((x, z): Square, (across, along): (i8, i8)) -> Option<Square> {
        Some((x.checked_add_signed(across)?, z.checked_add_signed(along)?))
    }

    /// The four squares of the block of 2 by 2 that has `square` at its far corner, less
    /// any with a coordinate below 0.
    fn block(square: Square) -> impl Iterator<Item = Square> {
        [(-1, -1), (0, -1), (-1, 0), (0, 0)]
            .into_iter()
            .filter_map(move |by| Self::offset(square, by))
    }

    /// Whether a tank cannot stand at `square`: one of the four squares of its
    /// block is shut.
    #[must_use]
    pub fn blocked(&self, square: Square) -> bool {
        Self::block(square).any(|square| self.at(square) == Self::SHUT)
    }

    /// The first square of `square`, the one after it in z, the one after it in x and the
    /// one after that in both, each held to the map's size less 1, where a tank can stand.
    /// `None` when it can stand at none of them.
    fn nudged(&self, (x, z): Square) -> Option<Square> {
        let last = |size: u8| size.saturating_sub(1);
        let held = |value: u8, size: u8| value.min(last(size));
        let (width, height) = self.size;
        [(0, 0), (0, 1), (1, 0), (1, 1)]
            .into_iter()
            .map(|(across, along)| {
                (
                    held(x.saturating_add(across), width),
                    held(z.saturating_add(along), height),
                )
            })
            .find(|square| !self.blocked(*square))
    }

    /// The neighbour of `square` in `direction` when the tank's block may move there: the
    /// move keeps inside the map's bounds and none of the squares the block newly covers is
    /// shut. The neighbour's own value is for the caller to judge.
    ///
    /// A move towards −x or −z needs that coordinate above 1. A move towards +x or +z needs
    /// it below the map's size less 2 in the spread and less 1 in the way back, which also
    /// tests other squares for directions 0 and 6 ([`CLEAR_BACK`]).
    fn neighbour(&self, square: Square, direction: usize, walk: Walk) -> Option<Square> {
        let (across, along) = STEPS[direction];
        let (width, height) = self.size;
        let margin = match walk {
            Walk::Spread => 2,
            Walk::Back => 1,
        };
        let inside = |value: u8, step: i8, size: u8| match step {
            -1 => value > 1,
            1 => i16::from(value) < i16::from(size) - margin,
            _ => true,
        };
        if !inside(square.0, across, width) || !inside(square.1, along, height) {
            return None;
        }
        let tested = match walk {
            Walk::Spread => CLEAR[direction],
            Walk::Back => CLEAR_BACK[direction],
        };
        let clear = tested
            .iter()
            .all(|by| Self::offset(square, *by).is_none_or(|square| self.at(square) != Self::SHUT));
        clear.then(|| Self::offset(square, (across, along))).flatten()
    }

    fn neighbours(&self, square: Square, first: usize, walk: Walk) -> impl Iterator<Item = Square> + '_ {
        TURNS
            .iter()
            .filter_map(move |turn| self.neighbour(square, (first + turn) % STEPS.len(), walk))
    }

    /// The spread: from `start`, list by list, until a square is within `ring`
    /// of `target`. Gives that square, or `None` when a list comes up empty or full.
    ///
    /// The neighbours of a square are tried from the direction towards the target. On the
    /// target square itself, which is nearer than the least distance when the spread goes
    /// on from it, the direction is the low 3 bits of the world's next random number, drawn
    /// then and at no other time. The least distance is never negative, since a drive
    /// stores none that is.
    fn spread(&mut self, start: Square, target: Square, ring: Ring, random: &mut Random) -> Option<Square> {
        let mut current = vec![start];
        self.set(start, 0);
        while !current.is_empty() {
            let mut next = Vec::new();
            for square in current {
                if ring.holds(square, target) {
                    return Some(square);
                }
                let value = self.at(square);
                let first = if square == target {
                    debug_assert!(ring.nearest >= 0, "a negative least distance");
                    usize::from(random.draw() & 7)
                } else {
                    direction(square, target)
                };
                let open: Vec<Square> = self
                    .neighbours(square, first, Walk::Spread)
                    .filter(|neighbour| self.at(*neighbour) == Self::UNREACHED)
                    .collect();
                for neighbour in open {
                    if self.at(neighbour) != Self::UNREACHED {
                        continue;
                    }
                    if next.len() == LIST_ROOM {
                        return None;
                    }
                    self.set(neighbour, value.saturating_add(1));
                    next.push(neighbour);
                    if ring.holds(neighbour, target) {
                        return Some(neighbour);
                    }
                }
            }
            current = next;
        }
        None
    }

    /// Reads the way back from `end` to `start` and turns it round, so the first way point
    /// is the start. `None` when no neighbour is nearer the start or the way is longer than
    /// 512 squares.
    fn way_back(&self, start: Square, end: Square) -> Option<Vec<Square>> {
        let mut way = vec![end];
        let mut present = end;
        while present != start {
            let value = self.at(present);
            let nearer = |neighbour: &Square| {
                let theirs = self.at(*neighbour);
                theirs != Self::SHUT && (theirs < value || (theirs == 0 && value == 0))
            };
            let first = direction(present, start);
            present = self.neighbours(present, first, Walk::Back).find(nearer)?;
            if way.len() == WAY_POINTS {
                return None;
            }
            way.push(present);
        }
        way.reverse();
        Some(way)
    }
}

/// A way found: its way points from the start square to the square the spread ended on,
/// one step apart.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Way {
    /// The way points.
    pub points: Vec<Square>,
    /// The start square, after the search has moved it to one the tank can stand at.
    pub start: Square,
    /// The square the way ends on, which replaces the target.
    pub end: Square,
}

/// The search over a filled step table, from `start` to within `ring` of `target`.
/// `has_sprite` says whether a square has a terrain sprite.
///
/// The target is first moved to at least 1 in x and z. An end the tank cannot stand at is
/// moved to the first of the square, the next in z, the next in x and the next in both where
/// it can, and the search goes on unless both ends fail. The tank's own block about the start
/// is opened, less its squares with a terrain sprite, and so is the target square. Only the
/// spread draws from `random`.
#[must_use]
pub fn search(
    mut table: StepTable,
    (start, target): (Square, Square),
    ring: Ring,
    has_sprite: impl Fn(Square) -> bool,
    random: &mut Random,
) -> Option<Way> {
    let target = (target.0.max(1), target.1.max(1));
    let (from, to) = match (table.nudged(start), table.nudged(target)) {
        (None, None) => return None,
        (from, to) => (from.unwrap_or(start), to.unwrap_or(target)),
    };
    for square in StepTable::block(from) {
        if !has_sprite(square) {
            table.set(square, StepTable::UNREACHED);
        }
    }
    table.set(to, StepTable::UNREACHED);
    let end = table.spread(from, to, ring, random)?;
    let points = table.way_back(from, end)?;
    Some(Way {
        points,
        start: from,
        end,
    })
}

bitflags::bitflags! {
    /// The state of a route's search.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, serde::Serialize, serde::Deserialize)]
    pub struct RouteFlags: u8 {
        /// A search is asked for.
        const ASKED = 1 << 0;
        /// The search has ended.
        const ENDED = 1 << 1;
        /// The search found a way.
        const FOUND = 1 << 2;
        /// A search is owed.
        const OWED = 1 << 3;
        /// The record is kept out of the searching.
        const KEPT_OUT = 1 << 4;
        /// The search starts by emptying the list of squares shut to this route. A drive the
        /// tank asks for sets it, and the new drive after a refused way point keeps the
        /// list.
        const FORGETS_SHUT = 1 << 5;
    }
}

/// A tank's route: the search asked for and the way it found.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default, serde::Serialize, serde::Deserialize)]
pub struct Route {
    /// The x and z the drive is going to.
    pub place: (i32, i32),
    /// The way points.
    pub way: Vec<Square>,
    /// Squares shut to this search besides those the square table shuts.
    pub also_shut: Vec<Square>,
    /// How close to the target the search may end.
    pub ring: Ring,
    /// The square the search starts from.
    pub start: Square,
    /// The square it is going to.
    pub target: Square,
    /// The state of the search.
    pub flags: RouteFlags,
}

impl Route {
    /// How many squares [`Route::also_shut`] holds before it starts again from empty.
    pub const ALSO_SHUT_ROOM: usize = 64;

    /// Clears the record for a new tank: no way points, no squares also shut, and the place,
    /// the start and the target at 0. The ring and the flags stay as the last tank left
    /// them, so until the new tank's first drive a stale request makes a search from square
    /// (0, 0) to itself, and a record kept out stays out.
    pub fn reuse(&mut self) {
        self.place = (0, 0);
        self.way.clear();
        self.also_shut.clear();
        self.start = (0, 0);
        self.target = (0, 0);
    }

    /// Asks for a search to `place` from the square whose least corner is nearest the tank.
    /// With `forgets_shut` the search first empties the squares also shut.
    pub fn ask(&mut self, tank: (i32, i32), place: (i32, i32), forgets_shut: bool) {
        const HALF: i32 = 32_768;
        self.place = place;
        self.way.clear();
        self.start = square_of(tank.0.wrapping_add(HALF), tank.1.wrapping_add(HALF));
        self.target = square_of(place.0, place.1);
        self.flags = RouteFlags::ASKED;
        self.flags.set(RouteFlags::FORGETS_SHUT, forgets_shut);
    }

    /// Adds a square to those shut to this route's searches, with no test for one already
    /// there. A 65th square empties the list first and is left alone in it.
    pub fn shut_also(&mut self, square: Square) {
        if self.also_shut.len() >= Self::ALSO_SHUT_ROOM {
            self.also_shut.clear();
        }
        self.also_shut.push(square);
    }

    /// Runs the route's search with `find` and keeps the outcome: the way points, the start
    /// and the end of a way found, or a search ended with nothing found.
    fn run(&mut self, find: impl FnOnce(&Self) -> Option<Way>) {
        if self.flags.contains(RouteFlags::FORGETS_SHUT) {
            self.also_shut.clear();
        }
        self.way.clear();
        if let Some(way) = find(self) {
            self.way = way.points;
            self.start = way.start;
            self.target = way.end;
            self.flags = RouteFlags::ENDED | RouteFlags::FOUND;
        } else {
            self.flags.remove(RouteFlags::OWED);
            self.flags.insert(RouteFlags::ENDED);
        }
    }
}

/// The routes, one a tank, and the place the searching has reached among them. Each level's
/// world has its own.
#[derive(Debug, Clone, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub struct Routes {
    records: Vec<Route>,
    next: usize,
}

impl Default for Routes {
    fn default() -> Self {
        Self {
            records: vec![Route::default(); Self::RECORDS],
            next: 0,
        }
    }
}

impl Routes {
    /// How many routes there are.
    pub const RECORDS: usize = 96;

    /// The route of tank `number`.
    #[must_use]
    pub fn record(&self, number: TankNumber) -> Option<&Route> {
        self.records.get(number.index())
    }

    /// The route of tank `number`, to change.
    pub fn record_mut(&mut self, number: TankNumber) -> Option<&mut Route> {
        self.records.get_mut(number.index())
    }

    /// One step of the searching: at most one search runs a step. The routes are looked at in
    /// turn from where the last step stopped, wrapping round, until one search has run or all
    /// 96 have been looked at. A route kept out is passed over. In the others a search asked
    /// for becomes owed, and an owed one runs in full with `find`. Says which tank's route was
    /// searched.
    pub fn step(&mut self, find: impl FnOnce(TankNumber, &Route) -> Option<Way>) -> Option<TankNumber> {
        for _ in 0..Self::RECORDS {
            let number = self.next;
            self.next = (self.next + 1) % Self::RECORDS;
            let record = &mut self.records[number];
            if record.flags.contains(RouteFlags::KEPT_OUT) {
                continue;
            }
            if record.flags.contains(RouteFlags::ASKED) {
                record.flags.remove(RouteFlags::ASKED);
                record.flags.insert(RouteFlags::OWED);
            }
            if record.flags.contains(RouteFlags::OWED) {
                let tank = TankNumber::from_index(number)?;
                record.run(|record| find(tank, record));
                return Some(tank);
            }
        }
        None
    }
}
