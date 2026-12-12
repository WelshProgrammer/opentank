//! Loading and saving the slots, typing a name and the high score table.

use tt_formats::era::Era;
use tt_formats::testutil::logged;

use super::*;
use crate::campaign::{Campaign, Name};

const SCAN_A: u16 = 30;
const ENTER: u16 = 28;
const BACKSPACE: u16 = 14;
const A: u16 = b'A' as u16;

fn text(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

/// A key map in which the A key types `A`, with and without Shift.
fn key_map() -> Vec<u8> {
    let mut map = vec![0; 2_004];
    for code in [SCAN_A, SCAN_A + 256] {
        let at = usize::from(code) * 4;
        map[at..at + 2].copy_from_slice(&A.to_le_bytes());
    }
    map
}

/// A front end whose load, save and high score screens have their slots and cells.
fn front_with_slots(files: &Files) -> FrontEnd<'static> {
    files.put("usamap.txt", key_map());
    let mut assets = assets();
    let slot = |kind, id, k: u16| {
        sized(
            kind,
            id,
            Place {
                x: 192,
                y: 120 + 26 * k,
                w: 256,
                h: 20,
            },
        )
    };
    assets.screens[Screen::Load.index()] = Some(screen(
        (0..10).map(|k| slot(ItemKind::LoadSlot, 111 + k, k)).collect(),
    ));
    assets.screens[Screen::Save.index()] = Some(screen(
        (0..10).map(|k| slot(ItemKind::SaveSlot, 131 + k, k)).collect(),
    ));
    let cell = |c: u16| {
        let place = Place {
            x: 50 + 180 * (c % 3),
            y: 122 + 26 * (c / 3),
            w: 180,
            h: 16,
        };
        sized(ItemKind::Inert, 151 + c, place)
    };
    let mut cells: Vec<_> = (0..30).map(cell).collect();
    cells.push(item(ItemKind::Button, id::HIGH_SCORES_EXIT, (303, 380)));
    assets.screens[Screen::HighScores.index()] = Some(screen(cells));
    FrontEnd::new(assets, vec![[0; 3]; 256], CONFIG, Box::new(files.clone()), 0)
}

fn key(front: &mut FrontEnd<'_>, code: u16, now: u64) {
    key_pass(front, front.pointer, code, now);
}

/// A tough campaign in `mode` whose stone age stands at 3, named `name`.
fn campaign(name: &str, mode: Mode) -> Campaign {
    let mut progress = Progress::new();
    for level in 0..3 {
        progress.advance(Mode::StoneAge, level);
    }
    Campaign {
        tough: true,
        progress,
        mode,
        name: Name::of(&text(name)),
        cheated: false,
    }
}

/// The bytes of opentank's save of [`campaign`].
fn save_file(name: &str, mode: Mode) -> Vec<u8> {
    campaign(name, mode).seal().unwrap()
}

/// The bytes of a save in the original's layout of [`campaign`]: the tough byte, the six
/// progress records, the mode, then the name, 20 characters of 16 bits.
fn original_save(name: &str, mode: Mode) -> Vec<u8> {
    let mut bytes = vec![1];
    bytes.extend_from_slice(&campaign(name, mode).progress.to_bytes());
    bytes.push(mode.raw());
    for character in text(name) {
        bytes.extend_from_slice(&character.to_le_bytes());
    }
    bytes.resize(72, 0);
    bytes
}

/// The campaign of slot `slot`'s save in opentank's format.
fn saved(files: &Files, slot: usize) -> Campaign {
    Campaign::open(&files.get(&format!("SAVES\\SLOT{slot}.SAV")).unwrap()).unwrap()
}

fn slot_name(front: &FrontEnd<'_>, id: u16) -> Vec<u16> {
    front
        .items
        .iter()
        .find(|item| item.id == id)
        .unwrap()
        .text
        .clone()
}

