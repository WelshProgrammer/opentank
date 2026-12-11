use tt_formats::panel::Place as Spot;
use tt_world::local::keys::{KeyCode, Modifiers};
use tt_world::local::panel::{BarTank, Length, PartBar};

use super::*;

const WIDTH: u16 = 168;
const HEIGHT: u16 = 480;

fn pixels(len: usize, value: u8) -> &'static [u8] {
    vec![value; len].leak()
}

fn spot(x: u16, y: u16, w: u16, h: u16) -> Spot {
    Spot { x, y, w, h }
}

/// An item of one colour per frame given, frame f filled with `colours[f]`.
fn item(number: u8, place: Spot, colours: &[(usize, u8)]) -> Item<'static> {
    let mut frames = [None; 6];
    for (frame, colour) in colours {
        frames[*frame] = Some(pixels(place.area(), *colour));
    }
    let ids = if number < 6 {
        [u16::from(number) + 2, 0, 0, 0, 0]
    } else {
        [0; 5]
    };
    Item {
        number,
        hidden: false,
        place,
        ids,
        frames,
    }
}

/// A panel whose picture is all 1, with a button for groups 0 and 1 (frames of 20 and 21,
/// 22 and 23), the picture window's items, and the gauges' items.
fn art() -> &'static EraPanel<'static> {
    let border = |place: Spot, colour: u8| Picture {
        place,
        pixels: pixels(place.area(), colour),
    };
    let mut flagged = item(10, spot(0, 0, 4, 4), &[(0, 99)]);
    flagged.hidden = true;
    let mut fill = vec![0; 6 * 100];
    for (row, line) in fill.chunks_mut(6).enumerate() {
        line.fill(u8::try_from(100 + row).unwrap());
    }
    let mut hopper = item(46, spot(13, 253, 6, 100), &[]);
    hopper.frames[0] = Some(fill.leak());
    let panel = EraPanel {
        version: 4,
        picture: border(spot(0, 0, WIDTH, HEIGHT), 1),
        borders_shown: vec![border(spot(168, 0, 472, 8), 7)],
        borders_hidden: vec![border(spot(0, 0, 640, 8), 8)],
        shadow: [92, 5, 3],
        back: vec![
            item(12, spot(45, 247, 80, 200), &[(0, 30), (2, 33)]),
            item(23, spot(50, 50, 40, 4), &[(0, 34)]),
            item(45, spot(9, 217, 15, 219), &[(0, 31)]),
            item(49, spot(12, 155, 137, 18), &[(0, 32)]),
        ],
        front: vec![
            item(0, spot(10, 180, 4, 4), &[(0, 20), (2, 21)]),
            item(1, spot(20, 180, 4, 4), &[(0, 22), (2, 23)]),
            flagged,
            item(13, spot(45, 247, 48, 200), &[(0, 40)]),
            item(17, spot(148, 253, 6, 100), &[(0, 41)]),
            hopper,
            item(47, spot(9, 245, 15, 15), &[(0, 42)]),
            item(50, spot(15, 157, 128, 12), &[(0, 43)]),
            item(51, spot(12, 155, 16, 18), &[(0, 44)]),
            item(56, spot(109, 247, 12, 200), &[(0, 45)]),
            item(57, spot(109, 247, 12, 200), &[(0, 46)]),
        ],
    };
    Box::leak(Box::new(panel))
}

const FLYING: Crane = Crane {
    flyer: true,
    holding: false,
};

fn flying() -> Look {
    Look {
        crane: FLYING,
        ..Look::default()
    }
}

fn pixel(panel: &Panel<'_>, x: usize, y: usize) -> u8 {
    panel.picture()[y * usize::from(WIDTH) + x]
}

fn key(code: KeyCode) -> Taken {
    Taken {
        code,
        modifiers: Modifiers::empty(),
    }
}

#[test]
fn the_set_up_draws_every_item_but_the_flagged_the_window_and_the_hidden_gauges() {
    let panel = Panel::set_up(art(), false, FLYING);
    assert!(panel.is_shown());
    assert_eq!(
        pixel(&panel, 50, 300),
        30,
        "`item::WINDOW_BUTTON`, from the back list"
    );
    assert_eq!(pixel(&panel, 10, 180), 21, "group 0's button is down");
    assert_eq!(pixel(&panel, 20, 180), 22, "group 1's is up");
    assert_eq!(
        pixel(&panel, 0, 0),
        1,
        "`item::WIN_BANNER` is flagged and never drawn"
    );
    assert_eq!(
        pixel(&panel, 100, 300),
        30,
        "`item::WINDOW` draws nothing over `item::WINDOW_BUTTON`"
    );
    assert_eq!(
        pixel(&panel, 110, 300),
        30,
        "`item::STOCK_FILL` and `item::STOCK_BACK` are set not to draw"
    );
    assert_eq!(pixel(&panel, 100, 160), 32, "and `item::SLIDER_FILL` too");
    assert_eq!(
        pixel(&panel, 13, 300),
        31,
        "and item 46, whose record has no pixels yet"
    );
}

