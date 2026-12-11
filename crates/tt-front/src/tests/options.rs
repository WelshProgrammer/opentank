use super::*;

/// A pointer off every item.
const AWAY: (i32, i32) = (600, 100);

/// The key codes of Escape, Enter and the arrows.
const ESCAPE_KEY: u16 = 1;
const ENTER: u16 = 28;
const UP: u16 = 72;
const LEFT: u16 = 75;
const RIGHT: u16 = 77;
const DOWN: u16 = 80;

fn choice(name: &str, values: &[&str], chosen: usize) -> Choice {
    Choice {
        name: name.to_owned(),
        values: values.iter().map(|value| (*value).to_owned()).collect(),
        chosen,
        help: "A".to_owned(),
    }
}

/// The front end on the game options, opened from the main menu, with a speed choice in
/// the left column's third row, a spare place, and a two-way choice at the right column's
/// top.
fn options() -> FrontEnd<'static> {
    let mut front = front();
    front.set_choices(vec![
        Some(choice("SPEED", &["SLOW", "NORMAL", "FAST"], 1)),
        None,
        None,
        Some(choice("FULL SCREEN", &["OFF", "ON"], 0)),
    ]);
    click(&mut front, (91, 11), 20);
    assert_eq!(front.screen(), Screen::GameOptions);
    front.take_requests();
    front
}

const OPTION_BOX: u16 = *id::OPTION_BOXES.start();

fn knob(front: &FrontEnd<'_>) -> u16 {
    front
        .items
        .iter()
        .find(|item| item.id == MUSIC_KNOB)
        .unwrap()
        .place
        .x
}

#[test]
fn the_sound_options_button_opens_the_game_options_made_of_the_disc_s_pieces() {
    let mut front = front();
    pass(&mut front, (91, 11), false, 20);
    pass(&mut front, (91, 11), false, 40);
    assert_eq!(
        pixel(&mut front, (101, 401)),
        7,
        "the status bar names the game options"
    );
    let mut front = options();
    assert_eq!(pixel(&mut front, (319, 162)), 7, "the title under the animation");
    let at = |id: u16| {
        front
            .items
            .iter()
            .find(|item| item.id == id)
            .map(|item| item.place)
    };
    assert_eq!(
        at(MUSIC_KNOB).map(|place| place.y),
        Some(196),
        "the music's slider moves down"
    );
    assert_eq!(
        at(id::SOUND_OPTIONS_EXIT).map(|place| (place.x, place.y, place.w)),
        Some((303, 380, 34))
    );
    assert_eq!(at(OPTION_BOX).map(|place| (place.x, place.y)), Some((44, 287)));
    assert_eq!(
        at(OPTION_BOX + 2).map(|place| (place.x, place.y)),
        Some((44, 335))
    );
    assert_eq!(at(OPTION_BOX + 3), None, "a spare place has no box");
    assert_eq!(
        at(OPTION_BOX + 5).map(|place| (place.x, place.y)),
        Some((340, 287))
    );
    assert_eq!(pixel(&mut front, (45, 288)), fill(FIRST_LOAD_SLOT, 0));
    click(&mut front, (310, 390), 100);
    assert_eq!(front.screen(), Screen::MainMenu);
    assert_eq!(front.take_requests().last(), Some(&Request::WriteSettings));
}

#[test]
fn a_slider_moves_in_even_steps_of_5_and_a_click_or_a_drag_takes_the_nearest() {
    let mut front = options();
    assert_eq!(knob(&front), 342);
    click(&mut front, (140, 200), 100);
    assert_eq!((knob(&front), front.volumes().0), (332, 70), "down");
    assert!(front.take_requests().contains(&Request::MusicVolume(70)));
    click(&mut front, (470, 200), 200);
    click(&mut front, (470, 200), 300);
    assert_eq!((knob(&front), front.volumes().0), (352, 80), "up twice");
    pass(&mut front, (381, 200), false, 400);
    pass(&mut front, (381, 200), true, 420);
    pass(&mut front, (370, 200), true, 440);
    assert_eq!((knob(&front), front.volumes().0), (342, 75), "dragged");
    pass(&mut front, (370, 200), false, 460);
    click(&mut front, (200, 215), 500);
    assert_eq!(
        (knob(&front), front.volumes().0),
        (186, 0),
        "a click near the left end"
    );
    click(&mut front, (452, 215), 600);
    assert_eq!(front.volumes().0, 100);
    click(&mut front, (470, 200), 700);
    assert_eq!((knob(&front), front.volumes().0), (394, 100), "held at 100");
    assert_eq!(pixel(&mut front, (190, 200)), fill(MUSIC_TRACK, 0));
    assert_eq!(pixel(&mut front, (400, 200)), fill(MUSIC_KNOB, 0));
}