#[test]
fn a_name_is_typed_into_an_empty_slot_and_saved() {
    let files = Files::default();
    let mut front = front_with_slots(&files);
    front.slots(Screen::Save, Screen::CampaignMenu);
    front.take_requests();
    click(&mut front, (200, 125 + 26 * 3), 20);
    assert!(front.take_requests().contains(&Request::EmptyKeyRing));
    assert_eq!(slot_name(&front, 134), text("*"));
    for (step, code) in [SCAN_A, SCAN_A + 256, BACKSPACE, SCAN_A, 0, 99, ENTER]
        .into_iter()
        .enumerate()
    {
        key(&mut front, code, 100 + 20 * step as u64);
    }
    assert!(front.typing.is_none());
    assert!(front.take_requests().contains(&Request::WarpPointer(200, 203)));
    assert_eq!(slot_name(&front, 134), text("AA"));
    let saved = saved(&files, 3);
    assert_eq!(saved.mode, Mode::Training);
    assert_eq!(saved.name.characters(), text("AA"));
    assert!(
        files.get("SAVES\\SAVE.003").is_none(),
        "the original's layout is never written"
    );
}

#[test]
fn a_save_name_holds_19_characters_and_an_empty_one_becomes_question_marks() {
    let files = Files::default();
    let mut front = front_with_slots(&files);
    front.slots(Screen::Save, Screen::CampaignMenu);
    click(&mut front, (200, 125), 20);
    for step in 0..25 {
        key(&mut front, SCAN_A, 100 + 20 * step);
    }
    key(&mut front, ENTER, 1_000);
    assert_eq!(slot_name(&front, 131), vec![A; 19]);
    click(&mut front, (200, 125 + 26), 1_100);
    key(&mut front, ENTER, 1_200);
    assert_eq!(slot_name(&front, 132), text("?????"));
    assert_eq!(saved(&files, 1).name.characters(), text("?????"));
}

#[test]
fn saving_over_a_named_slot_asks_first_and_escape_keeps_the_old_name() {
    let files = Files::default();
    files.put("SAVES\\SLOT0.SAV", save_file("OLD", Mode::Modern));
    let mut front = front_with_slots(&files);
    front.slots(Screen::Save, Screen::CampaignMenu);
    assert_eq!(slot_name(&front, 131), text("OLD"));
    click(&mut front, (200, 125), 20);
    assert!(front.asking.is_some());
    key(&mut front, 49, 100);
    assert!(front.asking.is_none() && front.typing.is_none(), "no ends it");
    click(&mut front, (200, 125), 200);
    key(&mut front, 21, 300);
    assert_eq!(slot_name(&front, 131), text("OLD*"));
    key(&mut front, SCAN_A, 320);
    key(&mut front, 1, 340);
    assert_eq!(slot_name(&front, 131), text("OLD"));
    assert_eq!(
        files.get("SAVES\\SLOT0.SAV"),
        Some(save_file("OLD", Mode::Modern)),
        "not written"
    );
}

#[test]
fn a_slot_loads_its_tough_byte_records_and_mode_and_opens_the_map() {
    let files = Files::default();
    files.put("SAVES\\SLOT4.SAV", save_file("X", Mode::Medieval));
    let mut front = front_with_slots(&files);
    front.slots(Screen::Load, Screen::CampaignMenu);
    front.take_requests();
    click(&mut front, (200, 125 + 26 * 4), 20);
    assert_eq!(front.screen(), Mode::Medieval.map_screen());
    assert!(front.is_tough());
    assert_eq!(front.progress().of(Mode::StoneAge), 3);
    assert!(
        front
            .take_requests()
            .contains(&Request::Music(MenuMusic::Era(Era::Medieval)))
    );
    click(&mut front, (200, 125 + 26 * 5), 100);
    assert_eq!(
        front.screen(),
        Mode::Medieval.map_screen(),
        "a missing file loads nothing"
    );
}

/// Ends a level the keyboard player lost, in cheat mode when `cheated`.
fn lose(front: &mut FrontEnd<'_>, cheated: bool, now: u64) {
    front.after_level(
        LevelEnd {
            won: false,
            era_movie: None,
            score: 0,
            clock: 0,
            tally: Tally::default(),
            cheated,
        },
        now,
    );
}

/// Saves the game to slot `slot` with no name typed.
fn save_to(front: &mut FrontEnd<'_>, slot: u16, now: u64) {
    front.slots(Screen::Save, Screen::CampaignMenu);
    click(front, (200, 125 + 26 * i32::from(slot)), now);
    key(front, ENTER, now + 20);
}

