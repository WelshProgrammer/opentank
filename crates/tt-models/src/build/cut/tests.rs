use tt_formats::Fixed;
use tt_formats::model::Model;
use tt_formats::testutil::TestFace;
use tt_maths::Matrix;

use crate::build::{Placement, polygons};
use crate::polygon::{Paint, Polygon};
use crate::testutil::{flat, model, scene};

/// A wall in the plane z = 0, clockwise as the surface shows it: model x and y are columns
/// and rows, and with the identity for a matrix a model unit is 256 of world height.
const WALL: [[i16; 3]; 4] = [[0, 0, 0], [0, 10, 0], [10, 10, 0], [10, 0, 0]];

/// The place on the page of each corner of the wall.
const PAGE: [(u8, u8); 4] = [(0, 100), (0, 0), (100, 0), (100, 100)];

fn textured(vertices: &[u16]) -> TestFace {
    TestFace {
        flags: tt_formats::model::FaceFlags::TEXTURED.bits(),
        corners: vertices
            .iter()
            .map(|vertex| {
                let (u, v) = PAGE[usize::from(*vertex)];
                (*vertex, u, v)
            })
            .collect(),
        ..flat(0, vertices)
    }
}

fn cut_at(model: &Model, matrix: Matrix, height: i32) -> Vec<Polygon> {
    let placement = Placement {
        cut: Some(Fixed(height)),
        ..Placement::new(matrix)
    };
    polygons(&scene(1), &placement, model, None).unwrap().collect()
}

fn rows(height: i32) -> i32 {
    height * 256
}

fn corners(polygon: &Polygon) -> Vec<(i16, i16)> {
    polygon
        .vertices()
        .iter()
        .map(|vertex| (vertex.x, vertex.y))
        .collect()
}

fn places(polygon: &Polygon) -> Vec<(u8, u8)> {
    let Paint::Texture { texels, .. } = polygon.paint() else {
        panic!("a textured face");
    };
    texels[..3].iter().map(|texel| (texel.u, texel.v)).collect()
}

#[test]
fn a_face_above_the_height_is_whole_and_one_below_it_is_gone() {
    let wall = model(&WALL, vec![flat(0, &[0, 1, 2, 3])]);
    let whole = cut_at(&wall, Matrix::IDENTITY, rows(0));
    assert_eq!(whole.len(), 1);
    assert_eq!(corners(&whole[0]), [(0, 0), (0, 10), (10, 10), (10, 0)]);
    assert_eq!(cut_at(&wall, Matrix::IDENTITY, rows(11)), []);
}

#[test]
fn a_wall_with_its_two_lower_corners_below_is_two_triangles_from_an_upper_corner() {
    let wall = model(&WALL, vec![textured(&[0, 1, 2, 3])]);
    let pieces = cut_at(&wall, Matrix::IDENTITY, rows(4));
    let [first, second] = pieces.as_slice() else {
        panic!("{} pieces where two are due", pieces.len())
    };
    assert_eq!(corners(first), [(0, 10), (10, 4), (0, 4)]);
    assert_eq!(corners(second), [(0, 10), (10, 10), (10, 4)]);
    assert_eq!(places(first), [(0, 0), (100, 60), (0, 60)]);
    assert_eq!(places(second), [(0, 0), (100, 0), (100, 60)]);
}

#[test]
fn a_piece_keeps_the_face_s_colour_flags_and_shade_row() {
    let wall = model(&WALL, vec![flat(0, &[0, 1, 2, 3])]);
    let [whole] = cut_at(&wall, Matrix::IDENTITY, rows(0))[..] else {
        panic!("one face");
    };
    for piece in cut_at(&wall, Matrix::IDENTITY, rows(4)) {
        assert_eq!(
            (piece.paint(), piece.flags(), piece.shade_row()),
            (whole.paint(), whole.flags(), whole.shade_row())
        );
    }
}

#[test]
fn one_corner_below_takes_the_corner_off_a_wall_in_three_triangles() {
    let leaning: [[i16; 3]; 4] = [[0, 0, 0], [0, 10, 0], [10, 10, 0], [10, 6, 0]];
    let wall = model(&leaning, vec![flat(0, &[0, 1, 2, 3])]);
    let pieces: Vec<_> = cut_at(&wall, Matrix::IDENTITY, rows(3))
        .iter()
        .map(corners)
        .collect();
    assert_eq!(
        pieces,
        [
            [(0, 10), (10, 10), (10, 6)],
            [(0, 10), (5, 3), (0, 3)],
            [(0, 10), (10, 6), (5, 3)],
        ]
    );
}

