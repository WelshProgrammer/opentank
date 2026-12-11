use tt_formats::Parse as _;
use tt_formats::testutil::{TestFace, trig_item};
use tt_formats::trig::TrigTable;

use super::*;
use crate::testutil::{flat, model, scene};

/// The corners of a square in the plane z = 0, clockwise as the surface shows them, which is
/// the way round a face is kept.
const SQUARE: [[i16; 3]; 4] = [[0, 0, 0], [0, 10, 0], [10, 10, 0], [10, 0, 0]];

fn built(scene: &Scene, placement: &Placement, model: &Model) -> Vec<Polygon> {
    polygons(scene, placement, model, None).unwrap().collect()
}

fn corners(polygon: &Polygon) -> Vec<(i16, i16)> {
    polygon
        .vertices()
        .iter()
        .map(|vertex| (vertex.x, vertex.y))
        .collect()
}

#[test]
fn faces_come_out_last_first_without_those_turned_away() {
    let model = model(
        &SQUARE,
        vec![
            flat(0, &[0, 1, 2]),
            flat(0, &[0, 2, 1]),
            flat(0, &[0, 1, 2, 3]),
            flat(0, &[3, 2, 1, 0]),
        ],
    );
    let polygons = built(&scene(1), &Placement::new(Matrix::IDENTITY), &model);
    let [four, three] = polygons.as_slice() else {
        panic!("{} polygons where two are due", polygons.len())
    };
    assert_eq!(corners(four), [(0, 0), (0, 10), (10, 10), (10, 0)]);
    assert_eq!(corners(three), [(0, 0), (0, 10), (10, 10)]);
    assert_eq!(three.paint(), Paint::Colour(9));
    assert_eq!(
        (three.flags(), three.shade_row(), three.key()),
        (FaceFlags::empty(), 0, 0)
    );
}

#[test]
fn a_face_on_edge_is_turned_away() {
    let model = model(&[[0, 0, 0], [5, 5, 0], [9, 9, 0]], vec![flat(0, &[0, 1, 2])]);
    assert_eq!(built(&scene(1), &Placement::new(Matrix::IDENTITY), &model), []);
}

#[test]
fn positions_are_whole_parts_rounded_down() {
    let model = model(&[[-3, -3, 0], [-3, 5, 0], [5, 5, 0]], vec![flat(0, &[0, 1, 2])]);
    let half = Fixed::ONE.0 / 2;
    let mut placement = Placement::new(Matrix::new([[half, 0, 0, 0], [0, half, 0, 0], [0, 0, half, 0]]));
    let mut scene = scene(1);
    assert_eq!(
        corners(&built(&scene, &placement, &model)[0]),
        [(-2, -2), (-2, 2), (2, 2)]
    );

    // A world unit is 256 pixels in this view, so 5,120 is 20 pixels.
    placement.matrix = Matrix::new([[half, 0, 0, 5_120], [0, half, 0, 7_680], [0, 0, half, 0]]);
    let [x, y, z] = *scene.view.rows();
    scene.view = Matrix::new([x, [y[0], y[1], y[2], half], z]);
    assert_eq!(
        corners(&built(&scene, &placement, &model)[0]),
        [(18, 29), (18, 33), (22, 33)]
    );
}

#[test]
fn a_key_rounds_down_for_four_vertices_and_towards_zero_for_three() {
    let vertices = [
        [0, 0, 0],
        [0, 10, 0],
        [10, 10, 0],
        [10, 0, -1],
        [10, 0, 7],
        [10, 10, 9],
    ];
    let model = model(
        &vertices,
        vec![
            flat(0, &[0, 1, 2, 3]),
            flat(0, &[0, 1, 3]),
            flat(0, &[0, 1, 5, 4]),
            flat(0, &[0, 1, 4]),
        ],
    );
    let keys: Vec<i32> = built(&scene(1), &Placement::new(Matrix::IDENTITY), &model)
        .iter()
        .map(Polygon::key)
        .collect();
    assert_eq!(keys, [2, 4, 0, -1]);
}

#[test]
fn the_light_and_the_ambient_levels_make_the_shade_row() {
    let model = model(
        &SQUARE,
        vec![
            flat(32_767, &[0, 1, 2]),
            flat(-32_767, &[0, 1, 2]),
            flat(0, &[0, 1, 2]),
            flat(16_384, &[0, 1, 2]),
        ],
    );
    let rows = |scene: &Scene, placement: &Placement| -> Vec<u8> {
        built(scene, placement, &model)
            .iter()
            .rev()
            .map(Polygon::shade_row)
            .collect()
    };
    let mut scene = scene(3);
    let mut placement = Placement {
        first_shade_row: 64,
        ambient: 5,
        ..Placement::new(Matrix::IDENTITY)
    };
    assert_eq!(rows(&scene, &placement), [72, 69, 69, 70]);
    scene.ambient = 20;
    assert_eq!(rows(&scene, &placement), [92, 89, 89, 90]);
    placement.ambient = 9;
    assert_eq!(rows(&scene, &placement), [95, 93, 93, 94]);
    scene.ambient = 250;
    assert_eq!(rows(&scene, &placement), [70, 67, 67, 68]);
    placement.first_shade_row = 255;
    placement.ambient = 200;
    scene.ambient = 0;
    assert_eq!(rows(&scene, &placement), [30, 199, 199, 30]);
}