#[test]
fn a_level_in_cheat_mode_leaves_a_game_that_has_cheated_and_its_save_keeps_that() {
    let files = Files::default();
    let mut front = front_with_slots(&files);
    lose(&mut front, false, 1_000);
    assert!(!front.has_cheated());
    save_to(&mut front, 0, 1_100);
    assert!(!saved(&files, 0).cheated);

    lose(&mut front, true, 2_000);
    assert!(front.has_cheated(), "a level lost in cheat mode counts");
    lose(&mut front, false, 3_000);
    assert!(front.has_cheated(), "a level without cheat mode does not undo it");
    save_to(&mut front, 1, 3_100);
    assert!(saved(&files, 1).cheated);
    assert!(!saved(&files, 0).cheated, "the earlier save is as it was");
}

#[test]
fn a_load_brings_back_whether_the_game_has_cheated() {
    let files = Files::default();
    let cheated = Campaign {
        cheated: true,
        ..campaign("CHEAT", Mode::Medieval)
    };
    files.put("SAVES\\SLOT0.SAV", cheated.seal().unwrap());
    files.put("SAVES\\SLOT1.SAV", save_file("CLEAN", Mode::Medieval));
    files.put("SAVES\\SAVE.002", original_save("OLD", Mode::Medieval));
    let mut front = front_with_slots(&files);
    front.slots(Screen::Load, Screen::CampaignMenu);
    click(&mut front, (200, 125), 20);
    assert!(front.has_cheated());

    save_to(&mut front, 3, 100);
    assert!(
        saved(&files, 3).cheated,
        "saved again, it stays a game that cheated"
    );

    front.slots(Screen::Load, Screen::CampaignMenu);
    click(&mut front, (200, 125 + 26), 200);
    assert!(
        !front.has_cheated(),
        "a save that has not cheated takes its place"
    );

    lose(&mut front, true, 1_000);
    front.slots(Screen::Load, Screen::CampaignMenu);
    click(&mut front, (200, 125 + 26 * 2), 1_100);
    assert!(!front.has_cheated(), "the original's save has no cheat mode");
}

#[test]
fn a_run_that_forces_cheat_mode_keeps_every_game_one_that_has_cheated() {
    let files = Files::default();
    files.put("SAVES\\SLOT0.SAV", save_file("CLEAN", Mode::Medieval));
    let mut front = front_with_slots(&files);
    front.force_cheats();
    assert!(front.has_cheated(), "before any level");

    front.slots(Screen::Load, Screen::CampaignMenu);
    click(&mut front, (200, 125), 20);
    assert_eq!(front.screen(), Mode::Medieval.map_screen());
    assert!(
        front.has_cheated(),
        "a save that has not cheated does not undo it"
    );

    save_to(&mut front, 1, 100);
    assert!(saved(&files, 1).cheated, "saved with no level played");
    assert!(!saved(&files, 0).cheated, "the save loaded is as it was");
}

/// A table file whose block 35, the time trial's level 3, has rows of 200, 180, 160 ...
/// seconds, each with a score of 100.
fn table() -> Vec<u8> {
    let mut bytes = vec![0; 360_001];
    bytes[360_000] = 26;
    for row in 0..10 {
        let seconds = 200 - 20 * row;
        let cells = [
            format!("ROW{row}"),
            "100".to_owned(),
            format!("{}mins {}secs", seconds / 60, seconds % 60),
        ];
        for (column, cell) in cells.iter().enumerate() {
            let at = 35 * 9_000 + (row * 3 + column) * 300;
            for (index, character) in text(cell).into_iter().enumerate() {
                bytes[at + 2 * index..at + 2 * index + 2].copy_from_slice(&character.to_le_bytes());
            }
        }
    }
    bytes
}

fn cell(files: &Files, row: usize, column: usize) -> Vec<u16> {
    let bytes = files.get("data\\hstable").unwrap();
    let at = 35 * 9_000 + (row * 3 + column) * 300;
    let characters: Vec<u16> = bytes[at..at + 300]
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| u16::from_le_bytes(*pair))
        .collect();
    typing::visible(&characters).to_vec()
}

fn win_time_trial(front: &mut FrontEnd<'_>, score: u32, seconds: i32) {
    win_time_trial_cheating(front, score, seconds, false);
}

fn win_time_trial_cheating(front: &mut FrontEnd<'_>, score: u32, seconds: i32, cheated: bool) {
    front.mode = Mode::TimeTrial;
    front.level = 3;
    front.after_level(
        LevelEnd {
            won: true,
            era_movie: None,
            score,
            clock: 20 * seconds,
            tally: Tally::default(),
            cheated,
        },
        1_000,
    );
}