#[test]
fn without_a_flyer_nothing_is_drawn() {
    let panel = Panel::set_up(art(), false, Crane::default());
    assert_eq!(pixel(&panel, 50, 300), 1);
}

#[test]
fn with_a_part_o_matic_the_stock_gauge_takes_the_picture_windows_place() {
    let panel = Panel::set_up(art(), true, FLYING);
    assert_eq!(
        pixel(&panel, 110, 300),
        46,
        "`item::STOCK_BACK` is drawn, and the stock of 0 fills none"
    );
}

#[test]
fn a_group_key_presses_its_button_and_the_one_before_comes_back_up() {
    let mut panel = Panel::set_up(art(), false, FLYING);
    assert_eq!(panel.find_button(Some(key(KeyCode::Group(1)))), Some(1));
    panel.draw_marked(&flying());
    assert_eq!(pixel(&panel, 20, 180), 23);
    assert_eq!(panel.find_button(Some(key(KeyCode::Space))), None);
    panel.draw_marked(&flying());
    assert_eq!(
        pixel(&panel, 20, 180),
        22,
        "not the group shown, so it comes back up"
    );
    let shift = Some(Taken {
        code: KeyCode::Group(1),
        modifiers: Modifiers::SHIFT,
    });
    assert_eq!(
        panel.find_button(shift),
        None,
        "the ids hold the codes with no modifier"
    );

    panel.swap_buttons(1, 0);
    panel.group = 1;
    panel.draw_marked(&flying());
    assert_eq!((pixel(&panel, 10, 180), pixel(&panel, 20, 180)), (20, 23));
}

#[test]
fn a_group_pressed_is_shown_with_its_button_down_and_given_to_the_world() {
    let mut panel = Panel::set_up(art(), false, FLYING);
    assert_eq!(panel.press(Some(key(KeyCode::Group(1)))), Group::new(1));
    assert_eq!(panel.group(), 1);
    panel.draw_marked(&flying());
    assert_eq!((pixel(&panel, 10, 180), pixel(&panel, 20, 180)), (20, 23));
    assert_eq!(panel.press(Some(key(KeyCode::Space))), None);
    assert_eq!(panel.group(), 1, "no group pressed leaves the group shown");
}

#[test]
fn a_loaded_view_presses_its_groups_button_and_switches_the_lower_part_as_tab_does() {
    let mut panel = Panel::set_up(art(), false, FLYING);
    let view = PanelState {
        shown: true,
        group: Group::new(1).unwrap(),
        machine: true,
        ..PanelState::default()
    };
    panel.set_view(view, Pointing::default(), 0);
    panel.redraw(&flying(), None);
    assert_eq!((panel.shown, panel.group, panel.machine), (true, 1, true));
    assert_eq!(
        (pixel(&panel, 10, 180), pixel(&panel, 20, 180)),
        (20, 23),
        "group 1's button is down and group 0's up"
    );
    assert_eq!(
        pixel(&panel, 110, 300),
        46,
        "`item::STOCK_BACK` takes the window's place"
    );

    panel.set_view(
        PanelState {
            machine: false,
            ..view
        },
        Pointing::default(),
        0,
    );
    panel.redraw(&flying(), None);
    assert_eq!(pixel(&panel, 110, 300), 30, "`item::WINDOW_BUTTON` is back");
    assert_eq!(pixel(&panel, 20, 180), 23, "group 1's button stays down");
}

#[test]
fn the_hopper_gauge_shows_the_fill_from_the_strengths_share_down_with_its_marker_on_top() {
    let mut panel = Panel::set_up(art(), false, FLYING);
    panel.call(PanelCall::Hopper(3_072), Pointing::default());
    assert_eq!(panel.hopper.y, 253 + 50);
    assert_eq!(panel.hopper.h, 50);
    assert_eq!(panel.place(item::HOPPER_MARK).unwrap().1.y, 253 + 50 - 7);
    panel.draw_marked(&flying());
    assert_eq!(
        pixel(&panel, 13, 311),
        158,
        "row 58 of item 46's frame, below item 47"
    );
    assert_eq!(pixel(&panel, 13, 352), 199);
    assert_eq!(pixel(&panel, 10, 296), 42, "item 47 over the top of the fill");
}

