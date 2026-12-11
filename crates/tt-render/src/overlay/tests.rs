use super::*;
use crate::text::tests::font_items;
use tt_formats::font::Font;

fn overlay<'a>(table: &'a [u8], glyphs: &'a [u8], sheet: &'a [u8]) -> Overlay<'a> {
    let font = Font::parse(table, glyphs).unwrap();
    Overlay {
        fonts: Fonts::of([font.clone(), font.clone(), font.clone(), font]),
        sheets: [sheet; 3],
        status: ["PAUSE", "YOU WIN", "YOU LOSE", "", "", "PLAY AGAIN"]
            .map(units)
            .to_vec(),
        names: Names::default(),
    }
}

#[test]
fn the_clock_shows_hours_minutes_and_seconds_of_20_steps() {
    assert_eq!(clock_text(0), "00:00:00");
    assert_eq!(clock_text(20 * 3_725 + 19), "01:02:05");
    assert_eq!(clock_text(20 * 360_000), "100:00:00");
}

/// A view with the panel hidden.
const VIEW: MapView = MapView {
    at: ScreenPoint { x: 0, y: 0 },
    panel: false,
    picture: MapView::ORIGINAL,
};

#[test]
fn a_pop_up_is_drawn_at_its_points_screen_position_inside_the_view_test() {
    let view = MapView {
        at: ScreenPoint { x: 1_000, y: 500 },
        panel: false,
        picture: MapView::ORIGINAL,
    };
    let at = |x: i16, y: i16| ScreenPoint {
        x: 1_000 + x,
        y: 500 + y,
    };
    assert_eq!(placed(at(8, 8), view, 32), Some((56, 44)));
    assert_eq!(placed(at(7, 8), view, 32), None, "left of the border");
    assert_eq!(placed(at(606, 446), view, 32), Some((654, 482)));
    assert_eq!(placed(at(607, 8), view, 32), None, "ending on column 639");
    assert_eq!(placed(at(8, 447), view, 32), None, "ending on row 479");
    assert_eq!(placed(at(631, 8), view, 0), Some((679, 44)));
    assert_eq!(placed(at(632, 8), view, 0), None);
    let panel = MapView { panel: true, ..view };
    assert_eq!(placed(at(159, 8), panel, 0), None, "mode 4 starts at column 160");
    assert_eq!(placed(at(160, 8), panel, 0), Some((208, 44)));
}

#[test]
fn a_pop_up_shows_its_frame_and_its_points_centred_from_its_middle_row() {
    let (table, glyphs) = font_items();
    let mut sheet = vec![0; SHEET_WIDTH * SHEET_HEIGHT];
    for row in 0..32 {
        sheet[row * SHEET_WIDTH + 64..row * SHEET_WIDTH + 96].fill(5);
    }
    sheet[64] = 0;
    let overlay = overlay(&table, &glyphs, &sheet);
    let mut surface = Surface::game();
    let pop_up = PopUp {
        explosion: Explosion::Small,
        frame: 2,
        at: (tt_formats::Fixed::ZERO, tt_formats::Fixed::ZERO),
        points: 11,
    };
    overlay.draw_explosion(&mut surface, (&pop_up, VIEW), (100, 200));
    let width = usize::from(Surface::GAME_WIDTH);
    let at = |x: usize, y: usize| surface.pixels()[y * width + x];
    assert_eq!(
        (at(100, 200), at(101, 200), at(131, 231), at(132, 231)),
        (0, 5, 5, 0)
    );
    assert_eq!(
        [
            at(114, 216),
            at(115, 216),
            at(116, 216),
            at(117, 216),
            at(116, 218)
        ],
        [5, 3, 3, 5, 3],
        "\"11\", 2 wide, from 16 − 1 across and 16 down"
    );

    let mut surface = Surface::game();
    overlay.draw_explosion(&mut surface, (&pop_up, VIEW), (30, 200));
    assert_eq!(
        surface.pixels()[216 * width + 48],
        3,
        "a place left of the corner leaves the cursor's x at 0"
    );
}

#[test]
fn the_message_box_draws_10_pixels_in_from_the_map_views_corner() {
    let (table, glyphs) = font_items();
    let sheet = vec![0; SHEET_WIDTH * SHEET_HEIGHT];
    let overlay = overlay(&table, &glyphs, &sheet);
    let mut messages = Messages::default();
    messages.put(&units("A1A1A"));
    messages.pass();
    messages.pass();
    let mut surface = Surface::game();
    overlay.draw_messages(&mut surface, &messages, VIEW);
    let width = usize::from(Surface::GAME_WIDTH);
    let at = |x: usize, y: usize| surface.pixels()[y * width + x];
    assert_eq!(
        [at(57, 46), at(58, 46), at(60, 46), at(61, 46), at(62, 47)],
        [0, 1, 3, 1, 2],
        "\"A1\" typed, then \"A\" being typed"
    );
}