#[test]
fn a_time_trial_result_takes_the_first_row_with_less_time_and_no_more_score() {
    let files = Files::default();
    files.put("data\\hstable", table());
    let mut front = front_with_slots(&files);
    win_time_trial(&mut front, 100, 150);
    assert_eq!(front.screen(), Screen::HighScores);
    assert!(front.cycle_timer.is_none(), "the cycling waits for the name");
    assert_eq!(slot_name(&front, 151 + 9), text("*"));
    key(&mut front, SCAN_A, 1_100);
    key(&mut front, ENTER, 1_120);
    assert!(front.cycle_timer.is_some());
    assert_eq!(cell(&files, 3, 0), text("A"));
    assert_eq!(cell(&files, 3, 1), text("100"));
    assert_eq!(cell(&files, 3, 2), text("2mins 30secs"));
    assert_eq!(cell(&files, 4, 0), text("ROW3"));
    assert_eq!(cell(&files, 9, 0), text("ROW8"));
}

#[test]
fn a_higher_score_with_less_time_is_passed_over_and_escape_leaves_no_name() {
    let files = Files::default();
    files.put("data\\hstable", table());
    let mut front = front_with_slots(&files);
    win_time_trial(&mut front, 99, 150);
    assert!(front.typing.is_none(), "every row scored more");
    assert_eq!(files.get("data\\hstable"), Some(table()), "not written");
    win_time_trial(&mut front, 100, 199);
    key(&mut front, SCAN_A, 1_100);
    key(&mut front, 1, 1_120);
    assert_eq!(cell(&files, 1, 0), Vec::<u16>::new());
    assert_eq!(cell(&files, 1, 2), text("3mins 19secs"));
    assert_eq!(cell(&files, 2, 0), text("ROW1"));
}

#[test]
fn a_campaign_win_takes_the_first_row_scoring_strictly_less() {
    let files = Files::default();
    files.put("data\\hstable", table());
    let mut front = front_with_slots(&files);
    front.mode = Mode::TimeTrial;
    front.level = 3;
    front.won = true;
    front.result = (100, scores::Time::default());
    front.show_high_scores();
    assert!(front.typing.is_none(), "a tie goes below the last row");
    front.result = (101, scores::Time::of_clock(20 * 65));
    front.show_high_scores();
    key(&mut front, ENTER, 1_000);
    assert_eq!(cell(&files, 0, 0), Vec::<u16>::new());
    assert_eq!(cell(&files, 0, 1), text("101"));
    assert_eq!(cell(&files, 0, 2), text("1mins 5secs"));
    assert_eq!(cell(&files, 1, 0), text("ROW0"));
}

#[test]
fn a_result_with_cheat_mode_on_skips_the_name_and_leaves_the_table_as_it_was() {
    let files = Files::default();
    files.put("data\\hstable", table());
    let mut front = front_with_slots(&files);
    win_time_trial_cheating(&mut front, 100, 150, true);
    assert_eq!(front.screen(), Screen::HighScores);
    assert!(front.typing.is_none(), "no name is typed");
    assert!(front.cycle_timer.is_some(), "the cycling starts at once");
    assert_eq!(
        slot_name(&front, 151 + 9),
        text("ROW3"),
        "the table drawn as held"
    );
    assert_eq!(files.get("data\\hstable"), Some(table()), "not written");

    win_time_trial(&mut front, 100, 150);
    assert!(
        front.typing.is_none(),
        "the game has cheated, so its later results do not enter either"
    );
    assert_eq!(files.get("data\\hstable"), Some(table()), "not written");
}

#[test]
fn view_mode_scores_0_and_a_missing_table_keeps_what_was_held() {
    let files = Files::default();
    files.put("data\\hstable", table());
    let mut front = front_with_slots(&files);
    front.mode = Mode::TimeTrial;
    front.level = 3;
    front.view_only = true;
    front.show_high_scores();
    assert!(front.typing.is_none());
    assert_eq!(slot_name(&front, 151), text("ROW0"));
    files.0.borrow_mut().clear();
    front.level = 4;
    front.show_high_scores();
    assert_eq!(slot_name(&front, 151), text("ROW0"));
    assert_eq!(files.get("data\\hstable"), None, "never made");
}