#[test]
fn the_slider_moves_its_marker_by_the_change_in_its_place() {
    let mut panel = Panel::set_up(art(), false, FLYING);
    panel.call(PanelCall::Slider(200), Pointing::default());
    assert_eq!(panel.place(item::SLIDER_MARK).unwrap().1.x, 12 + 64);
    panel.call(PanelCall::Slider(200), Pointing::default());
    assert_eq!(
        panel.place(item::SLIDER_MARK).unwrap().1.x,
        12 + 64,
        "no change, no move"
    );
    panel.draw_marked(&flying());
    assert_eq!(pixel(&panel, 77, 160), 44);
}

#[test]
fn the_sliders_marker_stays_drawn_on_the_steps_after_a_move() {
    let mut panel = Panel::set_up(art(), false, FLYING);
    panel.call(PanelCall::Slider(200), Pointing::default());
    for step in 0..3 {
        panel.draw_marked(&flying());
        assert_eq!(pixel(&panel, 77, 160), 44, "step {step}");
        assert!(!panel.flags.contains(PanelFlags::SLIDER));
    }
    panel.call(PanelCall::Slider(100), Pointing::default());
    panel.draw_marked(&flying());
    assert_eq!(pixel(&panel, 45, 160), 44, "the marker at its new place");
    assert_eq!(pixel(&panel, 77, 160), 32, "the back over its old place");
}

#[test]
fn the_screen_shows_the_panel_and_its_border_or_the_border_alone() {
    let mut panel = Panel::set_up(art(), false, FLYING);
    let mut surface = Surface::game();
    surface.clear(5);
    panel.draw(&mut surface);
    let width = usize::from(surface.width());
    let at = |surface: &Surface, x: usize, y: usize| surface.pixels()[(36 + y) * width + 48 + x];
    assert_eq!(at(&surface, 50, 300), 30, "the panel's picture");
    assert_eq!(at(&surface, 200, 4), 7, "the border with the panel");
    assert_eq!(at(&surface, 635, 100), 0, "outside the map view is cleared");
    assert_eq!(at(&surface, 200, 100), 5, "the map view is left alone");

    panel.shown = false;
    surface.clear(5);
    panel.draw(&mut surface);
    assert_eq!(at(&surface, 4, 4), 8, "the border without the panel");
    assert_eq!(at(&surface, 50, 300), 5, "the map view reaches column 8");
    assert_eq!(at(&surface, 4, 300), 0);
}

#[test]
fn in_a_larger_picture_the_panel_is_centred_down_its_left_edge_and_the_border_reaches_the_edges() {
    let panel = Panel::set_up(art(), false, FLYING);
    let layout = Layout::new(960, 540);
    let mut surface = layout.surface();
    surface.clear(5);
    panel.draw(&mut surface);
    let width = usize::from(surface.width());
    let at = |x: usize, y: usize| surface.pixels()[(36 + y) * width + 48 + x];
    assert_eq!(at(50, 300 + 30), 30, "the panel's picture 30 rows down");
    assert_eq!(at(50, 10), 0, "above the panel is cleared");
    assert_eq!(at(50, 525), 0, "and below it");
    assert_eq!(at(200, 4), 7, "the border's start");
    assert_eq!(at(955, 4), 7, "the border stretched to the right edge");
    assert_eq!(at(955, 100), 0, "outside the map view is cleared");
    assert_eq!(at(900, 500), 5, "the map view reaches 8 short of the edges");
    assert_eq!(at(900, 532), 0);
}

#[test]
fn a_stretched_border_keeps_its_ends_and_repeats_its_middle() {
    let places: Vec<usize> = (0..9).map(|at| stretched(at, 5, 9)).collect();
    assert_eq!(places, [0, 1, 2, 2, 2, 2, 2, 3, 4]);
    let same: Vec<usize> = (0..5).map(|at| stretched(at, 5, 5)).collect();
    assert_eq!(same, [0, 1, 2, 3, 4]);
}

