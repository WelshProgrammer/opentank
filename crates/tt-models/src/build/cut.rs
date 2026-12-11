//! The cut at a height for an object standing in a liquid: the part of each face at or above
//! the height is drawn, as triangles fanned from one corner.

#[cfg(test)]
mod tests;

use tt_formats::Fixed;
use tt_formats::model::{Face, Point, Sides};
use tt_maths::{Matrix, factor};

use super::{Placed, TRIANGLE_KEY_UNIT};
use crate::polygon::{Paint, Polygon, Texel, Vertex};

/// The most triangles one face is cut into.
pub(super) const MOST_PIECES: usize = 3;

/// A corner of a piece: where it is on the surface, and its place on the face's page.
#[derive(Clone, Copy)]
struct Shown {
    placed: Placed,
    texel: Texel,
}

/// A matrix as the cut uses it: the turning entries divided by 256, rounding down, and the
/// translation as it stands.
struct Shifted {
    turn: [[i32; 3]; 3],
    translation: [i32; 3],
}

impl Shifted {
    fn new(matrix: &Matrix) -> Self {
        let rows = matrix.rows();
        Self {
            turn: rows.map(|[x, y, z, _]| [factor(x), factor(y), factor(z)]),
            translation: rows.map(|row| row[Matrix::TRANSLATION]),
        }
    }

    /// Row `row` times `point` plus the translation, kept to 32 bits.
    fn row(&self, row: usize, point: [i32; 3]) -> i32 {
        self.turn[row]
            .into_iter()
            .zip(point)
            .fold(self.translation[row], |sum, (entry, part)| {
                sum.wrapping_add(entry.wrapping_mul(part))
            })
    }
}

/// The low 16 bits of a value, as a signed number.
#[expect(clippy::cast_possible_truncation, reason = "the routines keep 16 bits")]
fn low(value: i32) -> i16 {
    value as i16
}

/// The whole-number square root the original gives, 0 for a sum that has gone below 0.
fn root(sum: i32) -> i32 {
    i32::try_from(u32::try_from(sum).unwrap_or(0).isqrt()).unwrap_or(0)
}

fn squares(vector: [i16; 3]) -> i32 {
    vector.into_iter().fold(0_i32, |sum, part| {
        sum.wrapping_add(i32::from(part) * i32::from(part))
    })
}

/// A model cut at a height.
pub(super) struct Cut {
    instance: Shifted,
    view: Shifted,
    height: i32,
    /// The height divided by 256 toward 0, kept to 16 bits.
    coarse: i16,
}

impl Cut {
    pub(super) fn new(view: &Matrix, instance: &Matrix, height: Fixed) -> Self {
        Self {
            instance: Shifted::new(instance),
            view: Shifted::new(view),
            height: height.0,
            coarse: low(height.0 / 256),
        }
    }

    /// Whether a vertex of the model is below the height: its world height to 16 fractional
    /// bits, kept to 32 bits, is less.
    fn below(&self, point: Point) -> bool {
        self.instance.row(1, [point.x, point.y, point.z].map(i32::from)) < self.height
    }

    /// A vertex in world space with 8 fractional bits, each part kept to 16 bits.
    fn world(&self, point: Point) -> [i16; 3] {
        let point = [point.x, point.y, point.z].map(i32::from);
        [0, 1, 2].map(|row| low(self.instance.row(row, point) >> 8))
    }

    /// Whether the cut works out a corner in place of `point` in the rows of the table that
    /// test it: its world height to 8 fractional bits is less than the height to as many.
    fn replaced(&self, point: Point) -> bool {
        self.world(point)[1] < self.coarse
    }

    /// The corner on the surface where the edge from `a` to `b` reaches the height.
    ///
    /// It lies as far along the edge in x and z as the height lies in y, each share divided
    /// toward 0 in 16 bits, and at `a` when the edge is level. Its texture coordinates go the
    /// same share of the way from `a`'s to `b`'s, measured by whole square roots of squared
    /// lengths: `b`'s for an edge of no length, and `a`'s when the edge's root is 0.
    fn crossing(&self, a: (Point, Texel), b: (Point, Texel)) -> Shown {
        let (from, to) = (self.world(a.0), self.world(b.0));
        let edge = [0, 1, 2].map(|axis| to[axis].wrapping_sub(from[axis]));
        let rise = self.coarse.wrapping_sub(from[1]);
        let share = |along: i16| match edge[1] {
            0 => 0,
            whole => low(i32::from(rise) * i32::from(along) / i32::from(whole)),
        };
        let moved = [share(edge[0]), rise, share(edge[2])];
        let corner = [0, 1, 2].map(|axis| i32::from(from[axis].wrapping_add(moved[axis])));
        let (whole, part) = (root(squares(edge)), root(squares(moved)));
        let between = |from: u8, to: u8| match (squares(edge), whole) {
            (0, _) => to,
            (_, 0) => from,
            _ => {
                let gone = part.wrapping_mul(i32::from(to) - i32::from(from)) / whole;
                let [.., kept] = gone.wrapping_add(i32::from(from)).to_be_bytes();
                kept
            }
        };
        let [x, y, depth] = [0, 1, 2].map(|row| low(self.view.row(row, corner) >> 16));
        Shown {
            placed: Placed {
                vertex: Vertex { x, y },
                x: i32::from(x) << 16,
                y: i32::from(y) << 16,
                depth: i32::from(depth) << 16,
            },
            texel: Texel {
                u: between(a.1.u, b.1.u),
                v: between(a.1.v, b.1.v),
            },
        }
    }

