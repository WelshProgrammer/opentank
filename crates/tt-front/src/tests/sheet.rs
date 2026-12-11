//! The score sheet and the credits.

use super::*;

fn text(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

fn shown_text(front: &FrontEnd<'_>, id: u16) -> Vec<u16> {
    front
        .items
        .iter()
        .find(|item| item.id == id)
        .unwrap()
        .text
        .clone()
}

/// A front end whose score sheet has its bars, boxes and totals, and whose credits have
/// their animation and box.
fn front_with_sheet() -> FrontEnd<'static> {
    let mut assets = assets();
    let bar = |id, y| {
        sized(
            ItemKind::Inert,
            id,
            Place {
                x: 146,
                y,
                w: 275,
                h: 18,
            },
        )
    };
    let number = |id, x, y| sized(ItemKind::Inert, id, Place { x, y, w: 106, h: 18 });
    assets.screens[Screen::ScoreSheet.index()] = Some(screen(vec![
        bar(id::SHEET_BARS[0], 180),
        bar(id::SHEET_BARS[1], 229),
        bar(id::SHEET_BARS[2], 327),
        bar(id::SHEET_BARS[3], 278),
        number(id::SHEET_BONUSES[0], 440, 180),
        number(id::SHEET_BONUSES[1], 440, 229),
        number(id::SHEET_BONUSES[2], 440, 327),
        number(id::SHEET_BONUSES[3], 440, 278),
        number(id::SHEET_GAME_SCORE, 218, 384),
        number(id::SHEET_TOTAL, 395, 384),
        item(ItemKind::Button, id::SHEET_EXIT, (137, 371)),
    ]));
    assets.screens[Screen::Credits.index()] = Some(screen(vec![
        sized(
            ItemKind::Animation,
            id::CREDITS_ANIMATION,
            Place {
                x: 269,
                y: 16,
                w: 4,
                h: 127,
            },
        ),
        sized(
            ItemKind::Inert,
            id::CREDITS_BOX,
            Place {
                x: 55,
                y: 191,
                w: 284,
                h: 159,
            },
        ),
        item(ItemKind::Button, id::CREDITS_EXIT, (185, 373)),
    ]));
    for number in 351..546 {
        assets.strings.resize(546, Vec::new());
        assets.strings[number] = text("AA");
    }
    assets.strings[351] = text("*AA");
    assets.strings[359] = text("*AA");
    assets.strings[360] = text("*0A");
    FrontEnd::new(assets, vec![[0; 3]; 256], CONFIG, Box::new(Files::default()), 0)
}

const TALLY: Tally = Tally {
    hopper: 6_144,
    white_sheep: 3,
    sheep: 200,
    parts: 500,
    tanks: 100,
};

fn win(front: &mut FrontEnd<'_>) {
    win_cheating(front, false);
}

fn win_cheating(front: &mut FrontEnd<'_>, cheated: bool) {
    front.mode = Mode::StoneAge;
    front.after_level(
        LevelEnd {
            won: true,
            era_movie: None,
            score: 1_000,
            clock: 0,
            tally: TALLY,
            cheated,
        },
        1_000,
    );
}

#[test]
fn a_campaign_win_with_cheat_mode_on_still_shows_the_score_sheet() {
    let mut front = front_with_sheet();
    win_cheating(&mut front, true);
    assert_eq!(front.screen(), Screen::ScoreSheet);
    assert_eq!(shown_text(&front, id::SHEET_GAME_SCORE), text("1000"));
}

