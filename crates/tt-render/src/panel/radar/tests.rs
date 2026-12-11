use super::*;
use tt_world::{DotKind, Player};

fn dots() -> DotPictures<'static> {
    let items: Vec<&'static [u8]> = DotPictures::SIZES
        .iter()
        .enumerate()
        .map(|(size, (width, height))| &*vec![u8::try_from(size + 1).unwrap(); width * height].leak())
        .collect();
    DotPictures::read(items.into_iter()).unwrap()
}

fn points(value: i32) -> Fixed {
    Fixed(value << 16)
}

#[test]
fn the_window_is_the_whole_map_at_the_first_zoom_and_stays_inside_it_closer() {
    let whole = Window::about((points(63), points(63)), 127, ZOOM_ONE);
    assert_eq!(whole.texels(), [64, 64, 190, 190]);
    let corner = Window::about((points(0), points(-5)), 127, ZOOM_ONE);
    assert_eq!(corner.texels(), [64, 64, 190, 190], "moved back inside");
    let closer = Window::about((points(100), points(64)), 127, 2 * ZOOM_ONE);
    assert_eq!(
        (closer.u0, closer.u1),
        (127 << 16, 190 << 16),
        "half of 31.5, moved down by 5.5"
    );
    assert_eq!(
        (closer.v0, closer.v1),
        ((96 << 16) + 32_768, (159 << 16) + 32_768)
    );
}

#[test]
fn a_dot_goes_through_the_window_onto_the_diamond() {
    let radar = Radar::bare(dots(), vec![0; PAGE * PAGE], (127, 127));
    let whole = Window::about((points(63), points(63)), 127, ZOOM_ONE);
    let place = |x, z| {
        radar.place(
            Dot {
                kind: DotKind::Ungrouped(Player::new(0)),
                x,
                z,
            },
            whole,
        )
    };
    assert_eq!(place(0, 0), Some((72, 0)), "the top corner, surface (128, 44)");
    assert_eq!(place(126, 0), Some((144, 72)), "the right corner");
    assert_eq!(
        place(0, 126),
        Some((1, 72)),
        "the left corner: −71.5 toward 0 gives −71"
    );
    assert_eq!(
        place(200, 200),
        Some((72, 144)),
        "held to the map: the bottom corner"
    );
    let closer = Window::about((points(100), points(64)), 127, 2 * ZOOM_ONE);
    assert_eq!(place_in(&radar, (10, 64), closer), None, "left of the window");
}

fn place_in(radar: &Radar<'_>, (x, z): (i32, i32), window: Window) -> Option<(i32, i32)> {
    radar.place(
        Dot {
            kind: DotKind::Ungrouped(Player::new(0)),
            x,
            z,
        },
        window,
    )
}

#[test]
fn the_dots_grow_a_size_for_each_39_322_of_zoom() {
    let mut radar = Radar::bare(dots(), vec![0; PAGE * PAGE], (127, 127));
    let mut sizes = vec![radar.size()];
    for _ in 0..16 {
        radar.zoom(true);
        sizes.push(radar.size());
    }
    assert_eq!(radar.zoom, ZOOM_MOST, "held to the most");
    assert_eq!(sizes, [0, 0, 0, 0, 0, 1, 1, 1, 1, 1, 2, 2, 2, 2, 2, 3, 3]);
}

#[test]
fn a_dot_is_cut_from_its_sizes_picture_about_its_place() {
    let mut radar = Radar::bare(dots(), vec![0; PAGE * PAGE], (127, 127));
    let whole = Window::about((points(63), points(63)), 127, ZOOM_ONE);
    radar.draw_dot(
        Dot {
            kind: DotKind::Flyer(Player::new(0)),
            x: 0,
            z: 0,
        },
        whole,
    );
    let width = usize::from(radar.surface.width());
    let at = |x: usize, y: usize| radar.surface.pixels()[y * width + x];
    assert_eq!(
        (at(118, 34), at(137, 53), at(117, 34), at(138, 53)),
        (1, 1, 0, 0),
        "20 by 20 about (128, 44)"
    );
    radar.draw_dot(
        Dot {
            kind: DotKind::NoChain,
            x: 0,
            z: 0,
        },
        whole,
    );
    radar.draw_dot(
        Dot {
            kind: DotKind::Ungrouped(Player::new(0)),
            x: 60,
            z: 60,
        },
        whole,
    );
}

