use super::*;

/// A corner at column `x` and row `y` with depth `depth`, all in whole units.
fn corner(x: i32, y: i32, depth: i32) -> [i32; 3] {
    [x, y, depth].map(|value| value * Fixed::ONE.0)
}

#[test]
fn a_plane_through_three_corners_is_read_at_the_middle_of_each_pixel() {
    let plane = Plane::through(&[corner(0, 0, 0), corner(10, 0, 100), corner(0, 10, 200)]);
    assert_eq!(plane.at(0, 0), 15 * Fixed::ONE.0);
    assert_eq!(plane.at(2, 3), 95 * Fixed::ONE.0);
    assert_eq!(plane.at(4, 1), 75 * Fixed::ONE.0);
}

#[test]
fn a_depth_is_held_between_the_farthest_and_the_nearest_corner() {
    let plane = Plane::through(&[corner(0, 0, 0), corner(10, 0, 100), corner(0, 10, 200)]);
    assert_eq!(plane.at(30, 30), 200 * Fixed::ONE.0);
    assert_eq!(plane.at(0, -30), 0);
}

#[test]
fn four_corners_take_the_slopes_of_their_largest_triangle() {
    let plane = Plane::through(&[
        corner(0, 0, 0),
        corner(5, 0, 5),
        corner(10, 0, 10),
        corner(10, 10, 30),
    ]);
    assert_eq!(plane.at(3, 4), 12 * Fixed::ONE.0 + Fixed::ONE.0 / 2);
}

#[test]
fn corners_on_one_line_give_their_mean_depth_everywhere() {
    let plane = Plane::through(&[corner(0, 0, 10), corner(5, 5, 20), corner(10, 10, 60)]);
    assert_eq!(plane.at(0, 0), 30 * Fixed::ONE.0);
    assert_eq!(plane.at(7, 2), 30 * Fixed::ONE.0);
}

#[test]
fn a_key_is_its_depth_in_whole_units_at_every_pixel() {
    assert_eq!(Plane::of_key(3).at(9, 9), 3 * Fixed::ONE.0);
    assert_eq!(Plane::of_key(-2).at(0, 0), -2 * Fixed::ONE.0);
    assert_eq!(Plane::of_key(i32::MAX).at(0, 0), i32::MAX);
    assert_eq!(Plane::of_key(i32::MIN).at(0, 0), i32::MIN);
}

#[test]
fn a_pixel_is_drawn_unless_something_nearer_is_there_and_keeps_only_what_it_drew() {
    let mut depths = Depths::new(4, 2);
    let mut drawn = Vec::new();
    let mut test = |depth: i32, writes: bool, wrote: bool| {
        let mut test = Test {
            depths: &mut depths,
            plane: Plane::level(depth),
            writes,
        };
        let mut called = false;
        test.pixel(1, 1, || {
            called = true;
            wrote
        });
        drawn.push(called);
    };
    test(10, true, true);
    test(5, true, true);
    test(10, true, true);
    test(20, false, true);
    test(15, true, false);
    test(12, true, true);
    test(11, true, true);
    assert_eq!(drawn, [true, false, true, true, true, true, false]);

    let mut outside = Test {
        depths: &mut depths,
        plane: Plane::level(0),
        writes: true,
    };
    let mut called = 0;
    outside.pixel(4, 0, || {
        called += 1;
        true
    });
    outside.pixel(0, 2, || {
        called += 1;
        true
    });
    assert_eq!(called, 2, "a pixel past the depths is drawn");
    depths.reset(4, 2);
    assert_eq!(depths, Depths::new(4, 2));
}

#[test]
fn a_moved_plane_has_at_each_pixel_the_depth_the_plane_had_that_far_back() {
    let plane = Plane::through(&[corner(0, 0, 0), corner(40, 0, 400), corner(0, 30, 900)]);
    let moved = plane.moved(13, -7);
    for (x, y) in [(0, 0), (5, 9), (20, 20), (39, 1)] {
        assert_eq!(moved.at(x + 13, y - 7), plane.at(x, y), "({x}, {y})");
    }
}
