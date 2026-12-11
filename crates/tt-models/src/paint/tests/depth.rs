use tt_formats::Fixed;

use super::*;
use crate::depth::{Depth, Depths, Plane};

/// The large square: it covers columns 0 to 6 and leans back to the left, 10 units of depth a
/// column, so its key is 35.
const LARGE: [(i16, i16); 4] = [(0, 0), (0, 7), (7, 7), (7, 0)];

/// The small square: columns 1 and 2, where the large one is 15 and 25 deep.
const SMALL: [(i16, i16); 4] = [(1, 2), (1, 5), (3, 5), (3, 2)];

/// A model face of `colour` over `vertices`, with the depth at each vertex `depth` of its
/// column and the mean of those as its key.
fn face(vertices: &[(i16, i16)], colour: u8, depth: impl Fn(i16) -> i32) -> Polygon {
    let corners: Vec<[i32; 3]> = vertices
        .iter()
        .map(|&(x, y)| {
            [
                i32::from(x) * Fixed::ONE.0,
                i32::from(y) * Fixed::ONE.0,
                depth(x) * Fixed::ONE.0,
            ]
        })
        .collect();
    let sum: i32 = vertices.iter().map(|&(x, _)| depth(x)).sum();
    Polygon {
        key: sum / i32::try_from(vertices.len()).unwrap(),
        depth: Depth::Face(Plane::through(&corners)),
        ..polygon(vertices, colour)
    }
}

fn large() -> Polygon {
    face(&LARGE, 5, |x| i32::from(x) * 10)
}

fn small() -> Polygon {
    face(&SMALL, 8, |_| 30)
}

/// Sorts `polygons` by key and draws them on an 8 × 8 surface: one after another in the
/// original's order, or each against the depths in the depth order, the solid model faces
/// first. Gives the rows from the top.
fn drawn_in(depth_order: bool, polygons: &[Polygon]) -> Vec<Vec<u8>> {
    let mut list = PolygonList::holding(polygons.to_vec());
    list.sort();
    let mut surface = Surface::new(8, 8);
    let mut depths = Depths::new(8, 8);
    with_painter(|painter| {
        if depth_order {
            for solid in [true, false] {
                for polygon in list
                    .polygons()
                    .iter()
                    .filter(|polygon| polygon.writes_depth() == solid)
                {
                    painter.draw_tested(&mut surface, &mut depths, polygon).unwrap();
                }
            }
        } else {
            painter.draw_list(&mut surface, &list).unwrap();
        }
    });
    surface.pixels().chunks(8).map(<[u8]>::to_vec).collect()
}

#[test]
fn a_large_face_hides_a_small_one_in_front_of_it_in_the_original_order_only() {
    let polygons = [large(), small()];
    assert!(polygons[1].key() < polygons[0].key());
    let row = |rows: &[Vec<u8>]| rows[4].clone();
    assert_eq!(row(&drawn_in(false, &polygons)), [5, 5, 5, 5, 5, 5, 5, 0]);
    assert_eq!(row(&drawn_in(true, &polygons)), [5, 8, 8, 5, 5, 5, 5, 0]);
    assert_eq!(
        drawn_in(true, &polygons)[1],
        drawn_in(false, &polygons)[1],
        "where the faces do not meet nothing changes"
    );
}

#[test]
fn a_face_is_drawn_only_where_it_is_nearer_than_what_is_there() {
    let between = face(&SMALL, 8, |_| 20);
    let rows = drawn_in(true, &[large(), between]);
    assert_eq!(
        rows[4],
        [5, 8, 5, 5, 5, 5, 5, 0],
        "only column 1 is nearer than the large face"
    );
}

#[test]
fn a_see_through_face_is_tested_and_leaves_no_depth() {
    let see_through = Polygon {
        flags: flags(8, 0, 1),
        ..face(&SMALL, 8, |_| 30)
    };
    assert!(!see_through.writes_depth());
    let mixed = light(1, 8, 5);
    assert_eq!(
        drawn_in(true, &[large(), see_through])[4],
        [5, mixed, mixed, 5, 5, 5, 5, 0]
    );
    let between = Polygon {
        flags: flags(8, 0, 1),
        ..face(&SMALL, 8, |_| 20)
    };
    assert_eq!(
        drawn_in(true, &[large(), between])[4],
        [5, mixed, 5, 5, 5, 5, 5, 0],
        "a see-through face is drawn after the solid ones and only where it is nearer"
    );
}

#[test]
fn a_polygon_with_no_plane_is_tested_at_its_key_and_leaves_no_depth() {
    let at_key = |key: i32| Polygon {
        key,
        ..polygon(&SMALL, 8)
    };
    assert_eq!(at_key(0).depth(), Depth::Key);
    assert!(!at_key(0).writes_depth());
    assert_eq!(
        drawn_in(true, &[large(), at_key(20)])[4],
        [5, 8, 5, 5, 5, 5, 5, 0]
    );
    assert_eq!(
        drawn_in(true, &[large(), at_key(30)])[4],
        [5, 8, 8, 5, 5, 5, 5, 0]
    );
    let under = Polygon {
        key: 40,
        ..polygon(&LARGE, 3)
    };
    assert_eq!(
        drawn_in(true, &[under, large()])[4],
        [3, 3, 3, 3, 5, 5, 5, 0],
        "the face is drawn first and the key polygon only where it is nearer"
    );
}

#[test]
fn a_keyed_face_leaves_its_depth_only_where_it_draws() {
    let keyed = Polygon {
        flags: flags(6, 0, 0),
        ..textured_from(0, &SMALL, 1)
    };
    let keyed = Polygon {
        key: 30,
        depth: face(&SMALL, 0, |_| 30).depth(),
        ..keyed
    };
    assert!(keyed.writes_depth());
    let rows = drawn_in(true, &[keyed, large()]);
    assert_eq!(
        rows[4],
        [5, 5, 1, 5, 5, 5, 5, 0],
        "texel 0 is a hole the large face shows through"
    );
}
