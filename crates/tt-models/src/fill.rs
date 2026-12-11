//! The rows a polygon covers, as the fills of `tanktics.exe` that do not clip walk them, the
//! part of each row a clipping rectangle leaves, and the plain fill.

mod texture;

#[cfg(test)]
mod tests;

pub(crate) use texture::{Source, textured};

use std::ops::Range;

use tt_formats::Fixed;
use tt_formats::model::Sides;

use crate::clip::Clip;
use crate::error::Error;
use crate::polygon::Vertex;
use crate::surface::Surface;

/// What the right-hand x of a polygon's first edge starts above its vertex: a half.
const RIGHT_START: i32 = Fixed::ONE.0 / 2;

/// What the right-hand x starts above its vertex on every later edge: one unit short of a half.
const RIGHT_RESTART: i32 = Fixed::ONE.0 / 2 - 1;

/// The top 16 bits of a 16.16 value as an unsigned number: a column, to the fills.
fn column(x: i32) -> u16 {
    let [high, low, _, _] = x.to_be_bytes();
    u16::from_be_bytes([high, low])
}

/// The step per row along an edge: `difference`, kept to 16 bits and made 16.16, divided by
/// the edge's rise and rounded towards zero.
pub(crate) fn slope(difference: i32, rise: i32) -> i32 {
    difference.wrapping_mul(Fixed::ONE.0).wrapping_div(rise)
}

/// Which way round the vertices a side of the polygon runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Way {
    /// In the order of the vertices: the left-hand side.
    Forwards,
    /// Against the order of the vertices: the right-hand side.
    Backwards,
}

impl Way {
    /// The vertex after `at` along this side, wrapping round.
    fn next(self, at: usize, count: usize) -> usize {
        match self {
            Self::Forwards => (at + 1) % count,
            Self::Backwards => (at + count - 1) % count,
        }
    }
}

/// One edge of a polygon, by the positions of its two vertices among the polygon's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Edge {
    pub(crate) from: usize,
    pub(crate) to: usize,
}

/// One side of a polygon as a fill follows it up the rows.
#[derive(Debug, Clone)]
struct Side {
    way: Way,
    edge: Edge,
    x: i32,
    step: i32,
}

impl Side {
    /// The side's first edge. Vertices on the start's row are passed over, and the edge runs
    /// from the last of them to the first vertex on another row.
    fn first(vertices: &[Vertex], start: usize, way: Way) -> Self {
        let mut side = Self {
            way,
            edge: Edge {
                from: start,
                to: start,
            },
            x: 0,
            step: 0,
        };
        loop {
            let next = way.next(side.edge.from, vertices.len());
            if vertices[next].y != vertices[start].y {
                side.edge.to = next;
                break;
            }
            side.edge.from = next;
        }
        side.set_out(vertices, RIGHT_START);
        side
    }

    /// Moves to the edge after the vertex this side has reached: from that vertex to the next
    /// one along the side on another row. The vertices passed over play no part.
    fn turn(&mut self, vertices: &[Vertex]) {
        let reached = self.edge.to;
        let mut next = reached;
        loop {
            next = self.way.next(next, vertices.len());
            if vertices[next].y != vertices[reached].y {
                break;
            }
        }
        self.edge = Edge {
            from: reached,
            to: next,
        };
        self.set_out(vertices, RIGHT_RESTART);
    }

    /// Starts x at the edge's first vertex, with `right` added on the right-hand side, and
    /// works out the step.
    fn set_out(&mut self, vertices: &[Vertex], right: i32) {
        let (from, to) = (vertices[self.edge.from], vertices[self.edge.to]);
        let lead = match self.way {
            Way::Forwards => 0,
            Way::Backwards => right,
        };
        self.x = i32::from(from.x).wrapping_mul(Fixed::ONE.0).wrapping_add(lead);
        self.step = slope(
            i32::from(to.x) - i32::from(from.x),
            i32::from(to.y) - i32::from(from.y),
        );
    }
}

