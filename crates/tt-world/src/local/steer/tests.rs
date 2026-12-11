use tt_formats::Parse as _;
use tt_formats::testutil::trig_item_with;

use super::*;

/// The test tables, whose sine rises by 64 an angle to 65,536 at a quarter turn, with an
/// arcsine of 8 × the index and an arccosine of 1,024 less that.
fn trig() -> TrigTable {
    TrigTable::parse(&trig_item_with(|entry| entry * 8, |entry| 1_024 - entry * 8)).unwrap()
}

/// What the heading reads before its tables when map points (33, 0) and (35, 0) have no
/// sprite.
const NO_SPRITES: BeforeTables = BeforeTables {
    arcsines: 65_535,
    arccosines: 65_535,
};

#[test]
fn the_arrows_make_nine_codes_with_left_and_up_winning() {
    let code = |keys: Keys| direction_code(keys);
    assert_eq!(code(Keys::empty()), Keys::empty());
    assert_eq!(code(Keys::LEFT | Keys::RIGHT), Keys::LEFT);
    assert_eq!(code(Keys::RIGHT | Keys::UP | Keys::DOWN), Keys::UP | Keys::RIGHT);
    assert_eq!(code(Keys::DOWN | Keys::LEFT), Keys::DOWN | Keys::LEFT);
    let headings = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10].map(|code| code_heading(Keys::from_bits_retain(code)));
    assert_eq!(
        headings,
        [
            None,
            Some(2_048),
            Some(0),
            None,
            Some(3_072),
            Some(2_560),
            Some(3_584),
            None,
            Some(1_024),
            Some(1_536),
            Some(512)
        ]
    );
}

#[test]
fn a_pair_is_the_cosine_and_sine_of_the_headings_low_12_bits_times_the_speed() {
    let trig = trig();
    assert_eq!(pair(0, 131_072, &trig), [131_072, 0]);
    assert_eq!(pair(1_024, 100, &trig), [0, 100]);
    assert_eq!(pair(512, 65_536, &trig), [32_768, 32_768]);
    assert_eq!(pair(0u16.wrapping_sub(512), 65_536, &trig), [32_768, -32_768]);
    assert_eq!(pair(NO_HEADING, 65_536, &trig), [0, 0]);
    assert_eq!(pair(2_048, 0, &trig), [0, 0]);
    assert_eq!(pair(2_048, 3, &trig), [-3, 0]);
}

#[test]
fn a_length_is_a_whole_root_times_256() {
    assert_eq!(length_2d(0, 0), 0);
    assert_eq!(length_2d(3 * 65_536, 4 * 65_536), 5 * 65_536);
    assert_eq!(length_2d(-65_536, 0), 65_536);
    assert_eq!(length_2d(180, 0), 0);
    assert_eq!(length_2d(255, 0), 256);
    assert_eq!(length_2d(100_000, 0), 99_840);
}

#[test]
fn a_heading_comes_from_the_shorter_parts_share_of_the_length() {
    let trig = trig();
    assert_eq!(heading(0, 0, 100, &trig, NO_SPRITES), NO_HEADING);
    assert_eq!(heading(1_000, 0, 1_000, &trig, NO_SPRITES), 0);
    assert_eq!(heading(1_000, 500, 1_000, &trig, NO_SPRITES), 8 * 63);
    assert_eq!(heading(-1_000, 500, 1_000, &trig, NO_SPRITES), 2_048 - 8 * 63);
    assert_eq!(heading(-1_000, -500, 1_000, &trig, NO_SPRITES), 2_048 + 8 * 63);
    assert_eq!(
        heading(1_000, -500, 1_000, &trig, NO_SPRITES),
        0u16.wrapping_sub(8 * 63)
    );
    assert_eq!(heading(500, 1_000, 1_000, &trig, NO_SPRITES), 1_024 - 8 * 63);
    assert_eq!(heading(0, 1_000, 1_000, &trig, NO_SPRITES), 1_024);
}

#[test]
fn an_index_past_the_tables_is_held_at_their_last_entry() {
    let trig = trig();
    assert_eq!(heading(3_000, 2_000, 1_000, &trig, NO_SPRITES), 8 * 127);
}

