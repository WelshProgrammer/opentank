//! Blending: the pass that softens the line where squares of neighbouring height
//! bands meet, by changing the variant and the `other` number of the pieces along it.
//!
//! The pass runs through z from 1 to height − 2 and, within each z, x from 1 to width − 2, and
//! blends the left edge and then the right edge of each square. Every edge sees what earlier
//! edges wrote, so the order changes the result.
//!
//! An edge lies between two pieces, A and B. It is blended only when their bands are
//! neighbours and the border between them carries on one way only from each end of the edge.
//! Those two directions, and whether the pieces beside the border are still plain, pick a row
//! of the edge's table. A row changes up to six pieces: A and B, A1 and B1 beside the border at
//! end 1, and A2 and B2 beside it at end 2.

mod rules;
#[cfg(test)]
mod tests;

use tt_formats::tiles::{Other, OtherPair};
use tt_random::Random;

use crate::ground::is_plain;
use crate::map::Map;
use crate::record::PieceGround;
use rules::{Check, Edge, End, Plain, Row, Spot, Step, Way, Who};

/// What mixing adds to the `other` number of the piece on the higher band.
const HIGHER_GAINS: u8 = 1;

/// What mixing adds to the `other` number of the piece on the lower band.
const LOWER_GAINS: u8 = 2;

/// The pairs of bands the original's test takes as neighbours, lower band first. It accepts
/// bands 0 and 5 as well as each band and the next, and no level has a band 5.
const NEIGHBOURS: [(u8, u8); 5] = [(0, 1), (1, 2), (2, 3), (3, 4), (0, 5)];

/// How many outcomes a random choice has: either side of the border can take the mix.
const CHOICES: u32 = 2;

/// The steps of a random choice that draws 0.
const DRAWN_0: [Step; 2] = [Step::Mix(Who::A1), Step::Mix(Who::B)];

/// The steps of a random choice that draws 1.
const DRAWN_1: [Step; 2] = [Step::Mix(Who::B1), Step::Mix(Who::A)];

/// Blends every edge of the map in the game's order, drawing from `random` where a row leaves
/// the choice open.
pub(crate) fn blend(map: &mut Map, random: &mut Random) {
    for z in map.square_rows().skip(1) {
        for x in map.square_columns().skip(1) {
            blend_edge(map, random, x, z, &rules::LEFT);
            blend_edge(map, random, x, z, &rules::RIGHT);
        }
    }
}

/// Blends one edge of square (`x`, `z`), or leaves the map as it was when the edge is not one
/// to blend, no row fits or a check fails.
fn blend_edge(map: &mut Map, random: &mut Random, x: usize, z: usize, edge: &Edge) {
    let Some(mut work) = Work::gather(map, x, z, edge) else {
        return;
    };
    let Some(row) = edge.rows.iter().find(|row| work.fits(row)) else {
        return;
    };
    if work.run(row.steps, edge, random) {
        work.write_back(map, x, z);
    }
}

fn are_neighbours(band: u8, other: u8) -> bool {
    NEIGHBOURS.contains(&(band.min(other), band.max(other)))
}

fn piece_at(map: &Map, x: usize, z: usize, spot: Spot) -> PieceGround {
    let (x, z) = spot.square_from(x, z);
    map.piece(x, z, spot.piece)
}

/// The way the border carries on from one end of an edge: the one way with band `first` on its
/// first piece and band `second` on its second. `None` when no way or more than one fits, or
/// when the border turns between two neighbouring ways.
fn follow<'a>(map: &Map, x: usize, z: usize, end: &'a End, first: u8, second: u8) -> Option<&'a Way> {
    let band = |spot: Spot| piece_at(map, x, z, spot).band();
    let turns_between = end
        .windows(2)
        .any(|ways| band(ways[0].second) == first && band(ways[1].first) == second);
    if turns_between {
        return None;
    }
    let mut ways = end
        .iter()
        .filter(|way| band(way.first) == first && band(way.second) == second);
    let way = ways.next()?;
    ways.next().is_none().then_some(way)
}

/// The working copies of the six pieces of one edge. Nothing reaches the map until the edge's
/// row has succeeded.
///
/// A working terrain value is one unsigned byte: it starts as the 5 bits read from the map,
/// additions and subtractions wrap at 8 bits, and the low 5 bits are written back.
#[derive(Debug)]
struct Work {
    ways: [Way; 2],
    spots: [Spot; Who::ALL.len()],
    pieces: [PieceGround; Who::ALL.len()],
}