/// One row of a polygon: the whole parts of the left-hand and the right-hand x, as the 16 bits
/// they are.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Run {
    /// The row, counted up from the bottom of the surface.
    pub(crate) y: i32,
    left: u16,
    right: u16,
}

/// The pixels of one row that a fill writes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Span {
    /// The row, counted up from the bottom of the surface.
    pub(crate) y: i32,
    /// How many pixels the row has before anything is cut from it.
    pub(crate) length: i32,
    /// How many of them are cut from its left-hand end.
    pub(crate) skip: usize,
    /// The columns written.
    pub(crate) columns: Range<usize>,
}

/// Which pixels of a polygon's rows a fill writes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Bounds {
    /// All of them. The whole parts of x are unsigned numbers, as the original's fills that do
    /// not clip read them, and a row covers the columns from the left-hand one to one short of
    /// the right-hand one.
    Whole,
    /// Those inside a rectangle and on the surface. The whole parts of x are signed numbers,
    /// as the original's fills that clip read them, so a row that starts left of column 0 is
    /// cut there.
    Cut(Clip),
}

impl Bounds {
    /// What a fill writes of `run` on a surface `width` columns wide, or `None` when that is
    /// nothing.
    pub(crate) fn span(self, run: Run, width: u16) -> Option<Span> {
        let (left, right, first, end) = match self {
            Self::Whole => {
                let (left, right) = (i32::from(run.left), i32::from(run.right));
                (left, right, left, right)
            }
            Self::Cut(clip) => {
                if !(i32::from(clip.y0)..=i32::from(clip.y1)).contains(&run.y) {
                    return None;
                }
                let (left, right) = (
                    i32::from(run.left.cast_signed()),
                    i32::from(run.right.cast_signed()),
                );
                let first = left.max(i32::from(clip.x0)).max(0);
                let end = right.min(i32::from(clip.x1) + 1).min(i32::from(width));
                (left, right, first, end)
            }
        };
        if first >= end {
            return None;
        }
        let column = |x: i32| usize::try_from(x).ok();
        Some(Span {
            y: run.y,
            length: right - left,
            skip: column(first - left)?,
            columns: column(first)?..column(end)?,
        })
    }

    /// Checks what [`Bounds::Whole`] cannot draw: a row that runs past the right-hand edge of
    /// `surface`.
    ///
    /// # Errors
    ///
    /// [`Error::OffSurface`] for the first such row.
    pub(crate) fn check(self, outline: &Outline<'_>, stop: Stop, surface: &Surface) -> Result<(), Error> {
        match self {
            Self::Whole => outline.check(stop, surface),
            Self::Cut(_) => Ok(()),
        }
    }
}

/// Which rows a fill stops before.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Stop {
    /// The row of the highest vertex is left out: the four-sided fills and the triangle fills
    /// that read a texture.
    BeforeTop,
    /// The row of the highest vertex is filled too: the triangle fills that read a colour.
    AfterTop,
}

/// A polygon and the vertices the original picks out of it.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Outline<'a> {
    vertices: &'a [Vertex],
    start: usize,
    top: i16,
}

impl<'a> Outline<'a> {
    /// The outline of a polygon: its first vertex on the lowest row is where a fill starts.
    ///
    /// # Errors
    ///
    /// [`Error::Level`] when every vertex is on one row, which the original never returns
    /// from.
    pub(crate) fn new(vertices: &'a [Vertex]) -> Result<Self, Error> {
        let rows = || vertices.iter().map(|vertex| vertex.y);
        let (bottom, top) = (rows().min().unwrap_or_default(), rows().max().unwrap_or_default());
        if bottom == top {
            return Err(Error::Level(bottom));
        }
        let start = rows().position(|y| y == bottom).unwrap_or_default();
        Ok(Self { vertices, start, top })
    }