    /// What `whole`, the polygon of `face`, becomes on the list: itself when no corner is below
    /// the height, nothing when every corner is, and otherwise up to three triangles copied
    /// from it. A piece whose corners share a row of the surface is dropped.
    ///
    /// A four-cornered face whose two corners above the height are opposite gives nothing,
    /// where the original takes a corner number from the face's first texture coordinates.
    ///
    /// A corner that stays has the face's own texture coordinates, which differ from the
    /// polygon's on a re-textured face. The exception is the triangle with two corners below,
    /// which is changed in place and keeps the polygon's.
    pub(super) fn pieces(
        &self,
        whole: Polygon,
        face: &Face,
        vertices: &[Point],
        placed: &[Placed],
    ) -> [Option<Polygon>; MOST_PIECES] {
        let corners = face.corners();
        let count = corners.len();
        let end = |corner: usize| {
            let corner = corners[corner % count];
            let texel = Texel {
                u: corner.u,
                v: corner.v,
            };
            (vertices[usize::from(corner.vertex)], texel)
        };
        let as_is = |corner: usize| Shown {
            placed: placed[usize::from(corners[corner % count].vertex)],
            texel: end(corner).1,
        };
        let cut = |from: usize, to: usize| self.crossing(end(from), end(to));
        let kept = |from: usize, to: usize| {
            if self.replaced(end(to).0) {
                cut(from, to)
            } else {
                as_is(to)
            }
        };
        let below = |corner: usize| self.below(end(corner).0);
        let first = |wanted: bool| (0..count).find(|corner| below(*corner) == wanted);
        let under = (0..count).filter(|corner| below(*corner)).count();
        let pivot = match (face.sides(), under) {
            (_, 0) => return [Some(whole), None, None],
            (_, 1) => first(true),
            (Sides::Three, 2) | (Sides::Four, 3) => first(false),
            (Sides::Four, 2) => (0..count).find(|corner| !below(*corner) && !below(corner + 1)),
            _ => None,
        };
        let Some(pivot) = pivot else {
            return [None; MOST_PIECES];
        };
        let next = pivot + 1;
        let triangles: [Option<[Shown; 3]>; MOST_PIECES] = match (face.sides(), under) {
            (Sides::Three, 2) => {
                let held = |slot: usize| Shown {
                    texel: match whole.paint {
                        Paint::Texture { texels, .. } => texels[slot],
                        Paint::Colour(_) => end(slot).1,
                    },
                    ..as_is(slot)
                };
                let slot = |slot: usize| {
                    if slot != pivot && self.replaced(end(slot).0) {
                        cut(pivot, slot)
                    } else {
                        held(slot)
                    }
                };
                [Some([slot(0), slot(1), slot(2)]), None, None]
            }
            (Sides::Three, 1) => [
                Some([as_is(next), cut(next + 1, pivot), cut(next, pivot)]),
                Some([as_is(next), as_is(next + 1), cut(next + 1, pivot)]),
                None,
            ],
            (Sides::Four, 1) => [
                Some([as_is(next), as_is(next + 1), as_is(next + 2)]),
                Some([as_is(next), cut(next + 2, pivot), cut(next, pivot)]),
                Some([as_is(next), as_is(next + 2), cut(next + 2, pivot)]),
            ],
            (Sides::Four, 2) => [
                Some([as_is(pivot), cut(next, next + 1), cut(pivot, pivot + 3)]),
                Some([as_is(pivot), as_is(next), cut(next, next + 1)]),
                None,
            ],
            _ => [
                Some([as_is(pivot), kept(pivot, next), kept(pivot, pivot + 3)]),
                None,
                None,
            ],
        };
        triangles.map(|triangle| triangle.and_then(|corners| piece(&whole, corners)))
    }
}

/// A copy of `whole` with the three `corners`, or `None` when they share a row. Its key is
/// the sum of their depths over 196,608, toward 0.
fn piece(whole: &Polygon, corners: [Shown; 3]) -> Option<Polygon> {
    let [a, b, c] = corners.map(|corner| corner.placed.vertex);
    if a.y == b.y && b.y == c.y {
        return None;
    }
    let depths = corners
        .iter()
        .fold(0_i32, |sum, corner| sum.wrapping_add(corner.placed.depth));
    let mut vertices = [Vertex::default(); Face::MAX_CORNERS];
    let mut texels = [Texel::default(); Face::MAX_CORNERS];
    for (slot, corner) in corners.into_iter().enumerate() {
        (vertices[slot], texels[slot]) = (corner.placed.vertex, corner.texel);
    }
    Some(Polygon {
        key: depths / TRIANGLE_KEY_UNIT,
        sides: Sides::Three,
        vertices,
        paint: match whole.paint {
            Paint::Colour(colour) => Paint::Colour(colour),
            Paint::Texture { page, .. } => Paint::Texture { page, texels },
        },
        ..*whole
    })
}
