use super::*;

fn on() -> CheatMode {
    let mut mode = CheatMode::default();
    mode.turn_on();
    mode
}

#[test]
fn a_game_starts_with_cheat_mode_off_and_no_line() {
    let mode = CheatMode::default();
    assert!(!mode.is_on());
    assert_eq!(mode.line(), None);
    assert_eq!(on().line().as_deref(), Some("Cheat Mode Enabled"));
}

#[test]
fn the_first_press_shows_the_cheat_reached_and_each_press_while_it_shows_moves_on() {
    let mut mode = on();
    mode.cycle();
    assert_eq!(mode.reached(), Cheat::InstantWin);
    assert_eq!(mode.line().as_deref(), Some("Instant Win"));
    mode.cycle();
    assert_eq!(mode.line().as_deref(), Some("Repair Tank"));
    for _ in 0..CheatMode::SHOWN_STEPS {
        mode.count_down();
    }
    assert_eq!(mode.line().as_deref(), Some("Cheat Mode Enabled"));
    mode.cycle();
    assert_eq!(mode.reached(), Cheat::RepairTank, "shown again, not moved on");
}

#[test]
fn the_cycle_goes_round_every_cheat_and_back_to_the_first() {
    let mut mode = on();
    mode.cycle();
    for cheat in Cheat::ALL.iter().skip(1).chain([&Cheat::InstantWin]) {
        mode.cycle();
        assert_eq!(mode.reached(), *cheat);
    }
}

#[test]
fn making_a_switch_turns_it_over_and_names_its_state() {
    let mut mode = on();
    while mode.reached() != Cheat::Stronks {
        mode.cycle();
    }
    assert_eq!(mode.make(), Some(true));
    assert!(mode.has(Switches::STRONKS));
    assert_eq!(mode.line().as_deref(), Some("Stronks ON"));
    assert_eq!(mode.make(), Some(false));
    assert!(!mode.has(Switches::STRONKS));
    assert_eq!(mode.line().as_deref(), Some("Stronks OFF"));
}

#[test]
fn a_cheat_that_acts_once_switches_nothing() {
    let mut mode = on();
    assert_eq!(mode.make(), None);
    assert_eq!(mode.line().as_deref(), Some("Instant Win"));
    assert_eq!(
        mode,
        CheatMode {
            showing: CheatMode::SHOWN_STEPS,
            ..on()
        }
    );
}

#[test]
fn a_switch_counts_only_while_cheat_mode_is_on() {
    let mode = CheatMode {
        switches: Switches::BABANKS,
        ..CheatMode::default()
    };
    assert!(!mode.has(Switches::BABANKS));
}

#[test]
fn cheat_mode_saves_and_loads_in_postcard() {
    let mut mode = on();
    mode.cycle();
    mode.cycle();
    let bytes = postcard::to_stdvec(&mode).unwrap();
    assert_eq!(postcard::from_bytes::<CheatMode>(&bytes).unwrap(), mode);
    assert!(
        postcard::from_bytes::<Cheat>(&[12]).is_err(),
        "no cheat past the last"
    );
}
