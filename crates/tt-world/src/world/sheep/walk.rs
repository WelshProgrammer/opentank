//! How a sheep chooses its step, whether it may take one and how a black sheep looks for a
//! white one.

use tt_formats::Fixed;

use crate::animation::shared;
use crate::hit::grid::Grid;
use crate::machine::{Sheep, SheepState};
use crate::object::{HitBits, Kind, NOBODY, Object, ObjectNumber};
use crate::world::World;
use crate::world::standing::standing;

/// The steps of the 8 directions in map points along x and z: 0 is +z and they turn through
/// +x. The route search numbers its directions from −z, so its direction d is the sheep's
/// (4 − d) & 7.
const STEPS: [(i32, i32); 8] = [
    (0, 2),
    (2, 2),
    (2, 0),
    (2, -2),
    (0, -2),
    (-2, -2),
    (-2, 0),
    (-2, 2),
];

/// The directions ruled out within 4 points of each edge of the map: low x, high x, low z
/// and high z. Both high edges are measured by the map's width, as the original does.
const NEAR_EDGE: i32 = 4;
const OFF_LOW_X: [u8; 3] = [5, 6, 7];
const OFF_HIGH_X: [u8; 3] = [1, 2, 3];
const OFF_LOW_Z: [u8; 3] = [3, 4, 5];
const OFF_HIGH_Z: [u8; 3] = [0, 1, 7];

/// The band a sheep grazes on, and the band a sheep choosing a step takes in its place when
/// a white sheep on grass finds no grass to step to.
const GRASS: u8 = 1;
const NOT_GRASS: u8 = 6;

/// How the search for a direction takes an allowed one: at once, when the step may be taken, or
/// when the step may be taken and a white sheep lies that way.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mode {
    Any,
    Steps,
    TowardsWhite,
}

/// The cells searched for a white sheep ahead, before the signs of `SIGNS`: table A for a
/// straight direction (swapped about for x and z), and table C for a diagonal one.
const TABLE_A: [(i32, i32); 17] = [
    (0, 0),
    (0, 1),
    (0, 2),
    (1, 1),
    (-1, 1),
    (1, 0),
    (-1, 0),
    (0, 3),
    (1, 2),
    (-1, 2),
    (0, 4),
    (1, 3),
    (-1, 3),
    (2, 3),
    (-2, 3),
    (2, 2),
    (-2, 2),
];
const TABLE_C: [(i32, i32); 17] = [
    (0, 0),
    (1, 1),
    (1, 0),
    (0, 1),
    (1, -1),
    (-1, 1),
    (2, 2),
    (2, 1),
    (1, 2),
    (2, 0),
    (0, 2),
    (3, 2),
    (2, 3),
    (3, 1),
    (1, 3),
    (3, 0),
    (0, 3),
];

/// The signs the searched cells take, by direction.
const SIGNS: [(i32, i32); 8] = [
    (-1, 1),
    (1, 1),
    (1, 1),
    (1, -1),
    (1, -1),
    (-1, -1),
    (-1, -1),
    (-1, 1),
];

/// The cells searched in direction `direction`, about the sheep's own.
fn search_cells(direction: u8) -> impl Iterator<Item = (i32, i32)> {
    let direction = usize::from(direction & 7);
    let (sx, sz) = SIGNS[direction];
    let table = match direction {
        0 | 4 => TABLE_A,
        2 | 6 => TABLE_A.map(|(u, v)| (v, u)),
        _ => TABLE_C,
    };
    table.into_iter().map(move |(u, v)| (sx * u, sz * v))
}

impl World {
    /// The band under (`x`, `z`), as a tank's speed takes it, or 127 off the map.
    pub(super) fn band_under(&self, x: Fixed, z: Fixed) -> u8 {
        self.sim.map.band_at(x, z)
    }