#[test]
fn a_face_that_takes_no_light_has_one_shade_row_whichever_way_it_faces() {
    let unlit = |normal_z: i16| TestFace {
        flags: FaceFlags::NO_LIGHT.bits(),
        colour: 102,
        ..flat(normal_z, &[0, 1, 2])
    };
    let model = model(
        &SQUARE,
        vec![unlit(32_767), unlit(-32_767), flat(32_767, &[0, 1, 2])],
    );
    let rows = |placement: &Placement| -> Vec<u8> {
        built(&scene(3), placement, &model)
            .iter()
            .rev()
            .map(Polygon::shade_row)
            .collect()
    };
    let mut placement = Placement {
        first_shade_row: 64,
        ambient: 5,
        ..Placement::new(Matrix::IDENTITY)
    };
    assert_eq!(rows(&placement), [88, 88, 72]);
    placement.colour_shades = true;
    assert_eq!(rows(&placement), [102, 102, 72]);
    placement.team_colour = Some(54);
    assert_eq!(
        rows(&placement),
        [54, 54, 72],
        "the team colour written over them"
    );
}

#[test]
fn flags_pick_the_colour_or_the_page() {
    let textured = TestFace {
        colour: 102,
        flags: FaceFlags::TEXTURED.bits(),
        page: 3,
        normal: [0, 0, 0],
        corners: vec![(0, 1, 2), (1, 3, 4), (2, 5, 6)],
    };
    let model = model(&SQUARE, vec![textured, flat(0, &[0, 1, 2])]);
    let texture = |polygon: &Polygon| match polygon.paint() {
        Paint::Texture { page, texels } => (page, texels.map(|texel| (texel.u, texel.v))),
        Paint::Colour(colour) => panic!("colour {colour}"),
    };
    let mut placement = Placement::new(Matrix::IDENTITY);
    let polygons = built(&scene(1), &placement, &model);
    assert_eq!(polygons[0].paint(), Paint::Colour(9));
    assert_eq!(polygons[1].flags(), FaceFlags::TEXTURED);
    assert_eq!(texture(&polygons[1]), (3, [(1, 2), (3, 4), (5, 6), (0, 0)]));

    placement.flags = FaceFlags::COLOURED;
    let polygons = built(&scene(1), &placement, &model);
    assert_eq!(polygons[0].flags(), FaceFlags::COLOURED);
    assert_eq!(polygons[1].flags(), FaceFlags::TEXTURED | FaceFlags::COLOURED);
    assert_eq!(polygons[1].paint(), Paint::Colour(102));
}

#[test]
fn the_placements_flags_reach_every_polygon_and_leave_its_paint_to_the_face() {
    let textured = TestFace {
        flags: FaceFlags::TEXTURED.bits(),
        page: 3,
        ..flat(0, &[0, 1, 2])
    };
    let model = model(&SQUARE, vec![textured, flat(0, &[0, 1, 2])]);
    let placement = Placement {
        flags: FaceFlags::from_bits_retain(24_585),
        ..Placement::new(Matrix::IDENTITY)
    };
    let polygons = built(&scene(1), &placement, &model);
    assert_eq!(polygons[0].flags().bits(), 24_585);
    assert_eq!(polygons[0].paint(), Paint::Colour(9));
    assert_eq!(polygons[1].flags().bits(), 24_587);
    assert!(matches!(polygons[1].paint(), Paint::Texture { page: 3, .. }));
}

#[test]
fn a_placements_first_page_is_added_to_each_faces_page() {
    let textured = TestFace {
        flags: FaceFlags::TEXTURED.bits(),
        page: 3,
        ..flat(0, &[0, 1, 2])
    };
    let model = model(&SQUARE, vec![textured.clone(), flat(0, &[0, 1, 2]), textured]);
    let page_of = |first_page: u16| {
        let placement = Placement {
            first_page,
            ..Placement::new(Matrix::IDENTITY)
        };
        let pages: Vec<Option<u16>> = built(&scene(1), &placement, &model)
            .iter()
            .map(|polygon| match polygon.paint() {
                Paint::Texture { page, .. } => Some(page),
                Paint::Colour(_) => None,
            })
            .collect();
        pages
    };
    assert_eq!(page_of(0), [Some(3), None, Some(3)]);
    assert_eq!(page_of(26), [Some(29), None, Some(29)]);
    assert_eq!(page_of(65_534), [Some(1), None, Some(1)]);
}