#[test]
fn the_end_of_the_game_is_centred_in_the_view_and_a_text_too_wide_splits_at_its_first_space() {
    let (table, glyphs) = font_items();
    let sheet = vec![0; SHEET_WIDTH * SHEET_HEIGHT];
    let mut overlay = overlay(&table, &glyphs, &sheet);
    let width = usize::from(Surface::GAME_WIDTH);
    let mut surface = Surface::game();
    overlay.draw_end(&mut surface, VIEW, StatusText::YouWin);
    let at = |surface: &Surface, x: usize, y: usize| surface.pixels()[(44 + y) * width + 56 + x];
    assert_eq!(
        (at(&surface, 310, 231), at(&surface, 309, 231)),
        (0, 0),
        "no glyphs for YOU WIN"
    );

    overlay.status[StatusText::YouWin as usize] = units("AA");
    overlay.draw_end(&mut surface, VIEW, StatusText::YouWin);
    assert_eq!(
        (
            at(&surface, 309, 231),
            at(&surface, 310, 231),
            at(&surface, 313, 232)
        ),
        (0, 1, 2),
        "4 wide and 3 high: from (312 - 2, 232 - 1)"
    );

    let mut wide = vec![u16::from(b'A'); 146];
    wide.push(u16::from(b' '));
    wide.extend([u16::from(b'1'); 292]);
    overlay.status[StatusText::YouWin as usize] = wide;
    let mut surface = Surface::game();
    overlay.draw_end(&mut surface, VIEW, StatusText::YouWin);
    assert_eq!(
        (
            at(&surface, 166, 231),
            at(&surface, 166, 234),
            at(&surface, 165, 234)
        ),
        (1, 3, 0),
        "584 wide: two lines of 292, each from 312 - 146, the second 3 rows lower"
    );
}

#[test]
fn a_prompt_is_centred_in_the_view() {
    let (table, glyphs) = font_items();
    let sheet = vec![0; SHEET_WIDTH * SHEET_HEIGHT];
    let mut overlay = overlay(&table, &glyphs, &sheet);
    overlay.status[StatusText::Pause as usize] = units("1");
    let mut surface = Surface::game();
    overlay.prompt(&mut surface, VIEW, GameFont::Banner, StatusText::Pause);
    let width = usize::from(Surface::GAME_WIDTH);
    assert_eq!(
        surface.pixels()[(44 + 230) * width + 56 + 311],
        3,
        "from ((624 - 1) >> 1, (464 - 3) >> 1)"
    );
}

#[test]
fn with_the_panel_the_message_box_moves_right_and_the_prompts_centre_in_the_narrower_view() {
    let (table, glyphs) = font_items();
    let sheet = vec![0; SHEET_WIDTH * SHEET_HEIGHT];
    let mut overlay = overlay(&table, &glyphs, &sheet);
    let mut messages = Messages::default();
    messages.put(&units("A"));
    messages.pass();
    let mut surface = Surface::game();
    overlay.draw_messages(&mut surface, &messages, MapView { panel: true, ..VIEW });
    let width = usize::from(Surface::GAME_WIDTH);
    assert_eq!(surface.pixels()[46 * width + 218], 1, "from surface (218, 46)");

    overlay.status[StatusText::Pause as usize] = units("1");
    let panel = MapView { panel: true, ..VIEW };
    overlay.prompt(&mut surface, panel, GameFont::Banner, StatusText::Pause);
    assert_eq!(
        surface.pixels()[(44 + 230) * width + 216 + 231],
        3,
        "from ((464 - 1) >> 1, (464 - 3) >> 1) of the map view at surface (216, 44)"
    );
}

#[test]
fn an_objects_name_is_drawn_at_180_420_from_the_map_views_corner() {
    let (table, glyphs) = font_items();
    let sheet = vec![0; SHEET_WIDTH * SHEET_HEIGHT];
    let mut overlay = overlay(&table, &glyphs, &sheet);
    overlay.names.shared = vec![units("1"), units("A")];
    overlay.names.weapons[2] = vec![units("1"), units("1"), units("1A")];
    let width = usize::from(Surface::GAME_WIDTH);
    let mut surface = Surface::game();
    overlay.draw_name(&mut surface, Name::Shared(1), VIEW);
    let at = |surface: &Surface, x: usize, y: usize| surface.pixels()[y * width + x];
    assert_eq!([at(&surface, 228, 456), at(&surface, 229, 457)], [1, 2]);
    let mut surface = Surface::game();
    overlay.draw_name(&mut surface, Name::Weapon { era: 2, index: 2 }, VIEW);
    assert_eq!(
        [at(&surface, 229, 456), at(&surface, 230, 457)],
        [1, 2],
        "after the 1"
    );
    let mut surface = Surface::game();
    overlay.draw_name(&mut surface, Name::Shared(2), VIEW);
    assert!(
        surface.pixels().iter().all(|pixel| *pixel == 0),
        "an entry past the list"
    );
}

#[test]
fn cheat_modes_line_is_drawn_a_line_of_the_hud_font_above_the_name() {
    let (table, glyphs) = font_items();
    let sheet = vec![0; SHEET_WIDTH * SHEET_HEIGHT];
    let overlay = overlay(&table, &glyphs, &sheet);
    let width = usize::from(Surface::GAME_WIDTH);
    let mut surface = Surface::game();
    overlay.draw_cheat(&mut surface, "A", VIEW);
    let at = |x: usize, y: usize| surface.pixels()[y * width + x];
    assert_eq!(
        [at(228, 453), at(229, 454)],
        [1, 2],
        "3 rows above the name's (228, 456)"
    );
}
