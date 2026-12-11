use tt_formats::level::Terrain;
use tt_models::{Light, Paint, view};

use super::*;
use crate::eye::eye;

const ONE: i32 = Fixed::ONE.0;

/// The picture's rectangle of the surface.
const PICTURE: Clip = Clip {
    x0: 48,
    y0: 36,
    x1: 687,
    y1: 515,
};

fn map() -> Map {
    let points = vec![0; 81];
    Map::plain(&Terrain::new(9, 9, &points, [0, 2, 4, 8, 14]).unwrap()).unwrap()
}

/// A view with the middle of the 9 by 9 map in the middle of the picture.
const VIEW: ScreenPoint = ScreenPoint {
    x: 192 - 320,
    y: 282 - 240,
};

fn placed(map: &Map, corners: [[i32; 3]; 3], colour: u8) -> Option<Polygon> {
    let scene = Scene {
        view: view(eye(VIEW, map)),
        light: Light::GAME,
        ambient: 0,
    };
    let placing = Placing {
        scene: &scene,
        map,
        view: VIEW,
        clip: PICTURE,
    };
    triangle(&placing, corners, colour)
}

#[test]
fn a_stretch_is_two_wedges_of_two_triangles_and_the_colours_swap_ends() {
    let (p, q, r) = ([0, 0, 0], [ONE, 7, 0], [ONE, 9, ONE]);
    let all: Vec<_> = triangles(&Stretch([p, q, r])).collect();
    let d = HALF_WIDTH;
    let (p_plus, p_minus) = ([d, 0, d], [-d, 0, -d]);
    let (q_plus, q_minus) = ([ONE + d, 7, d], [ONE - d, 7, -d]);
    let (r_plus, r_minus) = ([ONE + d, 9, ONE + d], [ONE - d, 9, ONE - d]);
    assert_eq!(
        all,
        [
            ([p_plus, p_minus, q], 108),
            ([q, p_minus, p_plus], 108),
            ([p, q_minus, q_plus], 27),
            ([q_plus, q_minus, p], 27),
            ([r_plus, r_minus, q], 108),
            ([q, r_minus, r_plus], 108),
            ([q_plus, q_minus, r], 27),
            ([r, q_plus, q_minus], 27),
        ]
    );
}

#[test]
fn the_named_flags_of_a_triangle_are_the_drawing_value_of_a_glow() {
    assert_eq!(FLAGS.bits(), tt_world::drawing::GLOW);
}

#[test]
fn a_triangle_is_see_through_with_shade_row_24_and_its_corners_where_pictures_go() {
    let map = map();
    let corners = [
        [4 * ONE, 0, 4 * ONE],
        [5 * ONE, 0, 4 * ONE],
        [4 * ONE, 0, 5 * ONE],
    ];
    let polygon = placed(&map, corners, 108).unwrap();
    assert_eq!(polygon.paint(), Paint::Colour(108));
    assert_eq!((polygon.flags().bits(), polygon.shade_row()), (24_584, 24));
    let at = corners.map(|corner| flat::middle(corner.map(Fixed), &map, VIEW));
    assert_eq!(polygon.vertices(), at);
    assert_eq!(
        polygon.vertices(),
        [(368, 276), (392, 264), (344, 264)].map(|(x, y)| tt_models::Vertex { x, y })
    );
}

#[test]
fn the_key_is_the_depth_of_the_mean_of_the_corners() {
    let map = map();
    let scene = Scene {
        view: view(eye(VIEW, &map)),
        light: Light::GAME,
        ambient: 0,
    };
    let corners = [
        [4 * ONE, 0, 4 * ONE],
        [5 * ONE, 10, 4 * ONE],
        [4 * ONE, 0, 5 * ONE + 2],
    ];
    let polygon = placed(&map, corners, 27).unwrap();
    let mean = [13 * ONE / 3, 3, (13 * ONE + 2) / 3];
    assert_eq!(polygon.key(), scene.point_key(mean));
}

#[test]
fn a_triangle_wholly_outside_the_picture_is_left_out() {
    let map = map();
    let far = [[40 * ONE, 0, 0], [41 * ONE, 0, 0], [40 * ONE, 0, ONE]];
    assert_eq!(placed(&map, far, 108), None);
    let reaching = [[4 * ONE, 0, 4 * ONE], [41 * ONE, 0, 0], [40 * ONE, 0, ONE]];
    assert!(placed(&map, reaching, 108).is_some());
}

#[test]
fn every_stretch_in_the_picture_puts_eight_triangles_on_the_list() {
    use tt_models::{ListNumber, PolygonList};

    let map = map();
    let scene = Scene {
        view: view(eye(VIEW, &map)),
        light: Light::GAME,
        ambient: 0,
    };
    let placing = Placing {
        scene: &scene,
        map: &map,
        view: VIEW,
        clip: PICTURE,
    };
    let near = Stretch([
        [4 * ONE, 0, 4 * ONE],
        [4 * ONE, 0, 4 * ONE],
        [5 * ONE, 0, 4 * ONE],
    ]);
    let far = Stretch([[40 * ONE, 0, 0], [41 * ONE, 0, 0], [40 * ONE, 0, ONE]]);
    let mut list = PolygonList::new(ListNumber::Sorted);
    assert_eq!(add(&mut list, &placing, &[near, far, near]), 16);
    assert_eq!(list.polygons().len(), 16);
}