/// The rows the high score screen shows for `level` of `mode` in view mode, each as its name,
/// score and time.
fn rows_shown(front: &mut FrontEnd<'_>, mode: Mode, level: u8) -> Vec<[String; 3]> {
    front.mode = mode;
    front.level = level;
    front.view_only = true;
    front.show_high_scores();
    front.view_only = false;
    (0..10)
        .map(|row| {
            [0, 1, 2].map(|column| String::from_utf16(&slot_name(front, 151 + 3 * row + column)).unwrap())
        })
        .collect()
}

#[test]
fn a_fresh_table_is_full_of_the_engines_own_rows_best_first() {
    let fresh = scores::fresh_file();
    assert_eq!(fresh.len(), 360_001);
    assert_eq!(fresh.last(), Some(&26));

    let files = Files::default();
    files.put(scores::FILE, fresh);
    let mut front = front_with_slots(&files);
    let campaign: Vec<[String; 3]> = [
        45_000, 40_000, 35_000, 30_000, 25_000, 20_000, 15_000, 10_000, 5_000, 0,
    ]
    .iter()
    .map(|score| {
        [
            "DMA DESIGN".to_owned(),
            score.to_string(),
            "59mins 59secs".to_owned(),
        ]
    })
    .collect();
    let shared: Vec<[String; 3]> = (1..=10)
        .rev()
        .map(|seconds| {
            [
                "DMA DESIGN".to_owned(),
                "0".to_owned(),
                format!("0mins {seconds}secs"),
            ]
        })
        .collect();
    for (mode, level) in [(Mode::StoneAge, 0), (Mode::Modern, 3), (Mode::Future, 7)] {
        assert_eq!(rows_shown(&mut front, mode, level), campaign, "{mode:?} {level}");
    }
    for (mode, level) in [(Mode::Training, 0), (Mode::TimeTrial, 3), (Mode::TimeTrial, 7)] {
        assert_eq!(rows_shown(&mut front, mode, level), shared, "{mode:?} {level}");
    }
}

#[test]
fn a_fresh_table_takes_any_campaign_score_above_0_at_its_bottom_row() {
    let fresh = scores::fresh_file();
    let files = Files::default();
    files.put(scores::FILE, fresh.clone());
    let mut front = front_with_slots(&files);
    front.mode = Mode::Modern;
    front.level = 3;
    front.won = true;
    front.result = (0, scores::Time::of_clock(20 * 65));
    front.show_high_scores();
    assert!(
        front.typing.is_none(),
        "a score of 0 ties with the bottom row and stays out"
    );
    assert_eq!(files.get(scores::FILE), Some(fresh), "not written");

    front.result = (1, scores::Time::of_clock(20 * 65));
    front.show_high_scores();
    key(&mut front, SCAN_A, 1_000);
    key(&mut front, ENTER, 1_020);
    let rows = rows_shown(&mut front, Mode::Modern, 3);
    assert_eq!(rows[8], ["DMA DESIGN", "5000", "59mins 59secs"]);
    assert_eq!(rows[9], ["A", "1", "1mins 5secs"]);
    assert_eq!(rows_shown(&mut front, Mode::Modern, 4)[9][1], "0");
}

#[test]
fn a_fresh_table_s_top_row_goes_to_a_campaign_score_above_45000() {
    let files = Files::default();
    files.put(scores::FILE, scores::fresh_file());
    let mut front = front_with_slots(&files);
    front.mode = Mode::Modern;
    front.level = 3;
    front.won = true;
    front.result = (45_000, scores::Time::of_clock(20 * 65));
    front.show_high_scores();
    key(&mut front, SCAN_A, 1_000);
    key(&mut front, ENTER, 1_020);
    let rows = rows_shown(&mut front, Mode::Modern, 3);
    assert_eq!(rows[0], ["DMA DESIGN", "45000", "59mins 59secs"]);
    assert_eq!(rows[1], ["A", "45000", "1mins 5secs"], "a tie goes below");
    assert_eq!(rows[2][1], "40000");

    front.won = true;
    front.result = (45_001, scores::Time::of_clock(20 * 65));
    front.show_high_scores();
    key(&mut front, ENTER, 2_000);
    let rows = rows_shown(&mut front, Mode::Modern, 3);
    assert_eq!(rows[0], ["", "45001", "1mins 5secs"]);
    assert_eq!(rows[1], ["DMA DESIGN", "45000", "59mins 59secs"]);
    assert_eq!(rows[2], ["A", "45000", "1mins 5secs"]);
    assert_eq!(rows[9][1], "10000", "two rows have dropped off the bottom");
}

