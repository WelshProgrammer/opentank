//! The high score table: entering a result, the scores opentank keeps and the import of the
//! original's table.

use tt_formats::envelope::Save as _;
use tt_formats::testutil::{Logged, logged};

use super::saves::{ENTER, SCAN_A, front_with_slots, key, slot_name, text};
use super::*;
use crate::kept::Imported as _;
use crate::scores::table::{Column, Scores};
use crate::scores::tests::original;

const FILE: &str = "SAVES\\SCORES.SAV";
const ORIGINAL_FILE: &str = "data\\hstable";
const ASIDE: &str = "SAVES\\bad_1_SCORES.SAV";
const ESCAPE: u16 = 1;

/// A table in the original's layout whose block 35, the time trial's level 3, has rows of
/// 200, 180, 160 ... seconds, each with a score of 100. Every other row is empty.
fn original_table() -> Vec<u8> {
    original(|block, row, column| {
        let seconds = 200 - 20 * row;
        match column {
            _ if block != 35 => String::new(),
            0 => format!("ROW{row}"),
            1 => "100".to_owned(),
            _ => format!("{}mins {}secs", seconds / 60, seconds % 60),
        }
    })
}

/// The bytes of opentank's scores holding what [`original_table`] does.
fn table() -> Vec<u8> {
    Scores::from_original(&original_table())
        .unwrap()
        .seal([])
        .unwrap()
}

