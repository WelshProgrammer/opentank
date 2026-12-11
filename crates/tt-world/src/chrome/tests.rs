use tt_formats::Parse as _;
use tt_formats::model::ModelSet;
use tt_formats::testutil::{TestFace, TestModel, model_item};

use super::*;

fn model(vertices: &[[i16; 3]], faces: Vec<TestFace>) -> Model {
    let item = model_item(&[TestModel {
        flag_mask: u16::MAX,
        vertices: vertices.to_vec(),
        faces,
    }]);
    ModelSet::parse(&item).unwrap().models()[0].clone()
}

fn face(colour: u8, normal: [i16; 3], vertices: &[u16]) -> TestFace {
    TestFace {
        colour,
        flags: 0,
        page: 0,
        normal,
        corners: vertices.iter().map(|vertex| (*vertex, 0, 0)).collect(),
    }
}

#[test]
fn the_faces_are_sorted_highest_first_and_ties_keep_their_order() {
    let vertices = [
        [0, 0, 0],
        [9, 0, 0],
        [0, 30, 0],
        [9, 30, 0],
        [0, 60, 0],
        [9, 60, 0],
    ];
    let level = [0; 3];
    let mut sorted = model(
        &vertices,
        vec![
            face(1, level, &[0, 1, 2]),
            face(2, level, &[2, 3, 4, 5]),
            face(3, level, &[1, 0, 3]),
            face(4, level, &[0, 1, 2, 3]),
            face(5, level, &[4, 5, 2]),
        ],
    );
    sort_faces(&mut sorted);
    let colours: Vec<u8> = sorted.faces().iter().map(|face| face.colour).collect();
    assert_eq!(
        colours,
        [5, 2, 4, 1, 3],
        "mean heights 50, 45, 15, 10 and 10, the last two as they stood"
    );
}

#[test]
fn a_vertexs_normal_is_the_sum_of_its_faces_brought_to_length() {
    let up = [0, 32_767, 0];
    let shape = model(
        &[[0, 0, 0], [100, 0, 0], [0, 0, 100], [300, 0, 400]],
        vec![
            face(1, up, &[0, 1, 2]),
            face(2, up, &[0, 2, 1]),
            face(3, [0; 3], &[3, 3, 3]),
        ],
    );
    let table = normals(&shape);
    assert_eq!(table.len(), 4, "one for each vertex");
    assert_eq!(
        table[0],
        [0, 27_906, 0],
        "twice 65,534 over a length of 130,816, times 0.85, halved"
    );
    assert_eq!(table[1], table[0]);
    assert_eq!(table[3], [0; 3], "three corners of a face with no normal");
}

#[test]
fn a_vertex_one_corner_uses_leans_out_from_the_origin() {
    let shape = model(
        &[[300, 0, 400], [0, 0, 0], [9, 9, 9]],
        vec![face(1, [0; 3], &[0, 1, 1]), face(2, [0; 3], &[2, 2, 2])],
    );
    let table = normals(&shape);
    assert_eq!(
        table[0],
        [16_728, 0, 22_304],
        "(600, 0, 800) over a length the routine makes 768, brought to length again and scaled"
    );
    assert_eq!(table[1], [0; 3], "two corners use it, so it gains nothing");
}

#[test]
fn n_is_the_share_of_the_faces_rounded_down() {
    let covered = |percent: u16| faces_covered(60, percent);
    assert_eq!([0, 12, 48, 84, 100].map(covered), [0, 7, 28, 50, 60]);
    assert_eq!(faces_covered(0, 100), 0);
    assert_eq!(faces_covered(7, 100), 7);
}

#[test]
fn the_product_is_rounded_to_single_precision_before_its_whole_part() {
    assert_eq!(faces_covered(10_906, 16), 1_745);
    assert_eq!(
        faces_covered(40_000, 50),
        52_768,
        "the count × 65,536 wraps to −25,536 × 65,536"
    );
}

#[test]
fn a_new_instance_holds_animation_0_at_its_first_frame() {
    let mut fresh = Retexture::default();
    assert_eq!(fresh.covered(), None);
    assert!(!fresh.has_ended());
    fresh.step(10);
    assert_eq!(
        fresh,
        Retexture::default(),
        "with bit 2 clear the step does nothing"
    );

    fresh.set(true);
    assert_eq!(fresh.covered(), Some(0));
    let spread: Vec<u16> = (0..8)
        .map(|_| {
            fresh.step(10);
            fresh.covered().unwrap()
        })
        .collect();
    assert_eq!(spread, [1, 2, 3, 4, 6, 7, 8, 10]);
    assert!(!fresh.has_ended());
    fresh.step(10);
    assert!(fresh.has_ended());
    assert_eq!(fresh.covered(), Some(10), "the last frame's count stays");
    fresh.step(10);
    assert_eq!(fresh.covered(), Some(10));
}

#[test]
fn a_frame_lasts_its_passes_and_one_at_the_least() {
    let run = |animation: ChromeAnimation| {
        let mut state = Retexture::default();
        state.start(animation, 10);
        let mut shown = vec![state.covered().unwrap()];
        while !state.has_ended() && shown.len() < 40 {
            state.step(10);
            shown.push(state.covered().unwrap());
        }
        shown
    };
    assert_eq!(run(ChromeAnimation::Whole), [10, 10]);
    assert_eq!(
        run(ChromeAnimation::Blink),
        [10, 10, 0, 0, 10, 10, 0, 0, 10, 10, 10, 10, 0, 0, 0, 0, 10, 10]
    );
    assert_eq!(
        run(ChromeAnimation::Drain),
        [10, 8, 7, 6, 4, 3, 2, 0, 0, 0],
        "the frame the original never writes covers nothing for a pass"
    );
}

#[test]
fn the_keyboard_players_era_picks_the_chromed_models() {
    let set = |count: usize| {
        let models: Vec<TestModel> = (0..count)
            .map(|_| TestModel {
                flag_mask: u16::MAX,
                vertices: vec![[0, 0, 0], [1, 5, 0], [2, 9, 0]],
                faces: vec![face(1, [0; 3], &[0, 1, 1]), face(2, [0; 3], &[1, 2, 2])],
            })
            .collect();
        ModelSet::parse(&model_item(&models)).unwrap()
    };
    let table = || ModelTable::new([set(134), set(149), set(139), set(137), set(421)]);
    let number = |number: u16| TypeNumber::new(number).unwrap();
    let first_colour =
        |models: &ModelTable, model: u16| models.model(number(model)).unwrap().faces()[0].colour;

    let mut models = table();
    let chromed = Chromed::of_eras(&mut models, Some(EraSet::Medieval), false);
    assert_eq!(chromed.len(), 59 + 1 + 1, "134 to 192, 199 and the bubble");
    assert_eq!(chromed.normals(number(134)).map(<[_]>::len), Some(3));
    assert!(chromed.normals(number(133)).is_none());
    assert!(chromed.normals(number(486)).is_none());
    assert_eq!(first_colour(&models, 134), 2, "its faces are sorted");
    assert_eq!(
        first_colour(&models, 199),
        1,
        "the last of the era is chromed as it stands"
    );
    assert_eq!(first_colour(&models, 680), 1);

    let mut models = table();
    let chromed = Chromed::of_eras(&mut models, None, true);
    assert_eq!(chromed.len(), 3, "486, 487 and the bubble");
    assert!(chromed.normals(number(487)).is_some());
    assert_eq!(Chromed::none().len(), 0);
}
