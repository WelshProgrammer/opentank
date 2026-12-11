//! The strip of a bolt: each stretch is two thin see-through wedges, which go onto
//! [`ListNumber::Sorted`](tt_models::ListNumber::Sorted) as triangles.

#[cfg(test)]
mod tests;

use tt_formats::Fixed;
use tt_formats::model::FaceFlags;
use tt_map::{Map, ScreenPoint};
use tt_models::{Clip, Polygon, PolygonList, Scene};
use tt_world::shot::Stretch;

use crate::flat;

/// Half the width of a wedge's wide end, along x and along z: a tenth of a map point.
const HALF_WIDTH: i32 = 6_553;

/// The colours of the two wedges of a stretch.
const COLOURS: [u8; 2] = [108, 27];

/// The shade row of a triangle.
const SHADE_ROW: u8 = 24;

/// The flags of a triangle: the see-through colour fill through light table 3, the drawing
/// value of a glow (24,584).
const FLAGS: FaceFlags = FaceFlags::BLENDED.with_table_b(3);

/// What the triangles of a frame are placed with.
pub(crate) struct Placing<'a> {
    pub(crate) scene: &'a Scene,
    pub(crate) map: &'a Map,
    pub(crate) view: ScreenPoint,
    pub(crate) clip: Clip,
}

/// The eight triangles of the strip along the three points of `stretch`, each with its
/// colour, in the order they go on.
///
/// The strip runs from the first point to the second, then from the second to the third. A
/// wedge has its point at one end of a stretch and is wide at the other, with two corners
/// [`HALF_WIDTH`] either side of that end in both x and z. It is two triangles, one wound each
/// way. In the last stretch the colour 108 wedge is wide at its far end and the colour 27
/// wedge at its near end; the stretch before it has them the other way round.
pub(crate) fn triangles(stretch: &Stretch) -> impl Iterator<Item = ([[i32; 3]; 3], u8)> {
    let Stretch(points) = *stretch;
    let wide = |[x, y, z]: [i32; 3], by: i32| [x.wrapping_add(by), y, z.wrapping_add(by)];
    (0..points.len() - 1).flat_map(move |from| {
        let (a, b) = (points[from], points[from + 1]);
        let (a_plus, a_minus) = (wide(a, HALF_WIDTH), wide(a, -HALF_WIDTH));
        let (b_plus, b_minus) = (wide(b, HALF_WIDTH), wide(b, -HALF_WIDTH));
        let [first, second] = COLOURS;
        if (points.len() - from) % 2 == 0 {
            [
                ([b_plus, b_minus, a], first),
                ([a, b_minus, b_plus], first),
                ([a_plus, a_minus, b], second),
                ([b, a_plus, a_minus], second),
            ]
        } else {
            [
                ([a_plus, a_minus, b], first),
                ([b, a_minus, a_plus], first),
                ([a, b_minus, b_plus], second),
                ([b_plus, b_minus, a], second),
            ]
        }
    })
}

/// The triangle that goes on [`ListNumber::Sorted`](tt_models::ListNumber::Sorted) for three
/// world positions, or `None` when it lies wholly outside the clipping rectangle.
///
/// Each corner is put where a flat picture's middle is put. The key is the depth of the mean
/// of the three positions, each sum divided by 3 toward 0. The triangle has [`SHADE_ROW`] and
/// [`FLAGS`].
pub(crate) fn triangle(placing: &Placing<'_>, corners: [[i32; 3]; 3], colour: u8) -> Option<Polygon> {
    let on_surface = corners.map(|corner| flat::middle(corner.map(Fixed), placing.map, placing.view));
    let (columns, rows) = (on_surface.map(|at| at.x), on_surface.map(|at| at.y));
    let outside = |values: [i16; 3], low: i16, high: i16| {
        values.into_iter().all(|value| value > high) || values.into_iter().all(|value| value < low)
    };
    let Clip { x0, y0, x1, y1 } = placing.clip;
    if outside(columns, x0, x1) || outside(rows, y0, y1) {
        return None;
    }
    let mean = [0, 1, 2].map(|axis| {
        corners
            .iter()
            .fold(0_i32, |sum, corner| sum.wrapping_add(corner[axis]))
            / 3
    });
    Some(Polygon::coloured(
        placing.scene.point_key(mean),
        SHADE_ROW,
        FLAGS,
        colour,
        on_surface,
    ))
}

/// Puts the strips of `bolts` onto `list` and says how many triangles went on. A triangle
/// that a full list has no room for is dropped with the rest of its strip.
pub(crate) fn add(list: &mut PolygonList, placing: &Placing<'_>, bolts: &[Stretch]) -> usize {
    let mut added = 0;
    for stretch in bolts {
        for (corners, colour) in triangles(stretch) {
            let Some(polygon) = triangle(placing, corners, colour) else {
                continue;
            };
            if !list.push(polygon) {
                break;
            }
            added += 1;
        }
    }
    added
}