    /// Whether the sheep at `index` may stand on map point (`x`, `z`). It may not in a
    /// liquid, nor on a grid cell (2 by 2 points) that holds a terrain sprite, that an
    /// object shuts to nobody's side ([`World::cell_shut`]), or where another object
    /// stands on the ground.
    fn may_stand(&self, index: usize, (x, z): (i32, i32)) -> bool {
        let (cx, cz) = (x / 2, z / 2);
        let point = |along: i32| u8::try_from(along).ok();
        if let (Some(px), Some(pz)) = (point(x), point(z))
            && self.sim.liquids.at(px, pz).is_some_and(|wet| wet.level != 0)
        {
            return false;
        }
        let points = [(0, 0), (1, 0), (0, 1), (1, 1)].map(|(ax, az)| (2 * cx + ax, 2 * cz + az));
        let sprite_on = |(px, pz): (i32, i32)| {
            self.sim.sprites.iter().any(|sprite| {
                sprite.in_use() && (i32::from(sprite.point().0), i32::from(sprite.point().1)) == (px, pz)
            })
        };
        if points.iter().copied().any(sprite_on) {
            return false;
        }
        let marked = |(px, pz): (i32, i32)| {
            let at = |along: i32| usize::try_from(along).ok();
            at(px)
                .zip(at(pz))
                .is_some_and(|(px, pz)| self.sim.grid.is_marked(px, pz))
        };
        if points.iter().any(|point| marked(*point)) && self.cell_shut(cx, cz) {
            return false;
        }
        let cell = |along: i32| usize::try_from(along).ok().filter(|cell| *cell < Grid::SIDE);
        if let (Some(cx), Some(cz)) = (cell(cx), cell(cz)) {
            let others = self.sim.grid.cell_at(cx, cz).iter().map(|other| other.index());
            let standing = others
                .filter(|other| *other != index)
                .any(|other| !self.sim.objects[other].aloft);
            if standing {
                return false;
            }
        }
        true
    }

    /// Whether grid cell (`cx`, `cz`) is shut to nobody's side: one of its points is marked
    /// and the highest-numbered loose object filed over it by points shuts the square
    /// (`Standing::first_test`).
    fn cell_shut(&self, cx: i32, cz: i32) -> bool {
        let covers = |(number, object): &(ObjectNumber, &Object)| {
            !object.gone
                && object.parent.is_none()
                && object.hit_bits.contains(HitBits::BY_POINT)
                && self
                    .sim
                    .grid
                    .points_of(*number)
                    .is_some_and(|((x0, x1), (z0, z1))| {
                        (x0 / 2..=x1 / 2).contains(&cx) && (z0 / 2..=z1 / 2).contains(&cz)
                    })
        };
        let points = [(1, 1), (1, 0), (0, 1), (0, 0)].map(|(ax, az)| (2 * cx + ax, 2 * cz + az));
        let marked = points.iter().any(|(x, z)| {
            usize::try_from(*x)
                .ok()
                .zip(usize::try_from(*z).ok())
                .is_some_and(|(x, z)| self.sim.grid.is_marked(x, z))
        });
        marked
            && (0..self.sim.objects.len())
                .rev()
                .filter_map(|index| ObjectNumber::new(index).map(|number| (number, &self.sim.objects[index])))
                .find(covers)
                .is_some_and(|(_, object)| standing(object).first_test(NOBODY, |_| false))
    }

    /// Whether the sheep at `index` may take a step in direction `direction` from map
    /// point (`x`, `z`): it must be able to stand on the point stepped to, on the map, and
    /// for a diagonal step on the points of the two directions beside it too.
    pub(in crate::world) fn may_step(&self, index: usize, (x, z): (i32, i32), direction: u8) -> bool {
        let to = |direction: u8| {
            let (dx, dz) = STEPS[usize::from(direction & 7)];
            (x + dx, z + dz)
        };
        let (width, height) = (i32::from(self.sim.map.width()), i32::from(self.sim.map.height()));
        let (tx, tz) = to(direction);
        if !(0..width).contains(&tx) || !(0..height).contains(&tz) || !self.may_stand(index, (tx, tz)) {
            return false;
        }
        direction.is_multiple_of(2)
            || (self.may_stand(index, to(direction.wrapping_add(1)))
                && self.may_stand(index, to(direction.wrapping_sub(1))))
    }

    /// A direction for the sheep at `index` and the point it steps to, from the odd point
    /// it stands on. Looking for a white sheep, the search starts from the sheep's last
    /// direction, and otherwise from up to 3 either side of it at random. It goes round all
    /// 8 in a random way, skipping those that lead off near the map's edge.
    fn direction_for(&mut self, index: usize, mode: Mode, band: u8) -> Option<(u8, (i32, i32))> {
        let record = self.sheep_at(index)?;
        let [x, _, z] = self.sim.objects[index].world.translation();
        let (px, pz) = ((x / Fixed::ONE.0) | 1, (z / Fixed::ONE.0) | 1);
        let last = record.direction;
        let first = if mode == Mode::TowardsWhite {
            last
        } else {
            let drawn = u8::try_from(self.sim.random.below(7)).unwrap_or(0);
            drawn.wrapping_add(last).wrapping_sub(3) & 7
        };
        let by: u8 = if self.sim.random.draw() & 1 == 1 { 1 } else { 7 };
        let size = i32::from(self.sim.map.width());
        let mut ruled_out = Vec::new();
        for (near, directions) in [
            (px < NEAR_EDGE, OFF_LOW_X),
            (px >= size - NEAR_EDGE, OFF_HIGH_X),
            (pz < NEAR_EDGE, OFF_LOW_Z),
            (pz >= size - NEAR_EDGE, OFF_HIGH_Z),
        ] {
            if near {
                ruled_out.extend(directions);
            }
        }
        let mut direction = first;
        for _ in 0..STEPS.len() {
            if !ruled_out.contains(&direction) {
                let (dx, dz) = STEPS[usize::from(direction)];
                let to = (px + dx, pz + dz);
                let taken = match mode {
                    Mode::Any => true,
                    Mode::Steps => {
                        let on_grass = || {
                            self.band_under(Fixed(to.0 * Fixed::ONE.0), Fixed(to.1 * Fixed::ONE.0)) == GRASS
                        };
                        self.may_step(index, (px, pz), direction)
                            && (band != GRASS || record.blackness != Sheep::WHITE || on_grass())
                    }
                    Mode::TowardsWhite => {
                        self.may_step(index, (px, pz), direction)
                            && self.white_sheep_ahead(index, direction).is_some()
                    }
                };
                if taken {
                    return Some((direction, (to.0 * Fixed::ONE.0, to.1 * Fixed::ONE.0)));
                }
            }
            direction = direction.wrapping_add(by) & 7;
        }
        None
    }

