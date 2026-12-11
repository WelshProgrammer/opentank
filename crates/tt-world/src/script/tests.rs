use tt_formats::player::Player;

use super::{ENDING_STEPS, Script, steps, whole_seconds};

#[test]
fn seconds_are_20_steps_and_back() {
    assert_eq!(steps(0), 0);
    assert_eq!(steps(120), 2_400);
    assert_eq!(steps(u32::MAX), -20, "the argument is signed");
    assert_eq!([0, 19, 20, 39, 2_400].map(whole_seconds), [0, 0, 1, 1, 120]);
    assert_eq!(whole_seconds(-39), -1, "toward 0");
}

#[test]
fn variables_flags_and_timers_follow_their_actions() {
    let mut script = Script::default();
    script.set_variable(3, 360);
    script.add_to_variable(3, 5);
    script.subtract_from_variable(3, 15);
    assert_eq!(script.variables()[3], 350);
    let variables = *script.variables();
    script.set_variable(64, 1);
    script.add_to_variable(64, 1);
    assert_eq!(
        *script.variables(),
        variables,
        "a variable past the 64 is left alone"
    );
    script.set_flag(1);
    assert_eq!(script.flags()[1], 1);
    script.clear_flag(1);
    assert_eq!(script.flags()[1], 0);

    assert!(
        script.timers().iter().all(|timer| !timer.running),
        "every timer starts stopped"
    );
    script.set_timer(10, 2);
    script.count_timers();
    assert_eq!(
        script.timers()[10].left,
        40,
        "a timer that is not running keeps its count"
    );
    script.start_timer(10);
    script.count_timers();
    script.read_timer(10, 30);
    assert_eq!((script.timers()[10].left, script.variables()[30]), (39, 1));
    script.stop_timer(10);
    assert!(!script.timers()[10].running);
}

#[test]
fn the_clock_changes_only_while_it_runs_and_stops_at_0() {
    let mut script = Script::default();
    assert_eq!(script.clock(), (0, false), "the clock starts stopped");
    script.set_clock(2);
    script.subtract_from_clock(10);
    assert_eq!(script.clock(), (40, false));
    script.start_clock();
    script.add_to_clock(5);
    script.subtract_from_clock(100);
    assert_eq!(script.clock(), (0, true));
    script.stop_clock();
    assert_eq!(script.clock(), (0, false));
}

#[test]
fn the_stack_brings_the_run_back_to_the_trigger_after_the_one_that_left() {
    let mut script = Script {
        current: 7,
        ..Script::default()
    };
    script.call(30);
    assert_eq!(script.jump.take(), Some(30));
    script.r#return();
    assert_eq!(script.jump.take(), Some(8));
    script.r#return();
    assert_eq!(
        script.jump.take(),
        Some(-1),
        "an empty stack gives the place before the first"
    );
}

#[test]
fn a_level_is_over_100_steps_after_its_winner_is_declared() {
    let mut script = Script::default();
    script.count_ending();
    assert_eq!(script.ending(), None);
    script.winner = Some(Player::new(1));
    script.count_ending();
    assert_eq!(
        script.ending().map(|ending| ending.steps_left),
        Some(ENDING_STEPS)
    );
    for _ in 0..ENDING_STEPS {
        script.count_ending();
        assert_eq!(script.ending().map(|ending| ending.over), Some(false));
    }
    script.winner = Some(Player::new(0));
    script.count_ending();
    let ending = script.ending().unwrap();
    assert_eq!(
        (ending.winner, ending.over),
        (Player::new(1), true),
        "the winner the end test first saw"
    );
}

#[test]
fn texts_samples_and_a_flag_turned_over() {
    let mut script = Script::default();
    script.show_text(4);
    script.clear_and_show_text(5);
    let shown: Vec<(u32, bool)> = script
        .texts()
        .iter()
        .map(|text| (text.number, text.clears_box))
        .collect();
    assert_eq!(shown, [(4, false), (5, true)]);
    script.play_sample(4, 64);
    assert_eq!(
        script
            .heard()
            .iter()
            .map(|heard| (heard.bank, heard.sample))
            .collect::<Vec<_>>(),
        [(4, 64)]
    );
    script.toggle_flag(9);
    assert_eq!(script.flags()[9], 1);
    script.toggle_flag(9);
    assert_eq!(script.flags()[9], 0);
}
