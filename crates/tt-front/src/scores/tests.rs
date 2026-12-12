use tt_formats::envelope::Save as _;
use tt_formats::text::units;

use super::table::{FILE, ORIGINAL_FILE};
use super::*;
use crate::Mode;
use crate::kept::Imported as _;

/// The bytes of a table in the original's layout, and of one of its blocks and cells.
const TABLE_BYTES: usize = 360_001;
const BLOCK_BYTES: usize = 9_000;
const CELL_BYTES: usize = 300;
const LAST_BYTE: u8 = 26;

/// A table in the original's layout whose cell in `column` of `row` of `block` holds the text
/// `cell` gives it.
pub(crate) fn original(cell: impl Fn(usize, usize, usize) -> String) -> Vec<u8> {
    let mut bytes = vec![0; TABLE_BYTES];
    bytes[TABLE_BYTES - 1] = LAST_BYTE;
    for block in 0..40 {
        for row in 0..ROWS {
            for column in 0..3 {
                let at = block * BLOCK_BYTES + (row * 3 + column) * CELL_BYTES;
                for (index, character) in units(&cell(block, row, column)).into_iter().enumerate() {
                    bytes[at + 2 * index..at + 2 * index + 2].copy_from_slice(&character.to_le_bytes());
                }
            }
        }
    }
    bytes
}

/// A table in the original's layout whose every row is of its block and row alone.
fn numbered() -> Vec<u8> {
    original(|block, row, column| match column {
        0 => format!("B{block}R{row}"),
        1 => (1_000 * block + row).to_string(),
        _ => format!("{block}mins {row}secs"),
    })
}

fn shown(table: &Table, row: usize) -> [String; 3] {
    Column::ALL.map(|column| String::from_utf16(&table.rows[row].text(column)).unwrap())
}

#[test]
fn a_time_text_reads_right_only_with_one_digit_of_minutes() {
    assert_eq!(time_text(3, 7), "3mins 7secs");
    assert_eq!(seconds_of("3mins 7secs"), 187);
    assert_eq!(seconds_of("12mins 34secs"), 720);
    assert_eq!(seconds_of(""), 0);
}

#[test]
fn the_clock_splits_into_hours_minutes_and_seconds() {
    let time = Time::of_clock(20 * 3_725 + 19);
    assert_eq!((time.hours, time.minutes, time.seconds), (1, 2, 5));
}

#[test]
fn atoi_skips_spaces_and_stops_at_the_first_other_byte() {
    assert_eq!(atoi(b"  50000x"), 50_000);
    assert_eq!(atoi(b"-12"), -12);
    assert_eq!(atoi(b"s7"), 0);
}

#[test]
fn the_files_are_opentank_s_own_and_the_original_s() {
    assert_eq!(FILE, "SAVES\\SCORES.SAV");
    assert_eq!(ORIGINAL_FILE, "data\\hstable");
}

#[test]
fn the_scores_start_with_the_engine_s_own_rows_best_first() {
    let scores = Scores::default();
    let campaign = scores.table(Mode::Future, 7).unwrap();
    assert_eq!(shown(campaign, 0), ["DMA DESIGN", "45000", "59mins 59secs"]);
    assert_eq!(shown(campaign, 9), ["DMA DESIGN", "0", "59mins 59secs"]);
    assert_eq!(campaign, &Table::fresh_campaign());
    let shared = scores.table(Mode::Training, 0).unwrap();
    assert_eq!(shown(shared, 0), ["DMA DESIGN", "0", "0mins 10secs"]);
    assert_eq!(shown(shared, 9), ["DMA DESIGN", "0", "0mins 1secs"]);
}

#[test]
fn training_and_the_time_trial_share_a_table_and_a_ninth_level_has_none() {
    let mut scores = Scores::default();
    scores.table_mut(Mode::Training, 3).unwrap().rows[0].score = 7;
    assert_eq!(scores.table(Mode::TimeTrial, 3).unwrap().rows[0].score, 7);
    assert_eq!(scores.table(Mode::TimeTrial, 4).unwrap().rows[0].score, 0);
    assert_eq!(scores.table(Mode::Modern, 3).unwrap().rows[0].score, 45_000);
    for mode in Mode::ALL {
        assert!(scores.table(mode, 7).is_some(), "{mode:?}");
        assert!(scores.table(mode, 8).is_none(), "{mode:?}");
        assert!(scores.table_mut(mode, 8).is_none(), "{mode:?}");
    }
}

#[test]
fn the_scores_come_back_as_they_were_saved() {
    let mut scores = Scores::default();
    let row = &mut scores.table_mut(Mode::Medieval, 2).unwrap().rows[4];
    row.name = RowName::of(&units("A KNIGHT"));
    row.score = 31_337;
    let bytes = scores.seal([]).unwrap();
    assert_eq!(bytes[..6], [&b"OTHS"[..], &[1, 0]].concat());
    assert_eq!(Scores::open(&bytes), Ok(scores));
    assert!(Scores::open(&Scores::default().seal([]).unwrap()[1..]).is_err());
}