#[test]
fn a_length_of_0_reads_the_sprite_numbers_before_the_tables() {
    let trig = trig();
    let headings = [(3_000, 2_000), (-3_000, 2_000), (-3_000, -2_000), (3_000, -2_000)]
        .map(|(a, b)| heading(a, b, 0, &trig, NO_SPRITES));
    assert_eq!(headings, [65_535, 2_049, 2_047, 1]);
    let sprites = BeforeTables {
        arcsines: 12,
        arccosines: 40,
    };
    assert_eq!(heading(3_000, 0, 0, &trig, sprites), 12);
    assert_eq!(heading(0, -3_000, 0, &trig, sprites), 40u16.wrapping_neg());
}

#[test]
fn holding_right_speeds_the_crane_up_to_its_top_speed() {
    let trig = trig();
    let mut steering = Steering::default();
    let numbers: Vec<_> = (0..11)
        .map(|_| steering.step(Keys::RIGHT, [0, 0], 0, &trig, NO_SPRITES).unwrap())
        .collect();
    assert_eq!(numbers[0], [1_024, -1_024]);
    assert_eq!(numbers[1], [2_048, -2_048]);
    assert_eq!(numbers[9], [10_240, -10_240]);
    assert_eq!(numbers[10], [10_240, -10_240]);
    assert_eq!((steering.speed(), steering.heading()), (1_310_720, 0));
}

#[test]
fn a_crane_let_go_slows_by_six_tenths_a_step_and_then_stops() {
    let trig = trig();
    let mut steering = Steering::default();
    for _ in 0..10 {
        steering.step(Keys::DOWN, [0, 0], 0, &trig, NO_SPRITES);
    }
    let mut speeds = Vec::new();
    let mut numbers = Vec::new();
    for _ in 0..8 {
        numbers.push(steering.step(Keys::empty(), [0, 0], 0, &trig, NO_SPRITES));
        speeds.push(steering.speed());
    }
    assert_eq!(speeds, [786_420, 471_845, 283_103, 169_859, 101_914, 0, 0, 0]);
    assert_eq!(numbers[0], Some([10_240, 10_240]));
    assert_eq!(numbers[5], Some([796, 796]));
    assert_eq!(numbers[6..], [None, None]);
    assert_eq!(steering, Steering::default());
}

#[test]
fn a_held_code_with_no_heading_heads_the_way_the_flyer_faces() {
    let trig = trig();
    let mut steering = Steering::default();
    let across = Pressed::default().with(Keys::LEFT | Keys::RIGHT);
    assert_eq!(
        steering.step(across, [0, 0], 512, &trig, NO_SPRITES),
        Some([1_024, 1_024])
    );
    assert_eq!(steering.heading(), 1_024);
    assert_eq!(
        steering.step(across, [0, 0], 0, &trig, NO_SPRITES),
        Some([2_048, 2_048])
    );
}

#[test]
fn a_move_order_carries_each_number_over_256_toward_0() {
    let flyer = ObjectNumber::new(7).unwrap();
    let order = move_order([10_240, -511], flyer, Player::new(0)).unwrap();
    assert_eq!(order.object, 7);
    assert_eq!(
        order.action,
        Action::MoveCrane {
            first: 40,
            second: -1
        }
    );
    let small = move_order([255, -255], flyer, Player::new(3)).unwrap();
    assert_eq!(small.action, Action::MoveCrane { first: 0, second: 0 });
    assert_eq!(move_order([256, 0], flyer, Player::new(4)), None);
}

#[test]
fn the_case_of_a_steps_code_adds_to_what_the_poll_found() {
    let polled = Pressed::from(Keys::UP);
    assert_eq!(polled.code, Keys::UP);
    let added = Pressed::from(Keys::empty()).with(Keys::RIGHT);
    assert_eq!(added.code, Keys::RIGHT);
    let both = polled.with(Keys::DOWN);
    assert_eq!(both.code, Keys::UP | Keys::DOWN);
    assert_eq!(code_heading(both.code), None);
    let mut kept = Steering::default();
    kept.step(Keys::RIGHT, [0, 0], 0, &trig(), NO_SPRITES);
    let speed = kept.speed();
    kept.step(both, [0, 0], 0, &trig(), NO_SPRITES);
    assert_eq!(
        (kept.heading(), kept.speed()),
        (0, speed + 131_072),
        "held, with the heading kept"
    );
    let mut steering = Steering::default();
    let trig = trig();
    assert!(
        steering
            .step(Pressed::default().with(Keys::RIGHT), [0, 0], 0, &trig, NO_SPRITES)
            .is_some()
    );
    assert_eq!(steering.heading(), 0);
}
