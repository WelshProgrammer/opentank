//! The grid objects that can be hit are filed in, and the marks on the map points under an
//! object filed by its points.

use tt_formats::Fixed;

use crate::object::ObjectNumber;

/// The cells an object is filed under.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub struct Span {
    /// The least cell along x.
    pub x0: u16,
    /// The greatest cell along x.
    pub x1: u16,
    /// The least cell along z.
    pub z0: u16,
    /// The greatest cell along z.
    pub z1: u16,
}

impl Span {
    /// The span of an object that is not filed.
    pub const NONE: Self = Self {
        x0: Grid::NO_CELL,
        x1: Grid::NO_CELL,
        z0: Grid::NO_CELL,
        z1: Grid::NO_CELL,
    };

    /// The cells from least to greatest along x and along z, as a look reads them: each
    /// taken as a signed 16-bit number and held to the grid.
    fn held(self) -> (std::ops::RangeInclusive<usize>, std::ops::RangeInclusive<usize>) {
        let held = |word: u16| usize::try_from(word.cast_signed()).map_or(0, |cell| cell.min(Grid::SIDE - 1));
        (held(self.x0)..=held(self.x1), held(self.z0)..=held(self.z1))
    }
}

impl Default for Span {
    fn default() -> Self {
        Self::NONE
    }
}

/// The map points an object filed by its points covers: the least and the greatest along x
/// and along z.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
struct Points {
    x: (i32, i32),
    z: (i32, i32),
}

impl Points {
    /// The points on the map among these. None when the least x or z is negative or the
    /// greatest x is below the least, as the original marks nothing then.
    fn on_map(self) -> impl Iterator<Item = usize> {
        let side = 0..i32::try_from(Grid::POINTS).unwrap_or(i32::MAX);
        let valid = self.x.0 >= 0 && self.z.0 >= 0 && self.x.1 >= self.x.0;
        let across = (self.x.0..=self.x.1).filter(move |_| valid);
        across
            .flat_map(move |x| (self.z.0..=self.z.1).map(move |z| (x, z)))
            .filter(move |(x, z)| side.contains(x) && side.contains(z))
            .filter_map(|(x, z)| {
                Some(Grid::point_index(
                    usize::try_from(x).ok()?,
                    usize::try_from(z).ok()?,
                ))
            })
    }
}

/// The grid: 64 cells a side, each 2 map points a side, each with a list of the objects
/// filed there, the last filed first. With it go the marks on the map points under the
/// objects that are filed by their points.
#[derive(Debug, Clone, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub struct Grid {
    cells: Vec<Vec<ObjectNumber>>,
    spans: Vec<Span>,
    marked: Vec<bool>,
    points: Vec<Option<Points>>,
}

impl Default for Grid {
    fn default() -> Self {
        Self {
            cells: vec![Vec::new(); Self::SIDE * Self::SIDE],
            spans: Vec::new(),
            marked: vec![false; Self::POINTS * Self::POINTS],
            points: Vec::new(),
        }
    }
}

impl Grid {
    /// Cells along each side.
    pub const SIDE: usize = 64;

    /// Map points along each side of the table of point records.
    pub const POINTS: usize = 128;

    /// The cell number that stands for none.
    pub const NO_CELL: u16 = 65_535;

    /// How many values a cell number can take: it is kept as its low 16 bits.
    const WORDS: i32 = 65_536;

    /// Map points along a cell's side.
    const CELL: i32 = 2;

    /// The most cells an object's box may cover along one axis and still be filed.
    const MOST: i32 = 2;

    /// The entry of cell (`x`, `z`) in the list of cells, which runs along x within each z.
    fn cell_index(x: usize, z: usize) -> usize {
        z * Self::SIDE + x
    }

    /// The entry of map point (`x`, `z`) in the marks, which run along z within each x.
    fn point_index(x: usize, z: usize) -> usize {
        x * Self::POINTS + z
    }

    /// The cell a coordinate is in: its whole map points halved, each cut toward 0.
    #[must_use]
    pub fn cell(at: i32) -> i32 {
        at / Fixed::ONE.0 / Self::CELL
    }

    /// The cells `object` is filed under.
    #[must_use]
    pub fn span(&self, object: ObjectNumber) -> Span {
        self.spans.get(object.index()).copied().unwrap_or_default()
    }

    /// The objects filed in cell (`x`, `z`), the last filed first.
    #[must_use]
    pub fn cell_at(&self, x: usize, z: usize) -> &[ObjectNumber] {
        &self.cells[Self::cell_index(x, z)]
    }