#[test]
fn an_original_table_imports_with_every_row_in_its_mode_s_level() {
    let bytes = numbered();
    assert_eq!(bytes.len(), 360_001);
    let scores = Scores::from_original(&bytes).unwrap();
    for (mode, level, block) in [
        (Mode::StoneAge, 0, 0),
        (Mode::Modern, 3, 19),
        (Mode::Future, 7, 31),
        (Mode::Training, 0, 32),
        (Mode::TimeTrial, 3, 35),
        (Mode::TimeTrial, 7, 39),
    ] {
        let table = scores.table(mode, level).unwrap();
        for row in [0, 9] {
            assert_eq!(
                shown(table, row),
                [
                    format!("B{block}R{row}"),
                    (1_000 * block + row).to_string(),
                    format!("{block}mins {row}secs"),
                ],
                "{mode:?} {level}"
            );
        }
    }
}

#[test]
fn an_empty_cell_imports_as_0_and_padded_seconds_as_their_number() {
    let scores = Scores::from_original(&original(|_, row, column| match (row, column) {
        (0, 2) => "1mins 00secs".to_owned(),
        (1, 0) => "N".repeat(149),
        _ => String::new(),
    }))
    .unwrap();
    let table = scores.table(Mode::StoneAge, 0).unwrap();
    assert_eq!(shown(table, 0), ["", "0", "1mins 0secs"]);
    assert_eq!(shown(table, 1), ["N".repeat(149).as_str(), "0", "0mins 0secs"]);
}

#[test]
fn an_original_table_of_another_size_is_not_imported() {
    let bytes = numbered();
    for other in [&bytes[..360_000], &[&bytes[..], &[0]].concat(), &[]] {
        assert_eq!(
            Scores::from_original(other),
            Err(format!(
                "{} bytes, where the original's table is 360001",
                other.len()
            ))
        );
    }
}

#[test]
fn an_original_table_with_a_cell_that_does_not_read_is_not_imported() {
    let with = |column: usize, text: &'static str| {
        Scores::from_original(&original(|block, row, at| {
            if (block, row, at) == (35, 4, column) {
                text.to_owned()
            } else {
                String::new()
            }
        }))
    };
    for score in ["12a", "-5", "+5", " 5", "4294967296"] {
        assert_eq!(
            with(1, score),
            Err(format!("row 4 of block 35: {score:?} is no score")),
        );
    }
    assert!(with(1, "4294967295").is_ok());
    for time in [
        "3mins",
        "3mins 7",
        "3 mins 7secs",
        "mins secs",
        "3mins -7secs",
        "7secs",
    ] {
        assert_eq!(
            with(2, time),
            Err(format!("row 4 of block 35: {time:?} is no time")),
        );
    }
    let mut endless = numbered();
    let at = 35 * BLOCK_BYTES + 4 * 3 * CELL_BYTES;
    endless[at..at + CELL_BYTES].fill(b'N');
    assert_eq!(
        Scores::from_original(&endless),
        Err("row 4 of block 35: a cell's text has no end".to_owned())
    );
}

/// The rows of the installed table, and those of its campaign levels.
const INSTALLED_ROWS: usize = 400;
const INSTALLED_CAMPAIGN_ROWS: usize = 320;

/// The installed table of the 2000 pressing, which keeps it in the game's cabinet. The 1999
/// pressing keeps its copy in another cabinet, and the test passes without reading it.
#[test]
#[ignore = "needs OPENTANK_IMAGE"]
fn the_disc_s_own_table_imports_with_every_row() {
    use tt_disc::disc::Disc;
    use tt_disc::installer::{DataTrack, GameCabinet};
    use tt_disc::testutil::real::{self, Pressing};

    let disc = Disc::open(real::image()).expect("the image opens");
    let source = DataTrack::read(disc.data_track().expect("a data track")).expect("the volume reads");
    let game = GameCabinet::open(&source).expect("the cabinet opens");
    let stored = game
        .cabinet()
        .files()
        .iter()
        .find(|file| file.is_stored() && file.name().eq_ignore_ascii_case("hstable"));
    let Some(file) = stored else {
        assert_eq!(real::pressing(), Pressing::Of1999, "the 2000 pressing holds it");
        return;
    };
    let mut bytes = Vec::new();
    game.extract(file, &mut bytes).expect("the table extracts");
    assert_eq!(bytes.len(), TABLE_BYTES);
    let scores = Scores::from_original(&bytes).expect("the table imports");
    let tables = |modes: &[Mode]| -> Vec<[String; 3]> {
        modes
            .iter()
            .flat_map(|mode| (0..8).map(|level| scores.table(*mode, level).unwrap()))
            .flat_map(|table| (0..ROWS).map(|row| shown(table, row)))
            .collect()
    };
    let campaign = tables(&Mode::ALL[..4]);
    assert_eq!(campaign.len(), INSTALLED_CAMPAIGN_ROWS);
    assert!(
        campaign
            .iter()
            .all(|row| row == &["DMA DESIGN", "50000", "59mins 59secs"])
    );
    let shared = tables(&[Mode::TimeTrial]);
    assert_eq!(campaign.len() + shared.len(), INSTALLED_ROWS);
    assert!(shared.iter().all(|row| row[0] == "DMA DESIGN"));
    assert_eq!(Scores::open(&scores.seal([]).unwrap()), Ok(scores));
}
