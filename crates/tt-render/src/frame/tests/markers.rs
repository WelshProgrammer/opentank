//! The picture a marker animation shows above an object.

use tt_models::{Paint, Polygon, Texel};
use tt_world::ObjectNumber;

use super::*;

/// The byte that fills the last page of the shared set in these tests, page 16.
const MARKERS: u8 = 60;

/// The animation that shows marker 111 and the one that shows marker 117.
const CHOSEN: u8 = 44;
const THEIRS: u8 = 50;

/// A set-up whose shared set has 17 pages, the last filled with [`MARKERS`].
fn marked(models: Vec<(u16, TestModel)>, records: Vec<Vec<u8>>) -> Setup {
    let mut setup = Setup::new(models, records);
    let mut shared = vec![0; 17];
    shared[16] = MARKERS;
    setup.pages = [vec![10, 11], vec![], vec![], vec![], shared];
    setup
}

/// Draws `setup` at `view` with marker animation `animation` started on its first object.
fn drawn_with(setup: &Setup, view: ScreenPoint, animation: u8) -> (Surface, Drawn) {
    setup.stage(|art, world, _| {
        world.start_marker(ObjectNumber::new(0).unwrap(), animation);
        let mut surface = Surface::game();
        let drawn = Frame::new(Order::Original).draw(&mut surface, art, world, view);
        (surface, drawn)
    })
}

#[test]
fn a_marker_sits_on_the_top_of_its_objects_model_about_the_objects_column() {
    let setup = marked(
        vec![(BOULDER, square(200))],
        vec![placed([4 * ONE, 0, 4 * ONE], false)],
    );
    let (surface, drawn) = setup.draw(VIEW);
    assert_eq!(drawn.markers, 0, "no animation runs on the object");
    assert_eq!(extent(&surface, MARKERS), None);

    let (surface, drawn) = drawn_with(&setup, VIEW, CHOSEN);
    assert_eq!((drawn.markers, drawn.refused), (1, 0));
    let [_, model_rows] = extent(&surface, 216).unwrap();
    let [columns, rows] = extent(&surface, MARKERS).expect("the marker is drawn");
    assert_eq!(
        columns,
        (MIDDLE.0 - 6, MIDDLE.0 + 5),
        "12 columns about the place"
    );
    assert_eq!(
        rows,
        (model_rows.0 - 7, model_rows.0 - 2),
        "6 rows, the last on the row above the model's top corner, which the fill leaves out"
    );
}

#[test]
fn a_marker_is_one_record_of_list_four_with_its_own_flags_and_rectangle() {
    let setup = marked(
        vec![(BOULDER, square(200))],
        vec![placed([4 * ONE, 0, 4 * ONE], false)],
    );
    setup.stage(|art, world, _| {
        world.start_marker(ObjectNumber::new(0).unwrap(), THEIRS);
        let mut frame = Frame::new(Order::Original);
        frame.draw(&mut Surface::game(), art, world, VIEW);
        let [record] = frame.lists[3].polygons() else {
            panic!("one record on list 4");
        };
        assert_eq!(record.flags().bits(), 18);
        let own = frame.lists[2].polygons().last().unwrap();
        assert_eq!(record.key(), own.key(), "the key of the model's last polygon");
        let Paint::Texture { page, texels } = record.paint() else {
            panic!("a marker is textured");
        };
        assert_eq!(page, art.pages.marker_page());
        assert_eq!(texels[..2], [Texel { u: 117, v: 40 }, Texel { u: 128, v: 45 }]);
    });
}

#[test]
fn a_marker_sits_on_the_whole_top_of_a_picture_model() {
    let mut setup = marked(vec![], vec![]);
    setup.switches = vec![switch([4 * ONE, 0, 4 * ONE])];
    let (surface, drawn) = drawn_with(&setup, VIEW, CHOSEN);
    assert_eq!((drawn.pictures, drawn.markers), (1, 1));
    let [_, switch_rows] = extent(&surface, 11).unwrap();
    assert_eq!(switch_rows.0, MIDDLE.1 - 23);
    let [columns, rows] = extent(&surface, MARKERS).unwrap();
    assert_eq!(columns, (MIDDLE.0 - 6, MIDDLE.0 + 5));
    assert_eq!(rows, (switch_rows.0 - 6, switch_rows.0 - 1));

    let above = ScreenPoint {
        x: VIEW.x,
        y: VIEW.y + 231,
    };
    let (surface, drawn) = drawn_with(&setup, above, CHOSEN);
    assert_eq!((drawn.pictures, drawn.markers), (1, 1));
    assert_eq!(
        extent(&surface, MARKERS),
        None,
        "the top is not held to the view, so the marker is above the picture"
    );
}

#[test]
fn a_model_with_nothing_in_the_picture_shows_no_marker() {
    let mut tall = square(200);
    tall.vertices.push([0, 1_024, 0]);
    let setup = marked(vec![(BOULDER, tall)], vec![placed([4 * ONE, 0, 4 * ONE], false)]);
    let beside = ScreenPoint {
        x: VIEW.x + 332,
        y: VIEW.y,
    };
    let (surface, drawn) = drawn_with(&setup, beside, CHOSEN);
    assert_eq!((drawn.models, drawn.markers), (1, 0));
    assert_eq!(extent(&surface, MARKERS), None);

    let below = ScreenPoint {
        x: VIEW.x,
        y: VIEW.y + 240,
    };
    let (surface, drawn) = drawn_with(&setup, below, CHOSEN);
    assert!(extent(&surface, 216).is_some(), "the model reaches the top rows");
    assert_eq!(drawn.markers, 1, "its marker goes on the list");
    assert_eq!(extent(&surface, MARKERS), None, "and the view cuts all of it off");
}

#[test]
fn a_marker_is_dropped_when_list_four_is_full_or_its_own_list_has_filled() {
    let setup = marked(vec![], vec![]);
    setup.stage(|art, _, _| {
        let filler = Polygon::coloured(5, 0, FaceFlags::empty(), 1, [Vertex::default(); 3]);
        let (mut frame, mut drawn) = (Frame::new(Order::Original), Drawn::default());
        frame.add_marker(art, 0, ListNumber::Sorted, (300, 200), &mut drawn);
        assert_eq!(drawn.markers, 0, "an empty list has no last record");

        frame.list(ListNumber::Sorted).push(filler);
        frame.add_marker(art, 0, ListNumber::Sorted, (300, 200), &mut drawn);
        assert_eq!((drawn.markers, frame.lists[3].polygons().len()), (1, 1));

        while frame.list(ListNumber::Markers).push(filler) {}
        frame.add_marker(art, 0, ListNumber::Sorted, (300, 200), &mut drawn);
        assert_eq!((drawn.markers, frame.lists[3].polygons().len()), (1, 128));

        let mut frame = Frame::new(Order::Original);
        while frame.list(ListNumber::Under).push(filler) {}
        frame.add_marker(art, 0, ListNumber::Under, (300, 200), &mut drawn);
        assert_eq!(drawn.markers, 1, "the routine returned as its own list filled");
    });
}