impl Work {
    /// Reads A and B and follows the border from both ends, or `None` when the edge is not one
    /// to blend.
    fn gather(map: &Map, x: usize, z: usize, edge: &Edge) -> Option<Self> {
        let [a, b] = [edge.a, edge.b].map(|spot| piece_at(map, x, z, spot));
        if !are_neighbours(a.band(), b.band()) {
            return None;
        }
        let [end_1, end_2] = &edge.ends;
        let way_1 = follow(map, x, z, end_1, a.band(), b.band())?;
        let way_2 = follow(map, x, z, end_2, b.band(), a.band())?;
        let spots = Who::ALL.map(|who| match who {
            Who::A => edge.a,
            Who::B => edge.b,
            Who::A1 => way_1.first,
            Who::B1 => way_1.second,
            Who::A2 => way_2.second,
            Who::B2 => way_2.first,
        });
        Some(Self {
            ways: [*way_1, *way_2],
            spots,
            pieces: spots.map(|spot| piece_at(map, x, z, spot)),
        })
    }

    fn piece(&self, who: Who) -> PieceGround {
        self.pieces[who.index()]
    }

    fn is_plain(&self, who: Who) -> bool {
        is_plain(self.piece(who).other)
    }

    fn fits(&self, row: &Row) -> bool {
        let [way_1, way_2] = &self.ways;
        let agrees = |wanted: Plain, who: Who| match wanted {
            Plain::Any => true,
            Plain::Yes => self.is_plain(who),
            Plain::No => !self.is_plain(who),
        };
        row.d1 == way_1.direction
            && row.d2.contains(&way_2.direction)
            && agrees(row.a1, Who::A1)
            && agrees(row.b1, Who::B1)
    }

    /// What mixing adds to a piece's `other` number at this moment: the piece on the higher
    /// band gains less. "B is lower" compares the working terrain values of B and A.
    fn gain(&self, who: Who) -> u8 {
        let b_is_lower = self.piece(Who::B).terrain < self.piece(Who::A).terrain;
        if who.is_on_a_side() == b_is_lower {
            HIGHER_GAINS
        } else {
            LOWER_GAINS
        }
    }

    /// Mixes the piece `who` names: A, B, A1 or B1.
    fn mix(&mut self, who: Who) {
        let gain = self.gain(who);
        let other = &mut self.pieces[who.index()].other;
        *other = Other::new(other.get() + gain);
    }

    fn unmix(&mut self, who: Who) {
        let gain = self.gain(who);
        let other = &mut self.pieces[who.index()].other;
        *other = Other::new(other.get() + OtherPair::HALF_VALUES - gain);
    }

    fn add(&mut self, who: Who, amount: i8) {
        let terrain = &mut self.pieces[who.index()].terrain;
        *terrain = terrain.wrapping_add_signed(amount);
    }

    /// The check of a row, which fails the edge or mixes a piece at end 2.
    fn check(&mut self, check: Check) -> bool {
        match check {
            Check::Left => {
                if !self.is_plain(Who::B2) {
                    return false;
                }
                if self.is_plain(Who::A2) {
                    self.mix(Who::A2);
                }
                true
            }
            Check::Right => {
                if self.is_plain(Who::B2) {
                    if !self.is_plain(Who::A2) {
                        return false;
                    }
                    self.mix(Who::B2);
                }
                self.is_plain(Who::A)
            }
        }
    }

    /// Runs the steps of a row. `false` means a check failed and the edge is to be left alone.
    fn run(&mut self, steps: &[Step], edge: &Edge, random: &mut Random) -> bool {
        steps.iter().all(|step| self.step(*step, edge, random))
    }

    fn step(&mut self, step: Step, edge: &Edge, random: &mut Random) -> bool {
        match step {
            Step::Check => return self.check(edge.check),
            Step::Mix(who) => self.mix(who),
            Step::KeepMixed(who) => {
                if !self.is_plain(who) {
                    self.unmix(who);
                }
            }
            Step::Turn(amount) => {
                self.add(Who::A, amount);
                self.add(Who::B, amount);
                self.mix(Who::A);
                self.mix(Who::B);
            }
            Step::Corner => {
                for (who, amount) in edge.corner.adds {
                    self.add(who, amount);
                }
                self.unmix(edge.corner.unmix);
                self.mix(edge.corner.mix);
            }
            Step::Random => {
                let steps = if random.below(CHOICES) == 0 {
                    DRAWN_0
                } else {
                    DRAWN_1
                };
                for who in steps {
                    self.step(who, edge, random);
                }
            }
        }
        true
    }

    /// Writes the changed pieces back.
    fn write_back(&self, map: &mut Map, x: usize, z: usize) {
        for (spot, piece) in self.spots.iter().zip(self.pieces) {
            let (x, z) = spot.square_from(x, z);
            map.at_mut(x, z).set_piece(spot.piece, piece);
        }
    }
}