    /// Files `object` under the cells its box covers, from the cell of `least` to the cell of
    /// `greatest`, each the box's x and z in world terms. A box that covers 3 cells or more
    /// along either axis is not filed, and its span stays as it was. A cell off the grid is
    /// passed over.
    pub fn file(&mut self, object: ObjectNumber, least: (i32, i32), greatest: (i32, i32)) {
        let (x0, x1) = (Self::cell(least.0), Self::cell(greatest.0));
        let (z0, z1) = (Self::cell(least.1), Self::cell(greatest.1));
        if x1 - x0 >= Self::MOST || z1 - z0 >= Self::MOST {
            return;
        }
        let word = |cell: i32| u16::try_from(cell.rem_euclid(Self::WORDS)).unwrap_or(Self::NO_CELL);
        if self.spans.len() <= object.index() {
            self.spans.resize(object.index() + 1, Span::NONE);
        }
        self.spans[object.index()] = Span {
            x0: word(x0),
            x1: word(x1),
            z0: word(z0),
            z1: word(z1),
        };
        for (x, z) in (z0..=z1).flat_map(|z| (x0..=x1).map(move |x| (x, z))) {
            if let (Ok(x), Ok(z)) = (usize::try_from(x), usize::try_from(z))
                && x < Self::SIDE
                && z < Self::SIDE
            {
                self.cells[Self::cell_index(x, z)].insert(0, object);
            }
        }
    }

    /// Files `object` by the map points its box covers, for an object that is
    /// [`HitBits::BY_POINT`](crate::HitBits::BY_POINT) without
    /// [`HitBits::FILED`](crate::HitBits::FILED). The points run from that of `least` to that
    /// of `greatest`, rounded towards 0, with no limit on the box's size. Every one is marked,
    /// unless the least x or z is negative or the greatest x is below the least. A point off
    /// the 128 by 128 table is passed over.
    pub fn file_by_point(&mut self, object: ObjectNumber, least: (i32, i32), greatest: (i32, i32)) {
        let points = Points {
            x: (least.0 / Fixed::ONE.0, greatest.0 / Fixed::ONE.0),
            z: (least.1 / Fixed::ONE.0, greatest.1 / Fixed::ONE.0),
        };
        if self.points.len() <= object.index() {
            self.points.resize(object.index() + 1, None);
        }
        self.points[object.index()] = Some(points);
        for point in points.on_map() {
            self.marked[point] = true;
        }
    }

    /// The map points an object filed by its points covers: the least and the greatest x, and
    /// the least and the greatest z.
    #[must_use]
    pub fn points_of(&self, object: ObjectNumber) -> Option<((i32, i32), (i32, i32))> {
        let points = self.points.get(object.index()).copied().flatten()?;
        Some((points.x, points.z))
    }

    /// Whether map point (`x`, `z`) is marked as under an object filed by its points. The
    /// marks are shared: taking one such object out clears the marks of another that
    /// covers the same points.
    #[must_use]
    pub fn is_marked(&self, x: usize, z: usize) -> bool {
        x < Self::POINTS && z < Self::POINTS && self.marked[Self::point_index(x, z)]
    }

    /// Takes `object` out of every cell it is filed in, leaving it with [`Span::NONE`]. The
    /// marks of an object filed by its points are cleared.
    pub fn take_out(&mut self, object: ObjectNumber) {
        if let Some(points) = self.points.get_mut(object.index()).and_then(Option::take) {
            for point in points.on_map() {
                self.marked[point] = false;
            }
        }
        let Some(span) = self.spans.get_mut(object.index()) else {
            return;
        };
        if *span == Span::NONE {
            return;
        }
        let (across, along) = span.held();
        *span = Span::NONE;
        for (x, z) in along.flat_map(|z| across.clone().map(move |x| (x, z))) {
            self.cells[Self::cell_index(x, z)].retain(|filed| *filed != object);
        }
    }

    /// The objects a look from `object` comes across, in order: the cells of its span held to
    /// the grid, x by x and z by z within each, and each cell's list from the last filed. An
    /// object filed in two of the cells comes up twice.
    pub fn candidates(&self, object: ObjectNumber) -> impl Iterator<Item = ObjectNumber> + '_ {
        let (across, along) = self.span(object).held();
        across
            .flat_map(move |x| along.clone().map(move |z| (x, z)))
            .flat_map(|(x, z)| self.cell_at(x, z).iter().copied())
    }
}
