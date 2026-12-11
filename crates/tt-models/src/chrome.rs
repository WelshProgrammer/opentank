//! The chrome look of a re-textured face: texture coordinates from the way a vertex's normal
//! faces in the world.

#[cfg(test)]
mod tests;

use tt_formats::Fixed;
use tt_formats::model::Face;
use tt_formats::trig::TrigTable;
use tt_maths::{Matrix, TurnUnits as _, arccosine, cosine_heading, factor, rounded};

use crate::polygon::Texel;

/// What the original adds to the first shade row for a polygon that takes no light, a
/// re-textured one among them.
pub(crate) const SHADE_ROWS_ON: u8 = 24;

/// The bits a normal loses before it is turned.
const NORMAL_SHIFT: u32 = 7;

/// What an angle is multiplied by before its float.
const ANGLE_SCALE: i32 = 5_760;

/// The floats that scale the heading into a column and the tilt into a row.
const ACROSS: f32 = 0.710_998_54;
const DOWN: f32 = 1.421_997_1;

/// The column a heading of 0 has.
const FIRST_COLUMN: i32 = 96;

/// What a re-textured (chrome) instance is drawn with.
#[derive(Debug, Clone, Copy)]
pub struct Chrome<'a> {
    /// The model's table of normals, three 16-bit values for each vertex.
    pub normals: &'a [[i16; 3]],
    /// How many faces the re-texturing covers, counted from the end of the face list.
    pub faces: u16,
    /// The page the faces are drawn from, among the pages the painter is given: page 2 of
    /// the shared set.
    pub page: u16,
    /// The trig tables.
    pub trig: &'a TrigTable,
}

/// The texture coordinates the original gives a corner whose vertex has `normal`, on an
/// instance placed by `matrix`.
///
/// The normal over 128 is turned by the matrix's turning entries over 256, each rounded down,
/// with no translation. The column comes from the turned normal's heading and the row from its
/// tilt from straight up: heading × 5,760 × 0.71099854 / 65,536 + 96 and tilt × 5,760 ×
/// 1.4219971 / 65,536, each kept to 8 bits.
#[must_use]
pub fn chrome_texel(normal: [i16; 3], matrix: &Matrix, trig: &TrigTable) -> Texel {
    let short = normal.map(|axis| i32::from(axis) >> NORMAL_SHIFT);
    let [across, up, ahead] = matrix.rows().map(|[first, second, third, _]| {
        factor(first)
            .wrapping_mul(short[0])
            .wrapping_add(factor(second).wrapping_mul(short[1]))
            .wrapping_add(factor(third).wrapping_mul(short[2]))
    });
    let held = up.clamp(-Fixed::ONE.0, Fixed::ONE.0);
    let entry = arccosine(held.unsigned_abs(), trig);
    let tilt = if held >= 0 { entry } else { i32::HALF_TURN - entry };
    let square = |value: i32| {
        let square = rounded(f64::from(value) * f64::from(value) / f64::from(Fixed::ONE.0));
        (if value < 0 { square.wrapping_neg() } else { square }, square)
    };
    let ((signed_ahead, ahead), (signed_across, across)) = (square(ahead), square(across));
    let length = ahead.wrapping_add(across);
    let heading = i32::from(cosine_heading(signed_ahead, signed_across, length, trig)) & i32::ANGLE_MASK;
    let scaled = |angle: i32, by: f32| rounded(f64::from(angle * ANGLE_SCALE) * f64::from(by)) >> 16;
    let [column, ..] = (scaled(heading, ACROSS) + FIRST_COLUMN).to_le_bytes();
    let [row, ..] = scaled(tilt & i32::ANGLE_MASK, DOWN).to_le_bytes();
    Texel { u: column, v: row }
}

/// The coordinates of the vertices of one drawing, each worked out the first time a
/// re-textured face meets its vertex, as the original's cache holds them.
pub(crate) struct Cache<'a> {
    chrome: Chrome<'a>,
    matrix: Matrix,
    texels: Vec<Option<Texel>>,
    left: i32,
}

impl<'a> Cache<'a> {
    pub(crate) fn new(chrome: Chrome<'a>, matrix: Matrix) -> Self {
        Self {
            chrome,
            matrix,
            texels: vec![None; chrome.normals.len()],
            left: i32::from(chrome.faces),
        }
    }

    /// Counts one face of the list and says whether it is re-textured: the first
    /// [`Chrome::faces`] faces counted are.
    pub(crate) fn covers_next(&mut self) -> bool {
        self.left = self.left.saturating_sub(1);
        self.left >= 0
    }

    /// The page and the coordinates of `face`'s corners. A vertex past the table has the
    /// coordinates of a normal of zeros.
    pub(crate) fn paint(&mut self, face: &Face) -> (u16, [Texel; Face::MAX_CORNERS]) {
        let mut texels = [Texel::default(); Face::MAX_CORNERS];
        for (texel, corner) in texels.iter_mut().zip(face.corners()).rev() {
            let vertex = usize::from(corner.vertex);
            let normal = self.chrome.normals.get(vertex).copied().unwrap_or_default();
            let (matrix, trig) = (&self.matrix, self.chrome.trig);
            *texel = match self.texels.get_mut(vertex) {
                Some(cached) => *cached.get_or_insert_with(|| chrome_texel(normal, matrix, trig)),
                None => chrome_texel(normal, matrix, trig),
            };
        }
        (self.chrome.page, texels)
    }
}
