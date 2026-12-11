use tt_formats::Fixed;
use tt_formats::pictures::Rectangle;
use tt_map::ScreenPoint;

use super::*;

const VIEW: MapView = MapView {
    at: ScreenPoint { x: 1_000, y: 500 },
    panel: false,
    picture: MapView::ORIGINAL,
};

const PANEL: MapView = MapView {
    at: ScreenPoint { x: 1_000, y: 500 },
    panel: true,
    picture: MapView::ORIGINAL,
};

fn at(x: i16, y: i16) -> ScreenPoint {
    ScreenPoint {
        x: 1_000 + x,
        y: 500 + y,
    }
}

#[test]
fn the_map_view_is_the_picture_less_the_border_and_the_panel() {
    assert_eq!(
        (VIEW.left(), VIEW.top(), VIEW.width(), VIEW.height()),
        (8, 8, 624, 464)
    );
    assert_eq!(
        (PANEL.left(), PANEL.top(), PANEL.width(), PANEL.height()),
        (168, 8, 464, 464)
    );
}

#[test]
fn the_view_test_takes_the_picture_less_the_border_and_from_column_160_with_the_panel() {
    assert_eq!(VIEW.test(at(8, 8)), (true, (0, 0)));
    assert_eq!(VIEW.test(at(631, 471)), (true, (623, 463)));
    assert_eq!(VIEW.test(at(7, 8)), (false, (-1, 0)));
    assert!(!VIEW.test(at(632, 8)).0);
    assert!(!VIEW.test(at(8, 472)).0);
    assert_eq!(
        PANEL.test(at(160, 8)),
        (true, (-8, 0)),
        "8 columns short of the map view"
    );
    assert!(!PANEL.test(at(159, 8)).0);
}

#[test]
fn a_place_in_the_view_is_in_view_whatever_the_radius() {
    assert!(VIEW.holds(at(8, 8), 0));
    assert!(VIEW.holds(at(631, 471), 0));
    assert!(VIEW.holds(at(320, 240), -5));
}

#[test]
fn a_place_outside_is_in_view_while_its_square_meets_the_view() {
    assert!(!VIEW.holds(at(7, 100), 0));
    assert!(VIEW.holds(at(-2, 100), 10));
    assert!(!VIEW.holds(at(-3, 100), 10));
    assert!(
        VIEW.holds(at(642, 100), 10),
        "the far side counts the column past the last"
    );
    assert!(!VIEW.holds(at(643, 100), 10));
    assert!(VIEW.holds(at(100, -2), 10));
    assert!(!VIEW.holds(at(100, -3), 10));
    assert!(VIEW.holds(at(100, 482), 10));
    assert!(!VIEW.holds(at(100, 483), 10));
    assert!(!PANEL.holds(at(157, 100), 9));
    assert!(PANEL.holds(at(158, 100), 10), "10 columns left of the map view");
}

#[test]
fn a_pictures_radius_is_the_length_of_half_its_width_and_its_height() {
    let rectangle = |width: u16, height: u16| Rectangle::new(0, 0, width, height).unwrap();
    assert_eq!(picture_radius(rectangle(6, 4)), 5);
    assert_eq!(
        picture_radius(rectangle(7, 4)),
        5,
        "an odd width loses its last column"
    );
    assert_eq!(picture_radius(rectangle(64, 64)), 72, "71.55 rounds up");
    assert_eq!(picture_radius(rectangle(2, 1)), 1, "1.41 rounds down");
}

#[test]
fn a_models_radius_is_its_farthest_corner_in_pixels() {
    let bounds = |lowest: [i32; 3], highest: [i32; 3]| Bounds {
        lowest: lowest.map(Fixed),
        highest: highest.map(Fixed),
    };
    let one = Fixed::ONE.0;
    assert_eq!(
        box_radius(&bounds([0; 3], [one, 0, 0])),
        34,
        "a map point is 33.94 pixels"
    );
    assert_eq!(box_radius(&bounds([-3 * one, 0, 0], [one, 4 * one, 0])), 170);
    assert_eq!(box_radius(&bounds([0; 3], [0; 3])), 0);
}
