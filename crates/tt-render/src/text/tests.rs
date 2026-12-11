use super::*;

/// A font whose character `A` is 2 by 2 with bytes 1, 0, 0, 2 and `1` is 1 by 3 of byte 3,
/// and whose other characters have no pixels: its table, then its glyph data.
pub(crate) fn font_items() -> (Vec<u8>, Vec<u8>) {
    let mut table = vec![0; 256 * 8];
    let mut record = |character: u8, (width, height): (u16, u16), offset: u32| {
        let at = usize::from(character) * 8;
        table[at..at + 2].copy_from_slice(&width.to_le_bytes());
        table[at + 2..at + 4].copy_from_slice(&height.to_le_bytes());
        table[at + 4..at + 8].copy_from_slice(&offset.to_le_bytes());
    };
    record(b'A', (2, 2), 0);
    record(b'1', (1, 3), 4);
    (table, vec![1, 0, 0, 2, 3, 3, 3])
}

#[test]
fn the_cursor_moves_only_within_its_room_and_a_new_line_goes_back_to_the_top_past_it() {
    let mut cursor = Cursor::new((48, 36), (639, 479));
    assert_eq!(cursor.room, (591, 443));
    cursor.move_to((180, 440));
    assert_eq!(cursor.at, (180, 440));
    cursor.move_to((591, -1));
    assert_eq!(cursor.at, (180, 440), "neither is in range");
    cursor.move_to((590, 0));
    assert_eq!(cursor.at, (590, 0));
    cursor.new_line(400);
    assert_eq!(cursor.at, (0, 400));
    cursor.new_line(43);
    assert_eq!(cursor.at, (0, 443), "at the height, not above it");
    cursor.new_line(1);
    assert_eq!(cursor.at, (0, 0));
}

#[test]
fn text_is_drawn_glyph_after_glyph_with_bytes_of_0_left_out() {
    let (table, glyphs) = font_items();
    let font = Font::parse(&table, &glyphs).unwrap();
    let fonts = Fonts::of([font.clone(), font.clone(), font.clone(), font]);
    assert_eq!(fonts.line_height(GameFont::Messages), 3);
    assert_eq!(
        fonts.width(GameFont::Hud, &units("A1A\u{e8}")),
        5,
        "232 has no record"
    );
    let mut surface = Surface::game();
    surface.clear(9);
    let mut cursor = Cursor::new((48, 36), (639, 479));
    cursor.move_to((10, 20));
    fonts.write(&mut surface, &mut cursor, GameFont::Hud, &units("A1"));
    assert_eq!(cursor.at, (13, 20), "moved on by the widths");
    let width = usize::from(Surface::GAME_WIDTH);
    let at = |x: usize, y: usize| surface.pixels()[(36 + 20 + y) * width + 48 + 10 + x];
    assert_eq!(
        [
            at(0, 0),
            at(1, 0),
            at(0, 1),
            at(1, 1),
            at(2, 0),
            at(2, 2),
            at(2, 3)
        ],
        [1, 9, 9, 2, 3, 3, 9]
    );
}

fn test_fonts() -> Fonts<'static> {
    let (table, glyphs) = font_items();
    let (table, glyphs) = (table.leak(), glyphs.leak());
    let font = Font::parse(table, glyphs).unwrap();
    Fonts::of([font.clone(), font.clone(), font.clone(), font])
}

#[test]
fn a_text_wider_than_the_line_breaks_after_a_space_and_holds_its_place_without_one() {
    let fonts = test_fonts();
    let mut surface = Surface::game();
    let mut cursor = Cursor::new((0, 0), (6, 100));
    fonts.write(&mut surface, &mut cursor, GameFont::Messages, &units("AA AA AA"));
    assert!(cursor.wrapped);
    assert_eq!(
        cursor.at,
        (0, 9),
        "\"AA \", then \"AA \" and one A a line down, then the last A a line further"
    );
    let width = usize::from(Surface::GAME_WIDTH);
    let at = |surface: &Surface, x: usize, y: usize| surface.pixels()[y * width + x];
    let firsts = [(0, 0), (0, 3), (4, 3), (0, 6)].map(|(x, y)| at(&surface, x, y));
    assert_eq!(firsts, [1, 1, 1, 1]);
    fonts.write(&mut surface, &mut cursor, GameFont::Messages, &units("1"));
    assert!(!cursor.wrapped);
    assert_eq!(cursor.at, (3, 6), "the next text goes on after the last piece");
    assert_eq!(at(&surface, 2, 6), 3);
}

#[test]
fn a_piece_wider_than_the_whole_line_is_drawn_on_a_line_of_its_own() {
    let fonts = test_fonts();
    let mut surface = Surface::game();
    let mut cursor = Cursor::new((0, 0), (3, 100));
    fonts.write(&mut surface, &mut cursor, GameFont::Messages, &units("AA AA"));
    assert!(cursor.wrapped);
    assert_eq!(cursor.at.0, 0);
}

#[test]
fn a_text_ends_at_its_first_0() {
    let fonts = test_fonts();
    let mut surface = Surface::game();
    let mut cursor = Cursor::new((0, 0), (100, 100));
    fonts.write(&mut surface, &mut cursor, GameFont::Messages, &[65, 0, 65]);
    assert_eq!(cursor.at, (2, 0));
}