    /// The sheep at `index` chooses a step ([`SheepState::Chosen`]).
    ///
    /// A white sheep on grass looks for a step onto grass first. A black sheep looks for a
    /// step towards a white one. Then any step it may take will do, and last any direction
    /// at all. Going straight on or back, the sheep waits 28 steps with one of its two
    /// step animations at random; turning, it waits 14 with the animation for that side.
    pub(crate) fn choose_step(&mut self, index: usize) {
        const STRAIGHT_WAIT: u16 = 28;
        const TURN_WAIT: u16 = 14;
        let Some(record) = self.sheep_at(index) else {
            return;
        };
        self.change_sheep(index, |record| record.state = SheepState::Chosen);
        let [x, _, z] = self.sim.objects[index].world.translation();
        let under = self.band_under(Fixed(x), Fixed(z));
        let mut band = under;
        let mut chosen = None;
        if record.blackness == Sheep::WHITE && under == GRASS {
            chosen = self.direction_for(index, Mode::Steps, GRASS);
            band = NOT_GRASS;
        }
        if chosen.is_none() && record.blackness != Sheep::WHITE {
            chosen = self.direction_for(index, Mode::TowardsWhite, NOT_GRASS);
        }
        if chosen.is_none() {
            chosen = self.direction_for(index, Mode::Steps, band);
        }
        if chosen.is_none() {
            chosen = self.direction_for(index, Mode::Any, under);
        }
        let Some((direction, target)) = chosen else {
            return;
        };
        let turned = direction.wrapping_sub(record.direction & 7) & 7;
        let (wait, step) = match turned {
            0 | 4 if self.sim.random.draw() % 2 == 1 => (STRAIGHT_WAIT, shared::SHEEP_STEPS_OTHER_WAY),
            0 | 4 => (STRAIGHT_WAIT, shared::SHEEP_STEPS_ONE_WAY),
            1..=3 => (TURN_WAIT, shared::SHEEP_STEPS_OTHER_WAY),
            _ => (TURN_WAIT, shared::SHEEP_STEPS_ONE_WAY),
        };
        self.change_sheep(index, |record| {
            record.direction = direction;
            record.target = target;
            record.count = wait;
        });
        self.animate(index, step);
    }

    /// For a black sheep, the first white sheep in the 17 grid cells that lie ahead in
    /// `direction`, in the order of the search tables. Any other sheep finds none.
    pub(in crate::world) fn white_sheep_ahead(&self, index: usize, direction: u8) -> Option<usize> {
        let record = self.sheep_at(index)?;
        if record.blackness != Sheep::BLACK {
            return None;
        }
        let [x, _, z] = self.sim.objects[index].world.translation();
        let (cx, cz) = ((x / Fixed::ONE.0) >> 1, (z / Fixed::ONE.0) >> 1);
        let side = 0..i32::try_from(Grid::SIDE).unwrap_or(i32::MAX);
        search_cells(direction)
            .map(|(u, v)| (cx + u, cz + v))
            .filter(|(x, z)| side.contains(x) && side.contains(z))
            .find_map(|(x, z)| {
                let (x, z) = (usize::try_from(x).ok()?, usize::try_from(z).ok()?);
                self.sim.grid.cell_at(x, z).iter().map(|other| other.index()).find(|other| {
                    *other != index
                        && matches!(self.sim.objects[*other].kind, Kind::Sheep(sheep) if sheep.byte_0 == 0 && sheep.blackness == Sheep::WHITE)
                })
            })
    }
}