/// The text in `column` of `row` of the time trial's level 3, as opentank's file keeps it.
fn cell(files: &Files, row: usize, column: usize) -> Vec<u16> {
    let scores = Scores::open(&files.get(FILE).unwrap()).unwrap();
    scores.table(Mode::TimeTrial, 3).unwrap().rows[row].text(Column::ALL[column])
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

fn warnings(logs: &[Logged]) -> usize {
    logs.iter()
        .filter(|log| log.level == tracing::Level::WARN)
        .count()
}

#[test]
fn a_time_trial_result_takes_the_first_row_with_less_time_and_no_more_score() {
    let files = Files::default();
    files.put(FILE, table());
    let mut front = front_with_slots(&files);
    win_time_trial(&mut front, 100, 150);
    assert_eq!(front.screen(), Screen::HighScores);
    assert!(front.cycle_timer.is_none(), "the cycling waits for the name");
    assert_eq!(slot_name(&front, 151 + 9), text("*"));
    assert_eq!(slot_name(&front, 151 + 10), text("100"));
    assert_eq!(slot_name(&front, 151 + 11), text("2mins 30secs"));
    assert_eq!(files.get(FILE), Some(table()), "not written before the name");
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
    files.put(FILE, table());
    let mut front = front_with_slots(&files);
    win_time_trial(&mut front, 99, 150);
    assert!(front.typing.is_none(), "every row scored more");
    assert_eq!(files.get(FILE), Some(table()), "not written");
    win_time_trial(&mut front, 100, 199);
    key(&mut front, SCAN_A, 1_100);
    key(&mut front, ESCAPE, 1_120);
    assert_eq!(cell(&files, 1, 0), Vec::<u16>::new());
    assert_eq!(cell(&files, 1, 2), text("3mins 19secs"));
    assert_eq!(cell(&files, 2, 0), text("ROW1"));
}

#[test]
fn a_campaign_win_takes_the_first_row_scoring_strictly_less() {
    let files = Files::default();
    files.put(FILE, table());
    let mut front = front_with_slots(&files);
    front.mode = Mode::TimeTrial;
    front.level = 3;
    front.won = true;
    front.result = (100, crate::scores::Time::default());
    front.show_high_scores();
    assert!(front.typing.is_none(), "a tie goes below the last row");
    front.result = (101, crate::scores::Time::of_clock(20 * 65));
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
    files.put(FILE, table());
    let mut front = front_with_slots(&files);
    win_time_trial_cheating(&mut front, 100, 150, true);
    assert_eq!(front.screen(), Screen::HighScores);
    assert!(front.typing.is_none(), "no name is typed");
    assert!(front.cycle_timer.is_some(), "the cycling starts at once");
    assert_eq!(
        slot_name(&front, 151 + 9),
        text("ROW3"),
        "the table drawn as kept"
    );
    assert_eq!(files.get(FILE), Some(table()), "not written");

    win_time_trial(&mut front, 100, 150);
    assert!(
        front.typing.is_none(),
        "the game has cheated, so its later results do not enter either"
    );
    assert_eq!(files.get(FILE), Some(table()), "not written");
}

#[test]
fn view_mode_scores_0_and_a_folder_with_no_scores_shows_the_engine_s_and_makes_no_file() {
    let files = Files::default();
    files.put(FILE, table());
    let mut front = front_with_slots(&files);
    front.mode = Mode::TimeTrial;
    front.level = 3;
    front.view_only = true;
    front.show_high_scores();
    assert!(front.typing.is_none());
    assert_eq!(slot_name(&front, 151), text("ROW0"));
    files.0.borrow_mut().clear();
    front.show_high_scores();
    assert_eq!(slot_name(&front, 151), text("DMA DESIGN"));
    assert_eq!(files.get(FILE), None, "never made");
    assert_eq!(files.get(ORIGINAL_FILE), None, "never made");
}

#[test]
fn a_level_with_no_table_keeps_the_one_held_and_writes_nothing() {
    let files = Files::default();
    files.put(FILE, table());
    let mut front = front_with_slots(&files);
    assert_eq!(rows_shown(&mut front, Mode::TimeTrial, 3)[0][0], "ROW0");
    front.won = true;
    front.result = (1_000_000, crate::scores::Time::default());
    front.mode = Mode::Training;
    front.level = 8;
    front.show_high_scores();
    assert_eq!(slot_name(&front, 151 + 3), text("ROW0"), "pushed down a row");
    key(&mut front, ENTER, 1_000);
    assert_eq!(files.get(FILE), Some(table()), "not written");
}

#[test]
fn a_folder_with_no_scores_shows_the_engine_s_own_rows_best_first() {
    let files = Files::default();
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
    assert_eq!(files.get(FILE), None, "showing the scores makes no file");
}

#[test]
fn the_first_result_kept_makes_the_file_with_any_campaign_score_above_0() {
    let files = Files::default();
    let mut front = front_with_slots(&files);
    front.mode = Mode::Modern;
    front.level = 3;
    front.won = true;
    front.result = (0, crate::scores::Time::of_clock(20 * 65));
    front.show_high_scores();
    assert!(
        front.typing.is_none(),
        "a score of 0 ties with the bottom row and stays out"
    );
    assert_eq!(files.get(FILE), None, "not written");

    front.result = (1, crate::scores::Time::of_clock(20 * 65));
    front.show_high_scores();
    key(&mut front, SCAN_A, 1_000);
    key(&mut front, ENTER, 1_020);
    assert_eq!(files.get(FILE).unwrap()[..6], [&b"OTHS"[..], &[1, 0]].concat());
    let rows = rows_shown(&mut front, Mode::Modern, 3);
    assert_eq!(rows[8], ["DMA DESIGN", "5000", "59mins 59secs"]);
    assert_eq!(rows[9], ["A", "1", "1mins 5secs"]);
    assert_eq!(rows_shown(&mut front, Mode::Modern, 4)[9][1], "0");
}

#[test]
fn the_engine_s_top_row_goes_to_a_campaign_score_above_45000() {
    let files = Files::default();
    let mut front = front_with_slots(&files);
    front.mode = Mode::Modern;
    front.level = 3;
    front.won = true;
    front.result = (45_000, crate::scores::Time::of_clock(20 * 65));
    front.show_high_scores();
    key(&mut front, SCAN_A, 1_000);
    key(&mut front, ENTER, 1_020);
    let rows = rows_shown(&mut front, Mode::Modern, 3);
    assert_eq!(rows[0], ["DMA DESIGN", "45000", "59mins 59secs"]);
    assert_eq!(rows[1], ["A", "45000", "1mins 5secs"], "a tie goes below");
    assert_eq!(rows[2][1], "40000");

    front.won = true;
    front.result = (45_001, crate::scores::Time::of_clock(20 * 65));
    front.show_high_scores();
    key(&mut front, ENTER, 2_000);
    let rows = rows_shown(&mut front, Mode::Modern, 3);
    assert_eq!(rows[0], ["", "45001", "1mins 5secs"]);
    assert_eq!(rows[1], ["DMA DESIGN", "45000", "59mins 59secs"]);
    assert_eq!(rows[2], ["A", "45000", "1mins 5secs"]);
    assert_eq!(rows[9][1], "10000", "two rows have dropped off the bottom");
}

#[test]
fn the_engine_s_rows_take_a_time_trial_with_more_than_the_bottom_row_s_time_left() {
    let files = Files::default();
    let mut front = front_with_slots(&files);
    win_time_trial(&mut front, 0, 1);
    assert!(front.typing.is_none(), "a tie with the bottom row stays out");
    assert_eq!(files.get(FILE), None, "not written");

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
fn the_original_s_table_is_imported_as_the_scores_are_shown_and_left_where_it_is() {
    let files = Files::default();
    files.put(ORIGINAL_FILE, original_table());
    let mut front = front_with_slots(&files);
    assert_eq!(files.get(FILE), None, "not before the scores are shown");
    let rows = rows_shown(&mut front, Mode::TimeTrial, 3);
    assert_eq!(rows[0], ["ROW0", "100", "3mins 20secs"]);
    assert_eq!(rows[9], ["ROW9", "100", "0mins 20secs"]);
    assert_eq!(files.get(FILE), Some(table()));

    win_time_trial(&mut front, 100, 150);
    key(&mut front, SCAN_A, 1_100);
    key(&mut front, ENTER, 1_120);
    assert_eq!(cell(&files, 3, 0), text("A"));
    assert_eq!(cell(&files, 4, 0), text("ROW3"));
    assert_eq!(files.get(ORIGINAL_FILE), Some(original_table()), "never written");
}

#[test]
fn a_folder_with_both_shows_opentank_s_scores() {
    let files = Files::default();
    files.put(ORIGINAL_FILE, original_table());
    files.put(FILE, Scores::default().seal([]).unwrap());
    let mut front = front_with_slots(&files);
    assert_eq!(rows_shown(&mut front, Mode::TimeTrial, 3)[0][0], "DMA DESIGN");
    assert_eq!(files.get(FILE), Some(Scores::default().seal([]).unwrap()));
}

#[test]
fn an_original_table_that_does_not_read_is_warned_of_and_the_engine_s_rows_take_results() {
    let files = Files::default();
    let short = original_table()[..360_000].to_vec();
    files.put(ORIGINAL_FILE, short.clone());
    let mut front = front_with_slots(&files);
    let (rows, logs) = logged(|| rows_shown(&mut front, Mode::TimeTrial, 3));
    assert_eq!(rows[0], ["DMA DESIGN", "0", "0mins 10secs"]);
    assert_eq!(warnings(&logs), 1);
    assert_eq!(files.get(FILE), None, "nothing to keep yet");

    win_time_trial(&mut front, 0, 11);
    key(&mut front, SCAN_A, 1_100);
    key(&mut front, ENTER, 1_120);
    assert_eq!(cell(&files, 0, 0), text("A"));
    assert_eq!(cell(&files, 1, 0), text("DMA DESIGN"));
    assert_eq!(files.get(ORIGINAL_FILE), Some(short), "never written");
}

/// [`table`] as a build with a newer format wrote it, and with its checksum broken.
fn refused_tables() -> [Vec<u8>; 2] {
    let mut newer = table();
    newer[4] = 2;
    let mut damaged = table();
    *damaged.last_mut().unwrap() ^= 1;
    [newer, damaged]
}

#[test]
fn scores_this_build_does_not_read_are_set_aside_and_the_next_result_is_kept() {
    for refused in refused_tables() {
        let files = Files::default();
        files.put(FILE, refused.clone());
        let mut front = front_with_slots(&files);
        let ((), logs) = logged(|| win_time_trial(&mut front, 0, 11));
        assert_eq!(warnings(&logs), 1);
        assert_eq!(files.get(FILE), None, "moved out of the way");
        assert_eq!(files.get(ASIDE), Some(refused.clone()));
        assert_eq!(slot_name(&front, 151 + 3), text("DMA DESIGN"));
        let ((), logs) = logged(|| {
            key(&mut front, SCAN_A, 1_100);
            key(&mut front, ENTER, 1_120);
        });
        assert_eq!(warnings(&logs), 0);
        assert_eq!(cell(&files, 0, 0), text("A"));
        assert_eq!(cell(&files, 1, 0), text("DMA DESIGN"));
        assert_eq!(files.get(ASIDE), Some(refused), "kept as it was");
    }
}

#[test]
fn scores_set_aside_take_the_next_free_number_and_leave_the_original_s_table_to_import() {
    let [newer, damaged] = refused_tables();
    let files = Files::default();
    files.put(ASIDE, newer.clone());
    files.put("SAVES\\bad_3_SCORES.SAV", b"an older one".to_vec());
    files.put(FILE, damaged.clone());
    files.put(ORIGINAL_FILE, original_table());
    let mut front = front_with_slots(&files);
    assert_eq!(rows_shown(&mut front, Mode::TimeTrial, 3)[0][0], "ROW0");
    assert_eq!(files.get(ASIDE), Some(newer.clone()), "never replaced");
    assert_eq!(files.get("SAVES\\bad_2_SCORES.SAV"), Some(damaged));
    assert_eq!(files.get(FILE), Some(table()), "the import");

    files.put(FILE, newer.clone());
    assert_eq!(rows_shown(&mut front, Mode::TimeTrial, 3)[0][0], "ROW0");
    assert_eq!(files.get("SAVES\\bad_4_SCORES.SAV"), Some(newer));
    assert_eq!(
        files.get("SAVES\\bad_3_SCORES.SAV"),
        Some(b"an older one".to_vec())
    );
}

#[test]
fn scores_that_cannot_be_set_aside_show_the_engine_s_rows_and_are_never_written_over() {
    for refused in refused_tables() {
        let files = Files::default();
        files.1.set(true);
        files.put(FILE, refused.clone());
        files.put(ORIGINAL_FILE, original_table());
        let mut front = front_with_slots(&files);
        let ((), logs) = logged(|| win_time_trial(&mut front, 0, 11));
        assert_eq!(warnings(&logs), 1, "once as the screen opens");
        assert_eq!(slot_name(&front, 151 + 3), text("DMA DESIGN"));
        assert!(front.typing.is_some(), "the result takes the top row");
        let ((), logs) = logged(|| {
            key(&mut front, SCAN_A, 1_100);
            key(&mut front, ENTER, 1_120);
        });
        assert_eq!(warnings(&logs), 1, "the result is not kept");
        assert_eq!(slot_name(&front, 151), text("A"));
        assert_eq!(files.get(FILE), Some(refused), "left as it was");
        assert_eq!(files.get(ASIDE), None);
    }
}
