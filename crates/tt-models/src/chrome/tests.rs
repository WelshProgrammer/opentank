use tt_formats::Parse as _;
use tt_formats::model::FaceFlags;
use tt_formats::testutil::trig_item;

use super::*;
use crate::build::{Placement, polygons};
use crate::polygon::{Paint, Polygon};
use crate::testutil::{flat, model, scene};

/// Trig tables whose arccosine of `i / 127` is 1,024 less 8 for each `i`: a quarter turn
/// for a cosine of 0 and 8 for a cosine of 1.
fn trig() -> TrigTable {
    const TABLE_BYTES: usize = 2 * TrigTable::INVERSE_ENTRIES;
    let mut item = trig_item();
    let arccosines = TrigTable::BYTES - 3 * TABLE_BYTES;
    for (index, angle) in (0..TrigTable::INVERSE_ENTRIES).zip((0..=1_024_u16).rev().step_by(8)) {
        item[arccosines + 2 * index..][..2].copy_from_slice(&angle.to_le_bytes());
    }
    TrigTable::parse(&item).unwrap()
}

fn texel(normal: [i16; 3]) -> (u8, u8) {
    let texel = chrome_texel(normal, &Matrix::IDENTITY, &trig());
    (texel.u, texel.v)
}

#[test]
fn the_row_runs_from_a_normal_straight_up_to_one_straight_down() {
    assert_eq!(
        texel([0, 32_640, 0]),
        (223, 1),
        "the heading of no length is half a turn"
    );
    assert_eq!(texel([0, -32_640, 0]), (223, 253));
    assert_eq!(texel([0, 0, 0]), (223, 127), "a normal of zeros lies level");
}

#[test]
fn the_column_goes_round_with_the_heading_and_wraps_at_8_bits() {
    assert_eq!(
        texel([0, 0, 32_640]),
        (95, 127),
        "a heading of 4,088 gives 255 + 96"
    );
    assert_eq!(texel([0, 0, -32_640]), (223, 127), "2,040 gives 127 + 96");
    assert_eq!(texel([32_640, 0, 0]), (159, 127), "1,024 gives 63 + 96");
    assert_eq!(texel([-32_640, 0, 0]), (31, 127), "3,072 gives 191 + 96");
}

#[test]
fn the_normal_is_turned_by_the_instances_matrix_without_its_translation() {
    const ONE: i32 = 65_536;
    let on_its_side = Matrix::new([[0, ONE, 0, 9 * ONE], [-ONE, 0, 0, 9 * ONE], [0, 0, ONE, 9 * ONE]]);
    let turned = chrome_texel([32_640, 0, 0], &on_its_side, &trig());
    assert_eq!((turned.u, turned.v), (223, 253), "x turned to straight down");
}

/// A square in the plane z = 0 as three faces, the middle one turned away, each drawn in
/// its own colour.
fn three_faces() -> tt_formats::model::Model {
    let face = |colour: u8, corners: &[u16]| tt_formats::testutil::TestFace {
        colour,
        ..flat(0, corners)
    };
    model(
        &[[0, 0, 0], [0, 10, 0], [10, 10, 0], [10, 0, 0]],
        vec![face(1, &[0, 1, 2]), face(2, &[0, 2, 1]), face(3, &[0, 1, 2, 3])],
    )
}

fn chromed(faces: u16) -> Vec<Polygon> {
    let trig = trig();
    let normals = [[0, 32_640, 0], [0, -32_640, 0], [0, 0, 32_640], [32_640, 0, 0]];
    let chrome = Chrome {
        normals: &normals,
        faces,
        page: 7,
        trig: &trig,
    };
    let placement = Placement {
        first_shade_row: 32,
        ..Placement::new(Matrix::IDENTITY)
    };
    polygons(&scene(1), &placement, &three_faces(), Some(chrome))
        .unwrap()
        .collect()
}

#[test]
fn a_covered_face_takes_the_page_the_rows_and_the_two_bits() {
    let [last, first] = &chromed(1)[..] else {
        panic!("two faces are turned to the viewer");
    };
    assert_eq!(last.flags(), FaceFlags::COLOURED | FaceFlags::NO_LIGHT);
    assert_eq!(last.shade_row(), 32 + 24);
    let Paint::Texture { page, texels } = last.paint() else {
        panic!("a covered face is textured");
    };
    assert_eq!(page, 7);
    let corners = texels.map(|texel| (texel.u, texel.v));
    assert_eq!(corners, [(223, 1), (223, 253), (95, 127), (159, 127)]);
    assert_eq!(first.paint(), Paint::Colour(1));
    assert_eq!(first.flags(), FaceFlags::empty());
}

#[test]
fn the_count_takes_the_faces_from_the_last_and_a_face_turned_away_uses_one() {
    let textured = |faces: u16| {
        chromed(faces)
            .iter()
            .map(|polygon| matches!(polygon.paint(), Paint::Texture { .. }))
            .collect::<Vec<_>>()
    };
    assert_eq!(textured(0), [false, false]);
    assert_eq!(textured(1), [true, false]);
    assert_eq!(
        textured(2),
        [true, false],
        "the second of the count goes on the face turned away"
    );
    assert_eq!(textured(3), [true, true]);
    assert_eq!(textured(u16::MAX), [true, true]);
}
