//! Synthetic inputs for the tests: made up in code, none of it game data.

use tt_formats::model::{Face, FaceFlags, Model, ModelSet, Sides};
use tt_formats::shade::{LIGHT_TABLES, SHADE_LEVELS, SHADE_TABLES};
use tt_formats::testutil::{TestFace, TestModel, model_item};
use tt_formats::{Fixed, Parse};
use tt_maths::Matrix;

use crate::build::Scene;
use crate::depth::Depth;
use crate::light::Light;
use crate::polygon::{Paint, Polygon, Vertex};

/// Bytes in a shade table.
const SHADE_TABLE_BYTES: usize = SHADE_LEVELS * 256;

/// Bytes in a light table.
const LIGHT_TABLE_BYTES: usize = 256 * 256;

/// A scale that puts one unit of a model on one pixel, and one unit of z on 65,536 of depth.
const PIXEL: i32 = 256 * Fixed::ONE.0;

/// Seven shade table items in which row `r` of the whole array turns colour `c` into
/// `r + c`, cut to a byte.
pub(crate) fn shade_items() -> Vec<Vec<u8>> {
    (0..SHADE_TABLES)
        .map(|table| {
            (0..SHADE_TABLE_BYTES)
                .map(|at| (table * SHADE_LEVELS + at / 256 + at % 256).to_le_bytes()[0])
                .collect()
        })
        .collect()
}

/// Four light table items in which table `n`, counted from 1 as a polygon's flags count it,
/// gives `7 × n + 3 × row + 5 × column`, cut to a byte.
pub(crate) fn light_items() -> Vec<Vec<u8>> {
    (1..=LIGHT_TABLES)
        .map(|table| {
            (0..LIGHT_TABLE_BYTES)
                .map(|at| (7 * table + 3 * (at / 256) + 5 * (at % 256)).to_le_bytes()[0])
                .collect()
        })
        .collect()
}

/// A scene whose view puts model x and y on the surface as they are, with a light that shines
/// along −z and adds one level for each `levels` on a full-length normal that faces it.
pub(crate) fn scene(levels: i32) -> Scene {
    Scene {
        view: Matrix::new([[PIXEL, 0, 0, 0], [0, PIXEL, 0, 0], [0, 0, PIXEL, 0]]),
        light: Light::new([0, 0, -2_049 * levels]),
        ambient: 0,
    }
}

/// A model with these vertices and faces that keeps every flag.
pub(crate) fn model(vertices: &[[i16; 3]], faces: Vec<TestFace>) -> Model {
    let item = model_item(&[TestModel {
        flag_mask: u16::MAX,
        vertices: vertices.to_vec(),
        faces,
    }]);
    let set = ModelSet::parse(&item).expect("the test model parses");
    set.models()[0].clone()
}

/// A face of colour 9 with no texture and a normal along z.
pub(crate) fn flat(normal_z: i16, vertices: &[u16]) -> TestFace {
    TestFace {
        colour: 9,
        flags: 0,
        page: 0,
        normal: [0, 0, normal_z],
        corners: vertices.iter().map(|vertex| (*vertex, 0, 0)).collect(),
    }
}

/// A polygon of `colour` with no flags and these vertices, three or four of them.
pub(crate) fn polygon(vertices: &[(i16, i16)], colour: u8) -> Polygon {
    let mut corners = [Vertex::default(); Face::MAX_CORNERS];
    for (corner, (x, y)) in corners.iter_mut().zip(vertices) {
        *corner = Vertex { x: *x, y: *y };
    }
    Polygon {
        key: 0,
        shade_row: 0,
        flags: FaceFlags::empty(),
        sides: match vertices.len() {
            3 => Sides::Three,
            _ => Sides::Four,
        },
        vertices: corners,
        paint: Paint::Colour(colour),
        depth: Depth::Key,
    }
}