#[test]
fn a_fresh_table_takes_a_time_trial_with_more_than_its_bottom_row_s_time_left() {
    let fresh = scores::fresh_file();
    let files = Files::default();
    files.put(scores::FILE, fresh.clone());
    let mut front = front_with_slots(&files);
    win_time_trial(&mut front, 0, 1);
    assert!(front.typing.is_none(), "a tie with the bottom row stays out");
    assert_eq!(files.get(scores::FILE), Some(fresh), "not written");

    win_time_trial(&mut front, 0, 2);
    key(&mut front, SCAN_A, 1_100);
    key(&mut front, ENTER, 1_120);
    assert_eq!(cell(&files, 8, 2), text("0mins 2secs"));
    assert_eq!(cell(&files, 9, 0), text("A"));
    assert_eq!(cell(&files, 9, 1), text("0"));
    assert_eq!(cell(&files, 9, 2), text("0mins 2secs"));

    win_time_trial(&mut front, 0, 11);
    key(&mut front, ENTER, 2_000);
    assert_eq!(cell(&files, 0, 2), text("0mins 11secs"));
    assert_eq!(cell(&files, 1, 2), text("0mins 10secs"));
    assert_eq!(cell(&files, 9, 2), text("0mins 2secs"));
}

#[test]
fn an_original_save_is_imported_into_its_slot_and_left_where_it_is() {
    let files = Files::default();
    let original = original_save("FROM 1999", Mode::Modern);
    files.put("SAVES\\SAVE.006", original.clone());
    let mut front = front_with_slots(&files);
    front.slots(Screen::Load, Screen::CampaignMenu);
    assert_eq!(slot_name(&front, 117), text("FROM 1999"));
    assert_eq!(saved(&files, 6), campaign("FROM 1999", Mode::Modern));
    assert_eq!(files.get("SAVES\\SAVE.006"), Some(original));
    click(&mut front, (200, 125 + 26 * 6), 20);
    assert_eq!(front.screen(), Mode::Modern.map_screen());
    assert!(front.is_tough());
    assert_eq!(front.progress().of(Mode::StoneAge), 3);
}

#[test]
fn a_slot_with_both_saves_shows_opentank_s() {
    let files = Files::default();
    files.put("SAVES\\SAVE.001", original_save("OLD", Mode::Modern));
    files.put("SAVES\\SLOT1.SAV", save_file("NEW", Mode::Future));
    let mut front = front_with_slots(&files);
    front.slots(Screen::Load, Screen::CampaignMenu);
    assert_eq!(slot_name(&front, 112), text("NEW"));
    assert_eq!(
        files.get("SAVES\\SLOT1.SAV"),
        Some(save_file("NEW", Mode::Future))
    );
    click(&mut front, (200, 125 + 26), 20);
    assert_eq!(front.screen(), Mode::Future.map_screen());
}

#[test]
fn a_short_original_save_or_one_of_a_mode_above_5_is_not_imported() {
    let files = Files::default();
    files.put("SAVES\\SAVE.002", vec![0, 99, 2]);
    let mut mode_6 = original_save("SIX", Mode::Modern);
    mode_6[31] = 6;
    files.put("SAVES\\SAVE.003", mode_6);
    let mut front = front_with_slots(&files);
    front.tough = true;
    let ((), logs) = logged(|| front.slots(Screen::Load, Screen::CampaignMenu));
    let warnings = logs
        .iter()
        .filter(|log| log.level == tracing::Level::WARN)
        .count();
    assert_eq!(warnings, 2);
    assert_eq!(slot_name(&front, 113), Vec::<u16>::new());
    assert_eq!(slot_name(&front, 114), Vec::<u16>::new());
    assert!(files.get("SAVES\\SLOT2.SAV").is_none());
    click(&mut front, (200, 125 + 26 * 2), 20);
    assert_eq!(front.screen(), Screen::Load, "nothing is loaded");
    assert!(front.is_tough());
}

#[test]
fn a_save_of_a_newer_format_shows_no_name_and_loads_nothing() {
    let files = Files::default();
    let mut newer = save_file("LATER", Mode::Future);
    newer[4] = 3;
    files.put("SAVES\\SLOT5.SAV", newer.clone());
    let mut front = front_with_slots(&files);
    let ((), logs) = logged(|| front.slots(Screen::Load, Screen::CampaignMenu));
    assert!(logs.iter().any(|log| {
        log.level == tracing::Level::WARN
            && log
                .field("message")
                .is_some_and(|message| message.contains("of format 3, and this build reads formats 1 to 2"))
    }));
    assert_eq!(slot_name(&front, 116), Vec::<u16>::new());
    click(&mut front, (200, 125 + 26 * 5), 20);
    assert_eq!(front.screen(), Screen::Load);
    assert_eq!(files.get("SAVES\\SLOT5.SAV"), Some(newer));
}