#[test]
fn the_bars_count_up_one_step_a_round_and_the_total_becomes_the_score() {
    let mut front = front_with_sheet();
    win(&mut front);
    assert_eq!(front.screen(), Screen::ScoreSheet);
    assert_eq!(shown_text(&front, id::SHEET_GAME_SCORE), text("1000"));
    front.take_requests();
    pass(&mut front, (0, 0), false, 1_020);
    assert_eq!(shown_text(&front, id::SHEET_BONUSES[0]), text("0"), "trunc(-0.5)");
    assert_eq!(
        shown_text(&front, id::SHEET_BONUSES[1]),
        text("100"),
        "no steps: the value at once"
    );
    assert_eq!(pixel(&mut front, (146, 180)), 5, "the first step of the trail");
    let sounds = front.take_requests();
    assert_eq!(
        sounds,
        [Request::SoundUnlessPlaying(FrontSound::Press); 2],
        "health and sheep step"
    );
    let mut rounds = 1;
    while front.sheet.running {
        pass(&mut front, (0, 0), false, 1_020 + 20 * rounds);
        rounds += 1;
    }
    assert_eq!(
        rounds, 47,
        "45 steps from 0, drawn, then the call that finds it done"
    );
    assert_eq!(pixel(&mut front, (146 + 6 * 45, 180)), 5);
    assert_eq!(shown_text(&front, id::SHEET_BONUSES[0]), text("4999"));
    assert_eq!(shown_text(&front, id::SHEET_BONUSES[2]), text("199"));
    assert_eq!(shown_text(&front, id::SHEET_BONUSES[3]), text("500"));
    assert_eq!(shown_text(&front, id::SHEET_TOTAL), text("6798"));
    assert_eq!(front.result.0, 6_798);
}

#[test]
fn regaining_focus_plays_the_sheet_again_once_it_has_ended() {
    let mut front = front_with_sheet();
    win(&mut front);
    pass(&mut front, (0, 0), false, 1_020);
    front.regain_focus();
    assert!(front.focus_due, "the counting loop handles no messages");
    for round in 0..60 {
        pass(&mut front, (0, 0), false, 1_040 + 20 * round);
        if front.result.0 == 1_000 {
            break;
        }
    }
    assert!(front.sheet.running, "played again from the start");
    assert_eq!(front.result.0, 1_000, "the game score put back");
}

/// The surface y of credits line `k` at the start, with the animation's foot at 143 and the
/// line spacing 1 more than the font's height.
fn start_y(front: &FrontEnd<'_>, k: i32) -> i32 {
    143 + 20 + 36 + k * front.line_spacing()
}

#[test]
fn the_credits_start_with_their_heading_and_every_line_measured_without_its_first_character() {
    let mut front = front_with_sheet();
    front.show_credits();
    let lines = &front.credits.lines;
    assert_eq!(lines[5].text, None);
    assert_eq!((lines[5].x, lines[5].y), (0, start_y(&front, 5)));
    assert_eq!(lines[6].text, Some(text("*AA")), "string 351 at the top");
    assert_eq!(lines[6].x, 55 + 48 + 142 - 2, "its two As centred");
    assert_eq!(lines[6].y, start_y(&front, 6));
    assert_eq!(lines[7].text, Some(text("AA")));
    assert_eq!(lines[7].x, 55 + 48 + 142 - 1, "one A of two measured");
    assert_eq!(front.credits.next, 360);
}

#[test]
fn a_line_comes_in_when_record_0_reaches_the_animations_foot() {
    let mut front = front_with_sheet();
    front.show_credits();
    let mut now = 0;
    for _ in 0..36 {
        now += 50;
        key_pass(&mut front, (0, 0), 0, now);
    }
    let lines = &front.credits.lines;
    assert_eq!(lines[14].text, Some(text("*0A")));
    assert_eq!(lines[14].y, 143 + 36 + 14 * front.line_spacing());
    assert_eq!(lines[13].y, start_y(&front, 14) - 36);
    assert_eq!(front.credits.next, 361);
}

#[test]
fn the_right_arrow_sets_off_the_flashing_line_once() {
    let mut front = front_with_sheet();
    front.show_credits();
    front.take_requests();
    let mut codes = vec![77, 77];
    front.draw_credits(&mut || codes.pop());
    assert!(front.credits.flashed);
    assert_eq!(front.take_requests(), [Request::Sound(FrontSound::Sample5)]);
    front.draw_credits(&mut || codes.pop());
    assert_eq!(codes, [77], "no key taken once set off");
}

#[test]
fn the_credits_box_leaves_no_cursor_behind() {
    let mut front = front_with_sheet();
    solid_cursor(&mut front);
    front.show_credits();
    let path: Vec<(i32, i32)> = (0..12).map(|k| (100 + 30 * k, 150 + 15 * k)).collect();
    let now = walk(&mut front, &path, 0);
    walk(&mut front, &[(600, 100)], now);
    assert_eq!(trail(&mut front), 0);
}
