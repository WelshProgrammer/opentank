//! A frame drawn into a picture larger than the original's.

use super::*;

/// A picture of 960 by 540, whose middle 640 by 480 lies 160 columns and 30 rows in.
fn larger() -> Layout {
    Layout::new(960, 540)
}

/// Draws `setup` at `view` into the picture of `layout`, in the depth order, and gives the
/// surface, what was counted and what the frame reports for the world.
fn drawn_in(setup: &Setup, view: ScreenPoint, layout: Layout) -> (Surface, Drawn, Vec<(u64, bool)>) {
    setup.stage(|art, world, _| {
        let mut surface = layout.surface();
        let mut frame = Frame::new(Order::Depth);
        let drawn = frame.draw(&mut surface, art, world, view);
        (surface, drawn, frame.on_screen().to_vec())
    })
}

fn two_objects() -> Setup {
    Setup::new(
        vec![(BOULDER, square(200))],
        vec![
            placed([4 * ONE, 0, 4 * ONE], false),
            placed([3 * ONE, 0, 5 * ONE], true),
        ],
    )
}

#[test]
fn a_larger_picture_shows_the_originals_in_its_middle_and_reports_the_same() {
    let setup = two_objects();
    let (original, _, reported) = drawn_in(&setup, VIEW, Layout::ORIGINAL);
    let (wide, _, wide_reported) = drawn_in(&setup, VIEW, larger());
    assert!(extent(&original, 216).is_some(), "the model is in the picture");
    for y in 0..480 {
        for x in 0..640 {
            assert_eq!(
                pixel(&wide, 48 + 160 + x, 36 + 30 + y),
                pixel(&original, 48 + x, 36 + y),
                "column {x} of row {y}"
            );
        }
    }
    assert_eq!(wide_reported, reported);
}

#[test]
fn an_object_only_the_larger_picture_holds_is_drawn_and_reported_as_the_original_sees_it() {
    let setup = Setup::new(
        vec![(BOULDER, square(200))],
        vec![placed([4 * ONE, 0, 4 * ONE], false)],
    );
    let aside = ScreenPoint {
        x: VIEW.x + 420,
        y: VIEW.y,
    };
    let (original, _, reported) = drawn_in(&setup, aside, Layout::ORIGINAL);
    let (wide, drawn, wide_reported) = drawn_in(&setup, aside, larger());
    assert_eq!(extent(&original, 216), None);
    assert_eq!(reported, [], "out of the original's view");
    assert_eq!(wide_reported, reported, "the world hears what the original sees");
    let [(left, right), _] = extent(&wide, 216).expect("the larger picture shows the model");
    assert!(48 + 30 < left && right < 48 + 160, "{left} to {right}");
    assert_eq!(drawn.models, 1);
}