#[test]
fn the_eye_is_the_keyboard_players_flyer_dot_at_the_first_zoom_alone() {
    let mut radar = Radar::bare(dots(), vec![0; PAGE * PAGE], (127, 127));
    let eye = radar.eye_dot((points(3), points(1))).unwrap();
    assert_eq!((eye.kind.number(), eye.x, eye.z), (8, 3, 1));
    radar.zoom(true);
    assert_eq!(radar.eye_dot((points(3), points(1))), None);
}

#[test]
fn only_the_diamond_reaches_the_screen_once_drawn() {
    let mut radar = Radar::bare(dots(), vec![0; PAGE * PAGE], (127, 127));
    radar.surface.clear(9);
    let mut screen = Surface::game();
    radar.draw(&mut screen, 0);
    let width = usize::from(screen.width());
    let at = |screen: &Surface, x: usize, y: usize| screen.pixels()[(36 + y) * width + 48 + x];
    assert_eq!(at(&screen, 80, 80), 0, "not before a redraw");
    radar.shown = true;
    radar.draw(&mut screen, 0);
    assert_eq!(
        (
            at(&screen, 79, 8),
            at(&screen, 80, 8),
            at(&screen, 78, 8),
            at(&screen, 81, 8)
        ),
        (9, 9, 0, 0)
    );
    assert_eq!(
        (
            at(&screen, 9, 80),
            at(&screen, 150, 80),
            at(&screen, 8, 80),
            at(&screen, 151, 80)
        ),
        (9, 9, 0, 0)
    );
    assert_eq!(
        (at(&screen, 79, 151), at(&screen, 80, 151)),
        (0, 0),
        "the last row is empty"
    );
}

#[test]
fn a_ramp_runs_from_its_first_colour_down_to_its_second() {
    let shown: Vec<[u8; 3]> = (0..=255).map(|red| [red, 0, 0]).collect();
    assert_eq!(ground::ramp(&shown, 2, ([252, 0, 0], [0, 0, 0])), [0, 126, 252]);
    assert_eq!(
        ground::ramp(&shown, 3, ([10, 0, 0], [0, 0, 0])),
        [0, 3, 6, 10],
        "6.67 and 3.33 cut"
    );
    assert_eq!(ground::ramp(&shown, 0, ([40, 0, 0], [0, 0, 0])), [40]);
}

#[test]
fn the_blur_mixes_each_byte_with_its_neighbours_on_its_line() {
    let shown: Vec<[u8; 3]> = (0..=255).map(|red| [red, 0, 0]).collect();
    let mut picture = vec![0; SIDE * SIDE];
    picture[1] = 40;
    ground::blur(&mut picture, &shown, (3, 3), false);
    assert_eq!(picture[..3], [10, 20, 10]);
    ground::blur(&mut picture, &shown, (3, 3), true);
    assert_eq!([picture[1], picture[SIDE + 1], picture[2 * SIDE + 1]], [15, 5, 0]);
}

#[test]
fn the_squares_are_taken_row_by_row_of_z_with_x_inside() {
    let order: Vec<_> = ground::squares(4, 3).collect();
    assert_eq!(order, [(0, 0), (1, 0), (2, 0), (0, 1), (1, 1), (2, 1)]);
}

#[test]
fn the_named_flags_of_the_polygon_are_fill_6() {
    assert_eq!(FLAGS.bits(), 6);
}