#[test]
fn saving_over_a_refused_save_asks_first_and_no_keeps_its_bytes() {
    let files = Files::default();
    let mut newer = save_file("LATER", Mode::Future);
    newer[4] = 3;
    let mut damaged = save_file("BROKEN", Mode::Modern);
    *damaged.last_mut().unwrap() ^= 1;
    files.put("SAVES\\SLOT5.SAV", newer.clone());
    files.put("SAVES\\SLOT6.SAV", damaged.clone());
    let mut front = front_with_slots(&files);
    front.slots(Screen::Save, Screen::CampaignMenu);
    for (slot, bytes) in [(5_u16, newer), (6, damaged)] {
        let at = (200, 125 + 26 * i32::from(slot));
        assert_eq!(slot_name(&front, 131 + slot), Vec::<u16>::new());
        click(&mut front, at, 20);
        assert!(front.asking.is_some(), "slot {slot} asks first");
        key(&mut front, 49, 100);
        assert!(front.asking.is_none() && front.typing.is_none(), "no ends it");
        assert_eq!(
            files.get(&format!("SAVES\\SLOT{slot}.SAV")),
            Some(bytes),
            "slot {slot} is not written"
        );
        click(&mut front, at, 200);
        key(&mut front, 21, 300);
        key(&mut front, SCAN_A, 320);
        key(&mut front, ENTER, 340);
        assert_eq!(saved(&files, usize::from(slot)).name.characters(), text("A"));
    }
}

#[test]
fn saving_into_a_slot_whose_original_save_was_not_imported_asks_nothing_and_leaves_it() {
    let files = Files::default();
    files.put("SAVES\\SAVE.002", vec![0, 99, 2]);
    let mut front = front_with_slots(&files);
    front.slots(Screen::Save, Screen::CampaignMenu);
    click(&mut front, (200, 125 + 26 * 2), 20);
    assert!(front.asking.is_none());
    assert!(front.typing.is_some(), "the name is typed at once");
    key(&mut front, SCAN_A, 100);
    key(&mut front, ENTER, 120);
    assert_eq!(saved(&files, 2).name.characters(), text("A"));
    assert_eq!(files.get("SAVES\\SAVE.002"), Some(vec![0, 99, 2]));
}

#[test]
fn the_slots_names_and_a_name_typed_leave_no_cursor_behind() {
    let files = Files::default();
    files.put("SAVES\\SLOT2.SAV", save_file("X", Mode::Medieval));
    let mut front = front_with_slots(&files);
    solid_cursor(&mut front);
    front.slots(Screen::Save, Screen::CampaignMenu);
    let path: Vec<(i32, i32)> = (0..10).map(|k| (200, 125 + 26 * k)).collect();
    let mut now = walk(&mut front, &path, 0);
    now = walk(&mut front, &[(200, 125 + 26 * 3)], now);
    click(&mut front, (200, 125 + 26 * 3), now);
    for code in [SCAN_A, SCAN_A, BACKSPACE, SCAN_A, ENTER] {
        now += 25;
        key(&mut front, code, now);
    }
    assert!(front.typing.is_none());
    now = walk(&mut front, &[(500, 300)], now);
    assert_eq!(trail(&mut front), 0, "the save screen");
    front.slots(Screen::Load, Screen::CampaignMenu);
    now = walk(&mut front, &path, now);
    walk(&mut front, &[(500, 300)], now);
    assert_eq!(trail(&mut front), 0, "the load screen");
}

#[test]
fn every_slot_of_the_load_and_save_screens_is_drawn_again_as_the_pointer_leaves_it() {
    let files = Files::default();
    files.put("SAVES\\SLOT2.SAV", save_file("X", Mode::Medieval));
    let mut front = front_with_slots(&files);
    front.slots(Screen::Save, Screen::CampaignMenu);
    let now = hover_each_and_compare(&mut front, (600, 40), 0);
    front.slots(Screen::Load, Screen::CampaignMenu);
    hover_each_and_compare(&mut front, (600, 40), now);
}
