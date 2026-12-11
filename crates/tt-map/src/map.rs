//! The map array: one record for each point, 128 points to a column whatever the level's size.

#[cfg(test)]
mod tests;

use std::ops::Range;

use tt_formats::level::{MapPoint, Terrain};
#[cfg(any(test, feature = "test-support"))]
use tt_formats::parallel;
use tt_formats::tiles::Piece;
use tt_random::Random;

use crate::record::{PieceGround, PointRecord};
use crate::shape::NoShape;
use crate::{blend, ground, project, shape};

/// The map of one level, as the game holds it in its map array once the level has loaded.
///
/// The record of point (x, z) is at index x × 128 + z. Point (x, z) is the top corner on screen
/// of the square its record describes, with (x + 1, z) on the right, (x, z + 1) on the left and
/// (x + 1, z + 1) at the bottom. The points of the last column and row have no square.
#[derive(Debug, Clone, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub struct Map {
    width: u8,
    height: u8,
    records: Box<[PointRecord]>,
}

impl Map {
    /// Points along a side of the map array.
    pub const SIDE: usize = 128;

    /// The map of a level's terrain: its heights, shapes and blended ground.
    ///
    /// Blending draws from `random`, which the game seeds with [`Random::LEVEL_SEED`] before
    /// every level.
    ///
    /// # Errors
    ///
    /// [`NoShape`] for a square whose corners lie in a way the game has no shape for.
    pub fn load(terrain: &Terrain<'_>, random: &mut Random) -> Result<Self, NoShape> {
        let mut map = Self::plain(terrain)?;
        map.blend(random);
        Ok(map)
    }

    /// The map of each terrain, built across the thread pool and given in the terrains' order,
    /// for tests. Each is blended from [`Random::LEVEL_SEED`], as the game blends every level.
    ///
    /// # Errors
    ///
    /// The position of the first terrain in order with a square the game has no shape for,
    /// and the square.
    #[cfg(any(test, feature = "test-support"))]
    pub fn load_all(terrains: &[Terrain<'_>]) -> Result<Vec<Self>, (usize, NoShape)> {
        parallel::try_map(terrains, |_, terrain| {
            Self::load(terrain, &mut Random::new(Random::LEVEL_SEED))
        })
    }

    /// The map before blending: every square drawn with the plain ground of its height band,
    /// so two bands meet in steps.
    ///
    /// # Errors
    ///
    /// [`NoShape`] for a square whose corners lie in a way the game has no shape for.
    pub fn plain(terrain: &Terrain<'_>) -> Result<Self, NoShape> {
        let mut map = Self::blank(terrain.width(), terrain.height());
        let columns = terrain
            .points()
            .chunks_exact(usize::from(terrain.height()).max(1));
        for (x, column) in columns.enumerate() {
            for (z, point) in column.iter().copied().filter_map(MapPoint::new).enumerate() {
                map.at_mut(x, z).store(point);
            }
        }
        project::project(&mut map);
        shape::shape_squares(&mut map)?;
        ground::lay_plain(&mut map, terrain.band_floors());
        Ok(map)
    }

    /// Blends the ground where squares of neighbouring bands meet, as the original does.
    pub fn blend(&mut self, random: &mut Random) {
        blend::blend(self, random);
    }

    /// A map of zero records for a grid of `width` by `height` points.
    pub(crate) fn blank(width: u8, height: u8) -> Self {
        Self {
            width,
            height,
            records: vec![PointRecord::default(); Self::SIDE * Self::SIDE].into_boxed_slice(),
        }
    }

    /// The level's width in points.
    #[must_use]
    pub fn width(&self) -> u8 {
        self.width
    }

    /// The level's height in points.
    #[must_use]
    pub fn height(&self) -> u8 {
        self.height
    }

    /// The width and height in pixels of the plane the map is drawn on, which the original
    /// works out at its high resolution for a map of n points a side as 48 × (n − 1) and
    /// 24 × (n − 1) + 186. Every square of the map lies between 0 and these.
    #[must_use]
    pub fn screen_size(&self) -> (i16, i16) {
        project::extent(self.width, self.height)
    }

    /// The record of point (`x`, `z`). A point outside the level's grid has a record of zeros,
    /// whether or not the map array reaches it.
    #[must_use]
    pub fn record(&self, x: usize, z: usize) -> PointRecord {
        if x < Self::SIDE && z < Self::SIDE {
            *self.at(x, z)
        } else {
            PointRecord::default()
        }
    }

    /// Marks the points from (`x.0`, `z.0`) to (`x.1`, `z.1`), both ends included, with a
    /// part-o-matic's `mark`. A point outside the map array is passed over.
    pub fn mark_machine(&mut self, x: (i32, i32), z: (i32, i32), mark: u8) {
        let on_array = |value: i32| usize::try_from(value).ok().filter(|value| *value < Self::SIDE);
        for x in (x.0..=x.1).filter_map(on_array) {
            for z in (z.0..=z.1).filter_map(on_array) {
                self.at_mut(x, z).set_machine_mark(mark);
            }
        }
    }

    /// Gives square (`x`, `z`), the one whose corners run from point (`x`, `z`) to
    /// (`x` + 1, `z` + 1), no ground when `none` and its ground back otherwise, through
    /// [`GroundFlags::NO_TILE`](tt_formats::tiles::GroundFlags::NO_TILE) on its four pieces as the
    /// water loader sets and clears it. A square outside the map array is passed over.
    pub fn set_no_ground(&mut self, x: i32, z: i32, none: bool) {
        let on_array = |value: i32| usize::try_from(value).ok().filter(|value| *value < Self::SIDE);
        if let (Some(x), Some(z)) = (on_array(x), on_array(z)) {
            self.at_mut(x, z).set_no_tile(none);
        }
    }

    /// The x of every square, lowest first: a row of `width` points has `width − 1` squares.
    #[must_use]
    pub fn square_columns(&self) -> Range<usize> {
        0..usize::from(self.width).saturating_sub(1)
    }

    /// The z of every square, lowest first.
    #[must_use]
    pub fn square_rows(&self) -> Range<usize> {
        0..usize::from(self.height).saturating_sub(1)
    }

    pub(crate) fn at(&self, x: usize, z: usize) -> &PointRecord {
        &self.records[Self::index(x, z)]
    }

    pub(crate) fn at_mut(&mut self, x: usize, z: usize) -> &mut PointRecord {
        &mut self.records[Self::index(x, z)]
    }

    pub(crate) fn piece(&self, x: usize, z: usize, piece: Piece) -> PieceGround {
        self.at(x, z).piece(piece)
    }

    fn index(x: usize, z: usize) -> usize {
        debug_assert!(x < Self::SIDE && z < Self::SIDE);
        x * Self::SIDE + z
    }
}