#[test]
fn a_box_steps_on_with_a_click_and_back_with_a_right_click_round_its_values() {
    let mut front = options();
    click(&mut front, (50, 340), 100);
    assert_eq!(
        front.take_requests().last(),
        Some(&Request::Choose { choice: 0, value: 2 })
    );
    click(&mut front, (50, 340), 200);
    assert_eq!(
        front.take_requests().last(),
        Some(&Request::Choose { choice: 0, value: 0 })
    );
    pass(&mut front, (50, 340), false, 300);
    let right = |front: &mut FrontEnd<'_>, held, now| {
        front.pass(
            Input {
                pointer: (50, 340),
                right: held,
                ..Input::default()
            },
            &mut || None,
            now,
        )
    };
    right(&mut front, true, 320);
    right(&mut front, false, 340);
    assert_eq!(
        front.take_requests().last(),
        Some(&Request::Choose { choice: 0, value: 2 })
    );
    click(&mut front, (50, 290), 400);
    assert_eq!(front.take_requests().last(), Some(&Request::MusicOn(false)));
    assert_eq!(front.sound_switches(), (false, true));
    front.set_chosen(3, 1);
    click(&mut front, (350, 290), 500);
    assert_eq!(
        front.take_requests().last(),
        Some(&Request::Choose { choice: 3, value: 0 })
    );
}

#[test]
fn the_keys_move_the_focus_and_step_what_has_it() {
    let mut front = options();
    let mut now = 100;
    let mut key = |front: &mut FrontEnd<'_>, code| {
        now += 20;
        key_pass(front, AWAY, code, now);
        front.take_requests()
    };
    key(&mut front, DOWN);
    assert_eq!(front.hovered.map(|index| front.items[index].id), Some(MUSIC_KNOB));
    assert!(key(&mut front, RIGHT).contains(&Request::MusicVolume(80)));
    assert!(key(&mut front, LEFT).contains(&Request::MusicVolume(75)));
    key(&mut front, DOWN);
    assert_eq!(key(&mut front, ENTER).last(), Some(&Request::MusicOn(false)));
    assert_eq!(key(&mut front, RIGHT).last(), Some(&Request::MusicOn(true)));
    assert_eq!(key(&mut front, RIGHT), [], "held at the last value");
    key(&mut front, DOWN);
    key(&mut front, DOWN);
    assert_eq!(
        key(&mut front, LEFT).last(),
        Some(&Request::Choose { choice: 0, value: 0 })
    );
    assert_eq!(key(&mut front, LEFT), []);
    key(&mut front, DOWN);
    key(&mut front, DOWN);
    key(&mut front, DOWN);
    assert_eq!(
        front.hovered.map(|index| front.items[index].id),
        Some(id::SOUND_OPTIONS_EXIT)
    );
    key(&mut front, UP);
    assert_eq!(front.hovered.map(|index| front.items[index].id), Some(405));
    key(&mut front, DOWN);
    assert_eq!(key(&mut front, ENTER).last(), Some(&Request::WriteSettings));
    assert_eq!(front.screen(), Screen::MainMenu);

    let mut front = options();
    key_pass(&mut front, AWAY, ESCAPE_KEY, 2_000);
    assert_eq!(front.screen(), Screen::MainMenu, "Escape leaves");
    assert_eq!(front.take_requests().last(), Some(&Request::WriteSettings));
}

#[test]
fn the_options_opened_on_their_own_start_no_music_set_no_volume_and_close() {
    let mut front = FrontEnd::options(assets(), palette(), CONFIG, Vec::new(), 0);
    assert_eq!(front.screen(), Screen::GameOptions);
    let requests = front.take_requests();
    assert!(!requests.iter().any(|request| matches!(
        request,
        Request::Music(_) | Request::MusicVolume(_) | Request::EffectsVolume(_)
    )));
    assert_eq!(
        front
            .items
            .iter()
            .filter(|item| item.kind == ItemKind::Choice)
            .count(),
        2
    );
    assert_eq!(pass(&mut front, (310, 390), true, 20), Outcome::Stay);
    assert_eq!(pass(&mut front, (310, 390), false, 40), Outcome::Close);
    assert_eq!(front.take_requests().last(), Some(&Request::WriteSettings));
}

#[test]
fn the_game_options_leave_no_cursor_behind() {
    let mut front = options();
    solid_cursor(&mut front);
    let path = [
        (300, 190),
        (480, 190),
        (150, 190),
        (290, 190),
        (200, 300),
        (300, 190),
    ];
    let mut now = walk(&mut front, &path, 100);
    click(&mut front, (150, 190), now);
    now = walk(&mut front, &[(150, 190), (480, 190)], now + 40);
    walk(&mut front, &[AWAY], now);
    assert_eq!(trail(&mut front), 0);
}