#[test]
fn a_refresh_with_a_chosen_tank_presses_the_window_button_and_its_bars_take_the_groups_colours() {
    let mut panel = Panel::set_up(art(), false, FLYING);
    let pointing = Pointing {
        object: true,
        chosen: true,
        tank: Some(BarTank::Owned(2)),
    };
    panel.call(PanelCall::Refresh, pointing);
    assert!(panel.flags.contains(PanelFlags::BUTTON));
    let parts = vec![
        PartBar {
            strength: 512,
            halved: false,
        },
        PartBar {
            strength: 2_048,
            halved: true,
        },
    ];
    let look = Look {
        crane: FLYING,
        pointed: true,
        bars: Some(Bars::Parts(parts)),
    };
    panel.draw_marked(&look);
    assert_eq!(
        pixel(&panel, 100, 260),
        33,
        "`item::WINDOW_BUTTON` shows frame 2 under the window"
    );
    assert_eq!(
        pixel(&panel, 50, 300),
        113,
        "the window, filled from an empty surface"
    );
    assert_eq!(
        [
            pixel(&panel, 50, 227),
            pixel(&panel, 69, 230),
            pixel(&panel, 70, 227),
            pixel(&panel, 89, 227)
        ],
        [114, 114, 124, 124],
        "part 0: 23 rows above `item::WINDOW`'s 200, 20 of 40 full"
    );
    assert_eq!(pixel(&panel, 90, 227), 1);
    assert_eq!(
        [
            pixel(&panel, 50, 209),
            pixel(&panel, 89, 209),
            pixel(&panel, 50, 213)
        ],
        [114, 114, 1],
        "part 1, 41 rows up: 80 full past a half bar of 20 that draws no empty colour"
    );
}

#[test]
fn a_picked_object_shows_the_button_down_unchosen_and_one_bar_in_its_own_colours() {
    let mut panel = Panel::set_up(art(), false, FLYING);
    let pointing = Pointing {
        object: true,
        chosen: false,
        tank: None,
    };
    panel.call(PanelCall::Picked, pointing);
    let look = Look {
        crane: FLYING,
        pointed: true,
        bars: Some(Bars::One(Length::OutOf1024(256))),
    };
    panel.draw_marked(&look);
    assert_eq!(pixel(&panel, 100, 260), 33);
    assert_eq!(
        [
            pixel(&panel, 50, 225),
            pixel(&panel, 59, 225),
            pixel(&panel, 60, 225),
            pixel(&panel, 89, 228)
        ],
        [193, 193, 102, 102],
        "25 rows up, a quarter full"
    );

    panel.call(PanelCall::Refresh, Pointing::default());
    panel.draw_marked(&flying());
    assert_eq!(
        pixel(&panel, 100, 260),
        30,
        "with no object the button comes back up"
    );
    assert!(!panel.flags.contains(PanelFlags::BUTTON));
}

#[test]
fn the_part_o_matic_fills_the_window_in_place_of_the_object() {
    let panel = Panel::set_up(art(), true, FLYING);
    assert!(panel.window.iter().all(|pixel| *pixel == 113));
    assert_eq!(pixel(&panel, 50, 300), 113);
}

#[test]
fn bar_colours_read_on_past_the_two_tables_for_other_players_and_a_tank_on_no_chain() {
    let mut panel = Panel::set_up(art(), false, FLYING);
    let colours = |panel: &mut Panel<'_>, tank| {
        panel.call(
            PanelCall::Refresh,
            Pointing {
                object: true,
                chosen: false,
                tank: Some(tank),
            },
        );
        (panel.bar.empty, panel.bar.full)
    };
    assert_eq!(colours(&mut panel, BarTank::Owned(6)), (110, 105));
    assert_eq!(colours(&mut panel, BarTank::Owned(13)), (78, 85));
    assert_eq!(colours(&mut panel, BarTank::Owned(20)), (147, 138));
    assert_eq!(colours(&mut panel, BarTank::Owned(27)), (66, 69));
    assert_eq!(colours(&mut panel, BarTank::Owned(255)), (111, 110));
    assert_eq!(colours(&mut panel, BarTank::Nobodys), (78, 85));
}

#[test]
fn the_window_takes_the_models_column_with_255_turned_to_0() {
    let mut panel = Panel::set_up(art(), false, FLYING);
    panel.stand.fill(20);
    panel.shade_window();
    let (w, _) = panel.size(item::WINDOW);
    let w = usize::try_from(w).unwrap();
    assert_eq!((panel.window[0], panel.window[19], panel.window[20]), (0, 0, 113));
    assert_eq!(panel.window[199 * w + 19], 0, "down the column's 200 rows");
}
