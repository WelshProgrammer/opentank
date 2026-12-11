//! The random shifts of the quicksand in the radar map's picture of the ground, which the
//! level's set-up draws last.

use tt_formats::liquid::Liquid;

use super::super::World;

/// The shift of each square of the radar map's ground picture that lies in quicksand, which
/// the picture gives the square's land colour in place of a shift of 0.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct QuicksandShifts {
    side: usize,
    shifts: Vec<Option<i8>>,
}

impl QuicksandShifts {
    /// The shift of the square at (`x`, `z`), or `None` for a square in no quicksand.
    #[must_use]
    pub fn at(&self, x: usize, z: usize) -> Option<i32> {
        if x >= self.side {
            return None;
        }
        self.shifts
            .get(z * self.side + x)
            .copied()
            .flatten()
            .map(i32::from)
    }
}

impl World {
    /// The shifts of the radar map's quicksand, drawn from the game's random numbers as the
    /// last thing the level's set-up draws. Each square in quicksand, row by row along x,
    /// takes −1, 0 or 1 from two draws, and the order of the draws keeps the game's random
    /// numbers in step with the original.
    pub fn quicksand_shifts(&mut self) -> QuicksandShifts {
        let (n, m) = (
            usize::from(self.sim.map.width()),
            usize::from(self.sim.map.height()),
        );
        let mut shifts = vec![None; n * m];
        for z in 0..m.saturating_sub(1) {
            for x in 0..n.saturating_sub(1) {
                if self.in_quicksand(x, z) {
                    let first = i8::from(self.sim.random.draw() & 1 != 0);
                    let second = i8::from(self.sim.random.draw() & 1 != 0);
                    shifts[z * n + x] = Some(first - second);
                }
            }
        }
        QuicksandShifts { side: n, shifts }
    }

    /// Whether the square at (`x`, `z`) lies in quicksand whose level is not 0 and not below
    /// the point's height.
    fn in_quicksand(&self, x: usize, z: usize) -> bool {
        let wet = u8::try_from(x)
            .ok()
            .zip(u8::try_from(z).ok())
            .and_then(|(px, pz)| self.sim.liquids.at(px, pz));
        wet.is_some_and(|wet| {
            wet.liquid == Liquid::Quicksand
                && wet.level != 0
                && self.ground_height(x, z) <= i32::from(wet.level)
        })
    }

    /// The map point's own height at (`x`, `z`), from −32 to 31.
    fn ground_height(&self, x: usize, z: usize) -> i32 {
        let low = i32::from(self.sim.map.record(x, z).bytes()[4] & 63);
        if low >= 32 { low - 64 } else { low }
    }
}