#[test]
fn a_knobs_colour_0_shows_the_track_through_it_however_it_is_drawn() {
    let mut front = options();
    let knob = front.items.iter().position(|item| item.id == MUSIC_KNOB).unwrap();
    let place = front.items[knob].place;
    let (w, h) = (usize::from(place.w), usize::from(place.h));
    let hollow = |colour: u8| {
        let pixels: Vec<u8> = (0..w * h)
            .map(|at| if at % w == 0 { 0 } else { colour })
            .collect();
        Some(leak(pixels))
    };
    front.items[knob].pictures = vec![hollow(fill(MUSIC_KNOB, 0)), hollow(fill(MUSIC_KNOB, 1))];
    let edge = (usize::from(place.x), usize::from(place.y) + h / 2);
    let inside = (edge.0 + 1, edge.1);
    let on = (i32::from(place.x) + 20, i32::from(place.y) + 20);
    front.draw_sliders();
    assert_eq!(pixel(&mut front, edge), fill(MUSIC_TRACK, 0), "the slider drawn");
    assert_eq!(pixel(&mut front, inside), fill(MUSIC_KNOB, 0));
    pass(&mut front, on, false, 200);
    assert_eq!(pixel(&mut front, edge), fill(MUSIC_TRACK, 0), "lit");
    assert_eq!(pixel(&mut front, inside), fill(MUSIC_KNOB, 1));
    pass(&mut front, AWAY, false, 220);
    assert_eq!(pixel(&mut front, edge), fill(MUSIC_TRACK, 0), "put back");
    assert_eq!(pixel(&mut front, inside), fill(MUSIC_KNOB, 0));
    key_pass(&mut front, AWAY, DOWN, 240);
    key_pass(&mut front, AWAY, LEFT, 260);
    assert_eq!(front.hovered, Some(knob));
    let place = front.items[knob].place;
    let edge = (usize::from(place.x), usize::from(place.y) + h / 2);
    assert_eq!(pixel(&mut front, edge), fill(MUSIC_TRACK, 0), "moved by a key");
    assert_eq!(pixel(&mut front, (edge.0 + 1, edge.1)), fill(MUSIC_KNOB, 1));
}

#[test]
fn every_item_of_the_game_options_is_drawn_again_as_the_pointer_leaves_it() {
    let mut front = options();
    hover_each_and_compare(&mut front, AWAY, 100);
}

#[test]
fn a_box_on_the_plain_blue_leaves_out_the_dark_outside_its_rim_and_keeps_its_dark_inside() {
    const RIM: u8 = 2;
    const LIT_RIM: u8 = 5;
    const DARK: u8 = 3;
    const DARKER: u8 = 4;
    const PLAIN: u8 = 200;
    let (w, h) = (256, 20);
    let picture = |rim: u8, inside: u8, outside: u8| {
        let pixels: Vec<u8> = (0..w * h)
            .map(|at| {
                let (x, y) = (at % w, at / w);
                let ring = |at: usize, side: usize| at == 2 || at == side - 3;
                let within = |at: usize, side: usize| (2..side - 2).contains(&at);
                if (ring(x, w) && within(y, h)) || (ring(y, h) && within(x, w)) {
                    rim
                } else if within(x, w) && within(y, h) {
                    inside
                } else {
                    outside
                }
            })
            .collect();
        Some(leak(pixels))
    };
    let mut assets = assets();
    let slot = assets.screens[Screen::Load.index()].as_mut().unwrap();
    let slot = slot
        .front
        .iter_mut()
        .find(|item| item.id == FIRST_LOAD_SLOT)
        .unwrap();
    slot.pictures = vec![picture(RIM, DARK, DARK), picture(LIT_RIM, DARKER, 0)];
    let mut palette = palette();
    palette[usize::from(RIM)] = [200, 0, 0];
    palette[usize::from(LIT_RIM)] = [200, 200, 0];
    palette[usize::from(DARK)] = [0, 8, 16];
    palette[usize::from(DARKER)] = [0, 0, 8];
    palette[usize::from(PLAIN)] = [0, 64, 112];
    let mut front = FrontEnd::new(assets, palette, CONFIG, Box::new(Files::default()), 0);
    click(&mut front, (91, 11), 20);
    assert_eq!(front.screen(), Screen::GameOptions);
    let (left, top) = (44, 287);
    let outside: Vec<(usize, usize)> = (0..w * h)
        .map(|at| (at % w, at / w))
        .filter(|&(x, y)| x < 2 || x >= w - 2 || y < 2 || y >= h - 2)
        .collect();
    let check = |front: &mut FrontEnd<'_>, inside: u8, when: &str| {
        let shown: Vec<u8> = outside
            .iter()
            .map(|&(x, y)| pixel(front, (left + x, top + y)))
            .collect();
        assert!(
            shown.iter().all(|&colour| colour == PLAIN),
            "{when}: the outside shows the blue"
        );
        assert_eq!(
            pixel(front, (left + 6, top + 6)),
            inside,
            "{when}: the inside stays dark"
        );
        assert_eq!(
            pixel(front, (left + 2, top + 6)),
            if inside == DARK { RIM } else { LIT_RIM }
        );
    };
    check(&mut front, DARK, "composed");
    pass(&mut front, (60, 296), false, 200);
    check(&mut front, DARKER, "hovered");
    pass(&mut front, AWAY, false, 220);
    check(&mut front, DARK, "put back");
    click(&mut front, (60, 296), 300);
    pass(&mut front, AWAY, false, 400);
    check(&mut front, DARK, "redrawn with its new value");
}