#[test]
fn three_corners_below_leave_one_triangle_at_the_corner_that_is_not() {
    let leaning: [[i16; 3]; 4] = [[0, 0, 0], [0, 10, 0], [10, 2, 0], [10, 0, 0]];
    let wall = model(&leaning, vec![flat(0, &[0, 1, 2, 3])]);
    let pieces = cut_at(&wall, Matrix::IDENTITY, rows(6));
    assert_eq!(pieces.len(), 1);
    assert_eq!(corners(&pieces[0]), [(0, 10), (5, 6), (0, 6)]);
}

#[test]
fn a_triangle_is_cut_to_one_piece_or_two() {
    let up: [[i16; 3]; 3] = [[0, 0, 0], [5, 10, 0], [10, 0, 0]];
    let tip = model(&up, vec![flat(0, &[0, 1, 2])]);
    let pieces = cut_at(&tip, Matrix::IDENTITY, rows(4));
    assert_eq!(pieces.len(), 1);
    assert_eq!(corners(&pieces[0]), [(2, 4), (5, 10), (8, 4)]);

    let down: [[i16; 3]; 3] = [[0, 10, 0], [10, 10, 0], [5, 0, 0]];
    let base = model(&down, vec![flat(0, &[0, 1, 2])]);
    let pieces: Vec<_> = cut_at(&base, Matrix::IDENTITY, rows(4))
        .iter()
        .map(corners)
        .collect();
    assert_eq!(
        pieces,
        [[(0, 10), (7, 4), (3, 4)], [(0, 10), (10, 10), (7, 4)]],
        "from the corner after the one below, with each share of the way cut toward 0"
    );
}

#[test]
fn a_corner_below_in_16_bits_and_not_in_8_is_kept_where_it_is() {
    let up: [[i16; 3]; 3] = [[0, 0, 0], [5, 1, 0], [10, 0, 0]];
    let tip = model(&up, vec![flat(0, &[0, 1, 2])]);
    let raised = Matrix::IDENTITY.with_translation([0, 290, 0]);
    let pieces = cut_at(&tip, raised, 300);
    assert_eq!(pieces.len(), 1);
    assert_eq!(
        corners(&pieces[0]),
        [(0, 1), (5, 2), (10, 1)],
        "290 is below 300, and both are 1 once their low 8 bits are gone"
    );
}

#[test]
fn a_piece_that_lies_on_one_row_is_left_out() {
    let low: [[i16; 3]; 3] = [[0, 0, 0], [5, 4, 0], [10, 0, 0]];
    let tip = model(&low, vec![flat(0, &[0, 1, 2])]);
    assert_eq!(cut_at(&tip, Matrix::IDENTITY, rows(3)).len(), 1);
    assert_eq!(
        cut_at(&tip, Matrix::IDENTITY, rows(4)),
        [],
        "the tip is on the height, and the two corners worked out are on its row"
    );
}

#[test]
fn a_wall_with_two_opposite_corners_below_makes_nothing() {
    let folded: [[i16; 3]; 4] = [[0, 0, 0], [0, 10, 0], [10, 2, 0], [10, 10, 0]];
    let wall = model(&folded, vec![flat(0, &[0, 1, 2, 3])]);
    assert_eq!(cut_at(&wall, Matrix::IDENTITY, rows(4)), []);
}

#[test]
fn the_key_of_a_piece_is_the_sum_of_its_depths_over_three_toward_0() {
    let deep: [[i16; 3]; 4] = [[0, 0, -4], [0, 10, -4], [10, 10, -3], [10, 0, -3]];
    let wall = model(&deep, vec![flat(0, &[0, 1, 2, 3])]);
    let keys: Vec<_> = cut_at(&wall, Matrix::IDENTITY, rows(4))
        .iter()
        .map(Polygon::key)
        .collect();
    assert_eq!(
        keys,
        [-3, -3],
        "−10 and −11 over 3: −3.33 and −3.67, both cut to −3"
    );
}