    /// The vertices.
    pub(crate) fn vertices(&self) -> &'a [Vertex] {
        self.vertices
    }

    /// The position of the vertex a fill starts from.
    pub(crate) fn start(&self) -> usize {
        self.start
    }

    /// The rows of the polygon from the bottom up.
    pub(crate) fn walk(&self, stop: Stop) -> Walk<'a> {
        let top = i32::from(self.top);
        Walk {
            vertices: self.vertices,
            left: Side::first(self.vertices, self.start, Way::Forwards),
            right: Side::first(self.vertices, self.start, Way::Backwards),
            y: i32::from(self.vertices[self.start].y),
            end: match stop {
                Stop::BeforeTop => top,
                Stop::AfterTop => top + 1,
            },
        }
    }

    /// Checks that no row of the polygon runs past the right-hand edge of `surface` when its
    /// columns are read as unsigned numbers.
    ///
    /// # Errors
    ///
    /// [`Error::OffSurface`] for the first row that does.
    fn check(&self, stop: Stop, surface: &Surface) -> Result<(), Error> {
        let mut walk = self.walk(stop);
        loop {
            let run = walk.run();
            if run.left < run.right && run.right > surface.width() {
                return Err(Error::OffSurface {
                    row: i16::try_from(run.y).unwrap_or(self.top),
                    end: run.right,
                    width: surface.width(),
                });
            }
            if !walk.advance() {
                return Ok(());
            }
        }
    }
}

/// A fill's progress up the rows of a polygon, with its two sides.
///
/// The left-hand side runs through the vertices after the start and the right-hand side through
/// those before it. Nothing checks that the polygon is convex or which way round it runs: a
/// side that reaches a vertex whose next edge runs downwards follows that edge's slope upwards
/// and never moves on.
#[derive(Debug, Clone)]
pub(crate) struct Walk<'a> {
    vertices: &'a [Vertex],
    left: Side,
    right: Side,
    y: i32,
    end: i32,
}

impl Walk<'_> {
    /// The run of pixels on the current row.
    pub(crate) fn run(&self) -> Run {
        Run {
            y: self.y,
            left: column(self.left.x),
            right: column(self.right.x),
        }
    }

    /// The edge the left-hand side is on.
    pub(crate) fn left(&self) -> Edge {
        self.left.edge
    }

    /// The edge the right-hand side is on.
    pub(crate) fn right(&self) -> Edge {
        self.right.edge
    }

    /// Moves up one row: both sides take their step, and a side that has reached the vertex it
    /// was heading for moves to its next edge, the right-hand side first. Returns `false` when
    /// the fill has stopped.
    pub(crate) fn advance(&mut self) -> bool {
        self.left.x = self.left.x.wrapping_add(self.left.step);
        self.right.x = self.right.x.wrapping_add(self.right.step);
        self.y += 1;
        if self.y == self.end {
            return false;
        }
        for side in [&mut self.right, &mut self.left] {
            if self.y == i32::from(self.vertices[side.edge.to].y) {
                side.turn(self.vertices);
            }
        }
        true
    }
}

/// The rows of the plain fill, for four vertices or for three, which the
/// see-through fills that read a colour share: `paint` is given the row, the first column and
/// the pixels of each row to write. A triangle's top row is filled and a four-sided polygon's
/// is left out.
///
/// # Errors
///
/// [`Error::OffSurface`] when a row runs past the surface, with nothing drawn.
pub(crate) fn plain(
    surface: &mut Surface,
    outline: &Outline<'_>,
    sides: Sides,
    bounds: Bounds,
    mut paint: impl FnMut(i32, usize, &mut [u8]),
) -> Result<(), Error> {
    let stop = match sides {
        Sides::Three => Stop::AfterTop,
        Sides::Four => Stop::BeforeTop,
    };
    bounds.check(outline, stop, surface)?;
    let mut walk = outline.walk(stop);
    loop {
        if let Some(span) = bounds.span(walk.run(), surface.width()) {
            let first = span.columns.start;
            if let Some(pixels) = surface.row_mut(span.y).get_mut(span.columns) {
                paint(span.y, first, pixels);
            }
        }
        if !walk.advance() {
            return Ok(());
        }
    }
}