#[test]
fn the_model_masks_its_faces_flags_before_the_placements_are_joined() {
    let face = TestFace {
        flags: 0b1000_0110,
        ..flat(0, &[0, 1, 2])
    };
    let item = tt_formats::testutil::model_item(&[tt_formats::testutil::TestModel {
        flag_mask: 0b0000_0101,
        vertices: SQUARE.to_vec(),
        faces: vec![face],
    }]);
    let set = <tt_formats::model::ModelSet as tt_formats::Parse>::parse(&item).unwrap();
    let placement = Placement {
        flags: FaceFlags::from_bits_retain(0b1_0000_0000),
        ..Placement::new(Matrix::IDENTITY)
    };
    let polygons = built(&scene(1), &placement, &set.models()[0]);
    assert_eq!(polygons[0].flags().bits(), 0b1_0000_0100);
    assert_eq!(polygons[0].paint(), Paint::Colour(9));
}

#[test]
fn the_paths_not_built_are_refused() {
    let plain = model(&SQUARE, vec![flat(0, &[0, 1, 2])]);
    let trig = TrigTable::parse(&trig_item()).unwrap();
    let placed = Placement::new(Matrix::IDENTITY);
    let refused = |model: &Model, normals: Option<&[[i16; 3]]>| {
        let chrome = normals.map(|normals| Chrome {
            normals,
            faces: 1,
            page: 0,
            trig: &trig,
        });
        polygons(&scene(1), &placed, model, chrome).err()
    };
    assert_eq!(refused(&plain, None), None);
    assert_eq!(refused(&plain, Some(&[[0; 3]; 4])), None);
    assert_eq!(refused(&plain, Some(&[[0; 3]; 3])), Some(Unsupported::Retextured));

    let picture = TestFace {
        flags: FaceFlags::PICTURE.bits(),
        ..flat(0, &[0, 1, 2])
    };
    let first = model(&SQUARE, vec![picture.clone(), flat(0, &[0, 1, 2])]);
    assert_eq!(refused(&first, None), Some(Unsupported::Picture));
    let second = model(&SQUARE, vec![flat(0, &[0, 1, 2]), picture]);
    assert_eq!(refused(&second, None), None);
}

#[test]
fn the_team_colour_goes_on_the_leading_untextured_faces_of_colour_102() {
    let team = |colour: u8| TestFace {
        colour,
        ..flat(0, &[0, 1, 2, 3])
    };
    let textured = TestFace {
        flags: FaceFlags::TEXTURED.bits(),
        ..team(102)
    };
    let faces = vec![team(102), team(102), team(9), team(102)];
    let colours = |placement: &Placement, faces: Vec<TestFace>| -> Vec<Paint> {
        let model = model(&SQUARE, faces);
        let built = built(&scene(1), placement, &model);
        built.iter().rev().map(Polygon::paint).collect()
    };
    let plain = Placement::new(Matrix::IDENTITY);
    let owned = Placement {
        team_colour: Some(77),
        ..plain
    };
    let [team_face, other] = [102, 9].map(Paint::Colour);
    assert_eq!(
        colours(&plain, faces.clone()),
        [team_face, team_face, other, team_face]
    );
    let painted = Paint::Colour(77);
    assert_eq!(colours(&owned, faces), [painted, painted, other, team_face]);
    let after_texture = colours(&owned, vec![textured, team(102)]);
    assert_eq!(after_texture[1], team_face, "a textured face ends the run");
    assert_eq!(colours(&owned, vec![team(9), team(102)]), [other, team_face]);
}

#[test]
fn a_face_has_the_plane_through_its_corners_and_a_square_one_too() {
    let leaning = [[0, 0, 0], [0, 10, 0], [10, 10, 20], [10, 0, 20]];
    let model = model(&leaning, vec![flat(0, &[0, 1, 2, 3])]);
    let placement = Placement::new(Matrix::IDENTITY);
    let [face] = built(&scene(1), &placement, &model)[..] else {
        panic!("one polygon is due")
    };
    let Depth::Face(plane) = face.depth() else {
        panic!("a model face has its plane")
    };
    assert_eq!(
        [plane.at(0, 0), plane.at(4, 7), plane.at(9, 2)],
        [Fixed::ONE.0, 9 * Fixed::ONE.0, 19 * Fixed::ONE.0]
    );
    assert_eq!(face.key(), 10);

    let points = leaning.map(|[x, y, z]| Point { x, y, z });
    let shadow = Square {
        points,
        flags: FaceFlags::TEXTURED,
        page: 0,
        texels: [Texel::default(); Face::MAX_CORNERS],
    };
    let square = square(&scene(1), &placement, &shadow).expect("the square faces the viewer");
    assert_eq!(square.depth(), Depth::Plane(plane));
    assert!(!square.writes_depth());
}
