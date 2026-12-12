mod rows;

use std::hash::{DefaultHasher, Hash as _, Hasher as _};

use tt_formats::Parse as _;
use tt_formats::kali::Pack;
use tt_formats::testutil::TempDir;
use tt_platform::{Display, Event, Key, MouseButton, Place, Platform};
use tt_sound::Settings;
use tt_world::local::panel::RadarClock;

use super::*;
use crate::play::session::{Opening, Stage, level_loop};
use crate::play::unpacked;
use crate::play::{APP, Audio, Carried, ONE_PLATFORM, open_window};

/// A value small enough to stand for a state, with one field to change.
fn value(flag: bool) -> (bool, Vec<u32>, String) {
    (flag, (0..50).map(|n| n * 1_000).collect(), "A STATE".to_owned())
}

/// The bytes of a quicksave before its payload: the magic, the format, the level, and the
/// engine's version after its length.
fn header_length() -> usize {
    8 + envelope::ENGINE.len()
}

/// The value of a quicksave's `bytes` of the level at place `level`, as a `T` in the newest
/// format's layout.
fn decode_plain<T: serde::de::DeserializeOwned>(bytes: &[u8], level: u8) -> Result<T, Refused> {
    open(bytes, level)?.decode().map_err(Refused::Save)
}

#[test]
fn a_quicksave_comes_back_as_it_was_saved() {
    let bytes = encode(4, &value(true)).unwrap();
    assert_eq!(bytes[..7], [&b"OTQS"[..], &[5, 0, 4]].concat());
    assert_eq!(
        decode_plain::<(bool, Vec<u32>, String)>(&bytes, 4).unwrap(),
        value(true)
    );
}

#[test]
fn a_file_without_the_header_is_no_quicksave() {
    let no_save = |bytes: &[u8]| matches!(decode(bytes, 0), Err(Refused::Save(envelope::Refused::NotASave)));
    assert!(no_save(b"OTQ"));
    assert!(no_save(b"PNG\x01\x00\x00\x00\x00"));
    let mut cut = encode(0, &value(false)).unwrap();
    cut.truncate(header_length() + 2);
    assert!(no_save(&cut));
}

#[test]
fn a_quicksave_of_another_format_is_refused_from_its_header_alone() {
    for format in [2, 6] {
        let mut bytes = encode(3, &value(false)).unwrap();
        bytes.truncate(header_length());
        bytes[4] = format;
        bytes.extend_from_slice(b"anything at all");
        let refused = decode(&bytes, 3).unwrap_err();
        assert!(
            matches!(
                refused,
                Refused::Save(envelope::Refused::Format { found, .. }) if found == u16::from(format)
            ),
            "format {format}"
        );
        assert_eq!(refused.text(), "Can't load, wrong version!");
    }
}

#[test]
fn a_quicksave_of_another_level_is_refused_with_the_level_it_holds() {
    let bytes = encode(7, &value(false)).unwrap();
    let refused = decode(&bytes, 0).unwrap_err();
    assert!(matches!(refused, Refused::Level(7)));
    assert_eq!(refused.text(), "Can't load, Wrong level!");
}

#[test]
fn a_quicksave_with_any_one_byte_changed_is_refused() {
    let bytes = encode(2, &value(false)).unwrap();
    for at in 0..bytes.len() {
        let mut changed = bytes.clone();
        changed[at] ^= 1;
        assert!(
            decode_plain::<(bool, Vec<u32>, String)>(&changed, 2).is_err(),
            "byte {at}"
        );
    }
    let mut changed = bytes;
    *changed.last_mut().unwrap() ^= 1;
    assert_eq!(
        decode(&changed, 2).unwrap_err().text(),
        "Can't load, bad quicksave!"
    );
}

#[test]
fn two_quicksaves_that_differ_in_one_value_do_not_line_up() {
    let a = encode(2, &value(false)).unwrap();
    let b = encode(2, &value(true)).unwrap();
    let longest = a[header_length()..]
        .iter()
        .zip(&b[header_length()..])
        .fold((0, 0), |(run, longest), (x, y)| {
            let run = if x == y { run + 1 } else { 0 };
            (run, longest.max(run))
        })
        .1;
    assert!(longest < 3, "{longest} bytes in a row are the same");
}

#[test]
fn a_quicksave_whose_state_does_not_decode_is_broken() {
    let bytes = encode(0, &[1_u8, 2, 3]).unwrap();
    let refused = decode(&bytes, 0).unwrap_err();
    assert!(matches!(refused, Refused::Save(envelope::Refused::Broken(_))));
    assert_eq!(refused.text(), "Can't load, bad quicksave!");
}

#[test]
fn a_missing_quicksave_is_refused_and_a_written_one_takes_the_place_of_the_last() {
    let dir = TempDir::new();
    let path = dir.path().join("quicksave.sav");
    let refused = read(&path, 0).unwrap_err();
    assert!(matches!(refused, Refused::Missing));
    assert_eq!(refused.text(), "Can't load, no quicksave!");
    write(&path, &encode(1, &value(false)).unwrap()).unwrap();
    write(&path, &encode(2, &value(false)).unwrap()).unwrap();
    assert!(matches!(read(&path, 0), Err(Refused::Level(2))));
    assert!(!path.with_extension("part").exists());
}

/// A small state as a quicksave of format 3 holds one, and the same with cheat mode after
/// it, as formats 4 and 5 do.
#[derive(Debug, PartialEq, Serialize, Deserialize)]
struct Before(u32, String);

#[derive(Debug, PartialEq, Serialize, Deserialize)]
struct After(u32, String, CheatMode);

impl From<Before> for After {
    fn from(Before(number, text): Before) -> Self {
        Self(number, text, CheatMode::default())
    }
}

impl Save<1> for After {
    const KIND: Kind<1> = QUICKSAVE;

    fn from_older(opened: &Opened<1>) -> Result<Self, envelope::Refused> {
        opened.decode::<Before>().map(Into::into)
    }
}

fn cheating() -> CheatMode {
    let mut mode = CheatMode::default();
    mode.turn_on();
    mode
}

#[test]
fn a_quicksave_carries_cheat_mode_after_the_rest() {
    let bytes = encode(1, &After(7, "A".to_owned(), cheating())).unwrap();
    let after = decode_as::<After>(&bytes, 1).unwrap();
    assert_eq!(after, After(7, "A".to_owned(), cheating()));
    let short = encode(1, &Before(7, "A".to_owned())).unwrap();
    assert!(
        matches!(
            decode_as::<After>(&short, 1),
            Err(Refused::Save(envelope::Refused::Broken(_)))
        ),
        "format 5 without cheat mode does not decode"
    );
}

#[test]
fn a_quicksave_of_format_3_loads_with_cheat_mode_off() {
    let format_3 = Kind {
        format: BEFORE_CHEATS,
        ..QUICKSAVE
    };
    let bytes = format_3.seal([1], &Before(7, "A".to_owned())).unwrap();
    assert_eq!(bytes[4..6], [3, 0]);
    assert_eq!(
        decode_as::<After>(&bytes, 1).unwrap(),
        After(7, "A".to_owned(), CheatMode::default())
    );
}

#[test]
fn a_quicksave_holds_only_the_groups_the_panel_has_buttons_for() {
    let last = Group::COUNT - 1;
    let group: Group = postcard::from_bytes(&[last]).unwrap();
    assert_eq!(postcard::to_stdvec(&group).unwrap(), [last]);
    assert!(postcard::from_bytes::<Group>(&[Group::COUNT]).is_err());
}

/// The passes played before F5 and after it.
const BEFORE: u64 = 300;
const AFTER: u64 = 200;

/// The milliseconds between two passes.
const PASS: u64 = 49;

/// The events of pass `pass` of the script: the crane flown about with the arrows and the
/// mouse, the magnet switched, group 2 shown, the panel hidden and its gauge switched, and
/// F5 pressed on pass [`BEFORE`] with no key held. The passes after it press keys of their own.
fn events(pass: u64) -> Vec<Event> {
    let down = |key| Event::KeyDown {
        key,
        place: Place(0),
        repeat: false,
    };
    let up = |key| Event::KeyUp { key, place: Place(0) };
    let moved = |across: f32, down: f32| Event::MouseMoved {
        across,
        down,
        x: 320.0,
        y: 240.0,
    };
    match pass {
        0 => vec![down(Key::RIGHT)],
        40 => vec![up(Key::RIGHT), down(Key::DOWN)],
        60 | 70 | 210 | 360 => vec![down(Key::G), up(Key::G)],
        80 => vec![up(Key::DOWN), moved(40.0, -25.0)],
        90 => vec![down(Key::NUM_3), up(Key::NUM_3)],
        100 => vec![down(Key::T), up(Key::T)],
        120 => vec![down(Key::TAB), up(Key::TAB)],
        130..160 => vec![moved(-12.0, 9.0)],
        170 => vec![Event::MouseDown(MouseButton::First)],
        171 => vec![Event::MouseUp(MouseButton::First)],
        200 => vec![down(Key::UP)],
        260 => vec![up(Key::UP)],
        BEFORE => vec![down(Key::F5), up(Key::F5)],
        301 => vec![down(Key::LEFT)],
        340 => vec![up(Key::LEFT), down(Key::SPACE), up(Key::SPACE)],
        350..380 => vec![moved(15.0, 4.0)],
        400 => vec![down(Key::T), up(Key::T)],
        420 => vec![down(Key::UP), down(Key::LEFT)],
        _ => Vec::new(),
    }
}

/// Plays passes `passes` of the script on `game`, one step to a pass as the loop's clock
/// gives them, ending each as the loop does.
fn play(game: &mut Loop<'_>, passes: std::ops::RangeInclusive<u64>) {
    for pass in passes {
        let now = pass * PASS;
        for event in events(pass) {
            assert_eq!(game.take_event(event, now), Some(false));
        }
        game.queue.poll(now);
        let keys = game.keys.take();
        game.run_step(keys);
        game.show().unwrap();
        game.end_pass();
        assert!(game.loading.is_none());
    }
}

/// The events of cheat mode's real-disc test. Shift is held from pass 1 to pass 8 while the
/// cycle key (right of the semicolon) is pressed on passes 1 to 7, which shows the first cheat
/// and moves on six to Stronks. The cheat key (left of Enter) follows on pass 9, and F5 on
/// pass 10. Shift's own code goes on the ring first, so each press of the cycle key is taken a
/// pass late, with the modifiers held then.
fn cheat_events(pass: u64) -> Vec<Event> {
    let down = |(key, place)| Event::KeyDown {
        key,
        place,
        repeat: false,
    };
    let up = |(key, place)| Event::KeyUp { key, place };
    let shift = (Key::LEFT_SHIFT, Place(225));
    let cycle = (Key(u32::from(b'\'')), Place(52));
    let make = (Key(u32::from(b'\\')), Place(49));
    let f5 = (Key::F5, Place(62));
    match pass {
        1 => vec![down(shift), down(cycle), up(cycle)],
        2..=7 => vec![down(cycle), up(cycle)],
        9 => vec![up(shift), down(make), up(make)],
        10 => vec![down(f5), up(f5)],
        _ => Vec::new(),
    }
}

/// Plays passes `passes` of [`cheat_events`] on `game` as [`play`] does.
fn play_cheats(game: &mut Loop<'_>, passes: std::ops::RangeInclusive<u64>) {
    for pass in passes {
        let now = pass * PASS;
        for event in cheat_events(pass) {
            assert_eq!(game.take_event(event, now), Some(false));
        }
        game.queue.poll(now);
        let keys = game.keys.take();
        game.run_step(keys);
        game.show().unwrap();
        game.end_pass();
    }
}

/// The bytes of the state a quicksave of `game` holds, and their hash.
fn hashed(game: &Loop<'_>) -> (Vec<u8>, u64) {
    let bytes = postcard::to_stdvec(&game.game.save()).unwrap();
    let mut hasher = DefaultHasher::new();
    bytes.hash(&mut hasher);
    (bytes, hasher.finish())
}

#[test]
#[ignore = "needs OPENTANK_IMAGE"]
fn a_quicksave_loaded_into_a_fresh_set_up_plays_on_as_the_level_did_after_the_save() {
    let (_files, data) = unpacked::own();
    let bytes = data.read_pack().unwrap();
    let pack = Pack::parse(&bytes).unwrap();
    let _platform_held = ONE_PLATFORM
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let mut platform = Platform::headless(APP).unwrap();
    let mut window = open_window(&mut platform, Display::default()).unwrap();
    let silent = Settings {
        effects: false,
        music: false,
        ..Settings::default()
    };
    let mut audio = Audio::open(&platform, &data, &pack, silent);
    for level in [0, 6] {
        let stage = Stage::read(&pack, level).unwrap();
        let pages = stage.pages().unwrap();
        let art = stage.art(&pages).unwrap();
        let opening = || Opening {
            carried: Carried::default(),
            options: crate::play::options::Options::default(),
            slot: Slot {
                path: data.quicksave_path(),
                level,
            },
            menu: None,
            view: None,
        };
        let mut game = level_loop(
            &stage,
            stage.level_art(&art),
            (&mut window, &mut audio),
            opening(),
            None,
        )
        .unwrap();
        play(&mut game, 0..=BEFORE);
        let at_save = hashed(&game);
        play(&mut game, BEFORE + 1..=BEFORE + AFTER);
        let played_on = hashed(&game);
        drop(game);

        let saved = read(&data.quicksave_path(), level).expect("F5 wrote the quicksave");
        let mut loaded = level_loop(
            &stage,
            stage.level_art(&art),
            (&mut window, &mut audio),
            opening(),
            Some(saved),
        )
        .unwrap();
        assert_eq!(hashed(&loaded).1, at_save.1, "level {level} as loaded");
        play(&mut loaded, BEFORE + 1..=BEFORE + AFTER);
        let loaded_on = hashed(&loaded);
        tracing::info!(
            "level {level}: {} bytes of state, hash {:016x} after the save and {:016x} {AFTER} passes on",
            at_save.0.len(),
            at_save.1,
            played_on.1
        );
        assert_ne!(at_save.1, played_on.1, "level {level} moves on after the save");
        assert!(loaded_on.0 == played_on.0, "level {level} plays on as it did");
    }
}

/// The quicksave state of levels 0 and 6 under the script: the length of its bytes and their
/// hash at the save, and the hash again [`AFTER`] passes on. A pin moves with a new quicksave
/// format, declared in the same commit, and with a change that is meant to alter what the
/// world computes, which repins it in the same commit. Anything else that moves one has
/// changed the shape of saved data or what the world computes by mistake.
const SAVED_STATES: [(u8, usize, u64, u64); 2] = [
    (0, 460_039, 0xc613_d877_e584_ce8f, 0x252c_baba_a3fc_044e),
    (6, 472_924, 0x1cc8_1e2e_2f38_3f35, 0xc082_c4a2_6d54_6fe0),
];

#[test]
#[ignore = "needs OPENTANK_IMAGE"]
fn the_quicksave_state_of_levels_0_and_6_keeps_its_pinned_length_and_hashes() {
    let (_files, data) = unpacked::own();
    let bytes = data.read_pack().unwrap();
    let pack = Pack::parse(&bytes).unwrap();
    let _platform_held = ONE_PLATFORM
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let mut platform = Platform::headless(APP).unwrap();
    let mut window = open_window(&mut platform, Display::default()).unwrap();
    let silent = Settings {
        effects: false,
        music: false,
        ..Settings::default()
    };
    let mut audio = Audio::open(&platform, &data, &pack, silent);
    for (level, length, at_save, played_on) in SAVED_STATES {
        let stage = Stage::read(&pack, level).unwrap();
        let pages = stage.pages().unwrap();
        let art = stage.art(&pages).unwrap();
        let opening = Opening {
            carried: Carried::default(),
            options: crate::play::options::Options::default(),
            slot: Slot {
                path: data.quicksave_path(),
                level,
            },
            menu: None,
            view: None,
        };
        let mut game = level_loop(
            &stage,
            stage.level_art(&art),
            (&mut window, &mut audio),
            opening,
            None,
        )
        .unwrap();
        play(&mut game, 0..=BEFORE);
        let (saved, saved_hash) = hashed(&game);
        play(&mut game, BEFORE + 1..=BEFORE + AFTER);
        let (_, played_hash) = hashed(&game);
        assert_eq!(
            (saved.len(), saved_hash, played_hash),
            (length, at_save, played_on),
            "level {level}: length and hash at the save, hash {AFTER} passes on"
        );
    }
}

#[test]
#[ignore = "needs OPENTANK_IMAGE"]
fn cheat_mode_goes_into_the_quicksave_and_comes_back_on_without_the_flag() {
    let (_files, data) = unpacked::own();
    let bytes = data.read_pack().unwrap();
    let pack = Pack::parse(&bytes).unwrap();
    let _platform_held = ONE_PLATFORM
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let mut platform = Platform::headless(APP).unwrap();
    let mut window = open_window(&mut platform, Display::default()).unwrap();
    let silent = Settings {
        effects: false,
        music: false,
        ..Settings::default()
    };
    let mut audio = Audio::open(&platform, &data, &pack, silent);
    let level = 0;
    let stage = Stage::read(&pack, level).unwrap();
    let pages = stage.pages().unwrap();
    let art = stage.art(&pages).unwrap();
    let opening = |cheats| Opening {
        carried: Carried {
            cheats,
            ..Carried::default()
        },
        options: crate::play::options::Options::default(),
        slot: Slot {
            path: data.quicksave_path(),
            level,
        },
        menu: None,
        view: None,
    };
    let mut game = level_loop(
        &stage,
        stage.level_art(&art),
        (&mut window, &mut audio),
        opening(true),
        None,
    )
    .unwrap();
    play_cheats(&mut game, 0..=10);
    let at_save = game.game.save();
    assert_eq!(at_save.cheat_mode.line().as_deref(), Some("Stronks ON"));
    drop(game);

    let saved = read(&data.quicksave_path(), level).expect("F5 wrote the quicksave");
    assert_eq!(saved, at_save);
    let mut loaded = level_loop(
        &stage,
        stage.level_art(&art),
        (&mut window, &mut audio),
        opening(false),
        Some(saved),
    )
    .unwrap();
    assert_eq!(
        *loaded.game.world.cheat_mode(),
        at_save.cheat_mode,
        "on without --cheats"
    );
    play_cheats(&mut loaded, 9..=9);
    play_cheats(&mut loaded, 11..=11);
    assert_eq!(
        loaded.game.world.cheat_mode().line().as_deref(),
        Some("Stronks OFF"),
        "and its keys work"
    );
    drop(loaded);

    let (four, old) = older_formats(&at_save, level);
    let as_set_up = State {
        panel: PanelState {
            radar: RadarClock::default(),
            ..at_save.panel
        },
        ..at_save.clone()
    };
    assert_ne!(as_set_up, at_save, "the save is on the radar's other parity");
    assert_eq!(four, as_set_up, "format 4 loads with the radar's clock as set up");
    assert_eq!(
        old,
        State {
            cheat_mode: CheatMode::default(),
            ..as_set_up
        }
    );
    let fresh = level_loop(
        &stage,
        stage.level_art(&art),
        (&mut window, &mut audio),
        opening(false),
        Some(old),
    )
    .unwrap();
    assert_eq!(
        fresh.game.world.cheat_mode().line(),
        None,
        "format 3 loads with cheat mode off"
    );
}

/// `state` sealed as a quicksave of format 4 and of format 3 on the level at place `level`,
/// each decoded.
fn older_formats(state: &State, level: u8) -> (State, State) {
    let play = PlayBeforePanel {
        play: state.play.clone(),
        panel_shown: state.panel.shown,
        panel_group: state.panel.group,
        panel_machine: state.panel.machine,
    };
    let format_4 = Kind {
        format: BEFORE_PANEL,
        ..QUICKSAVE
    };
    let before_panel = StateBeforePanel {
        world: state.world.clone(),
        play: play.clone(),
        cheat_mode: state.cheat_mode,
    };
    let four = decode(&format_4.seal([level], &before_panel).unwrap(), level).unwrap();
    let format_3 = Kind {
        format: BEFORE_CHEATS,
        ..QUICKSAVE
    };
    let before_cheats = StateBeforeCheats {
        world: state.world.clone(),
        play,
    };
    let three = decode(&format_3.seal([level], &before_cheats).unwrap(), level).unwrap();
    (four, three)
}

/// The events of the panel's real-disc test: 3 pressed on pass 1, which shows group 2, and F5
/// on pass 10, so the save follows 11 frames with the panel shown.
fn panel_events(pass: u64) -> Vec<Event> {
    let press = |key| {
        vec![
            Event::KeyDown {
                key,
                place: Place(0),
                repeat: false,
            },
            Event::KeyUp { key, place: Place(0) },
        ]
    };
    match pass {
        1 => press(Key::NUM_3),
        10 => press(Key::F5),
        _ => Vec::new(),
    }
}

#[test]
#[ignore = "needs OPENTANK_IMAGE"]
fn the_group_shown_and_the_radars_clock_come_back_from_the_quicksave() {
    let (_files, data) = unpacked::own();
    let bytes = data.read_pack().unwrap();
    let pack = Pack::parse(&bytes).unwrap();
    let _platform_held = ONE_PLATFORM
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let mut platform = Platform::headless(APP).unwrap();
    let mut window = open_window(&mut platform, Display::default()).unwrap();
    let silent = Settings {
        effects: false,
        music: false,
        ..Settings::default()
    };
    let mut audio = Audio::open(&platform, &data, &pack, silent);
    let level = 0;
    let stage = Stage::read(&pack, level).unwrap();
    let pages = stage.pages().unwrap();
    let art = stage.art(&pages).unwrap();
    let opening = || Opening {
        carried: Carried::default(),
        options: crate::play::options::Options::default(),
        slot: Slot {
            path: data.quicksave_path(),
            level,
        },
        menu: None,
        view: None,
    };
    let mut game = level_loop(
        &stage,
        stage.level_art(&art),
        (&mut window, &mut audio),
        opening(),
        None,
    )
    .unwrap();
    assert_eq!(game.game.world.panel().radar, RadarClock::default());
    for pass in 0..=10 {
        let now = pass * PASS;
        for event in panel_events(pass) {
            assert_eq!(game.take_event(event, now), Some(false));
        }
        game.queue.poll(now);
        let keys = game.keys.take();
        game.run_step(keys);
        game.show().unwrap();
        game.end_pass();
    }
    let at_save = game.game.world.panel();
    assert_eq!(at_save.group, Group::new(2).unwrap());
    assert!(at_save.shown);
    assert!(!at_save.radar.toggle, "the toggle flipped 11 times");
    drop(game);

    let saved = read(&data.quicksave_path(), level).expect("F5 wrote the quicksave");
    assert_eq!(saved.panel, at_save);
    let loaded = level_loop(
        &stage,
        stage.level_art(&art),
        (&mut window, &mut audio),
        opening(),
        Some(saved),
    )
    .unwrap();
    assert_eq!(loaded.game.world.panel(), at_save, "both come back as saved");
    assert_eq!(loaded.panel.group(), 2, "and the panel shows the group");
}

/// The steps of the runs that compare passes of one step with passes of several.
const STEPS: u64 = 600;

/// The steps a pass of the clock runs at most, as when the machine falls behind.
const STEPS_AT_ONCE: u64 = crate::play::clock::MOST_STEPS_AT_ONCE as u64;

/// The mouse's moves before step `step`: the crane flown across the map and back, so objects
/// come into view and leave it. Every move falls on a step a pass of [`STEPS_AT_ONCE`] starts
/// on, so passes of one step and passes of several take the same input.
fn moves(step: u64) -> Vec<Event> {
    let moved = |across: f32, down: f32| Event::MouseMoved {
        across,
        down,
        x: 320.0,
        y: 240.0,
    };
    if !step.is_multiple_of(STEPS_AT_ONCE) {
        return Vec::new();
    }
    match step {
        0..100 => vec![moved(40.0, 0.0)],
        150..250 => vec![moved(0.0, 40.0)],
        300..450 => vec![moved(-40.0, -30.0)],
        _ => Vec::new(),
    }
}

/// Plays [`STEPS`] steps of [`moves`] on `game`, `at_once` to a pass as the loop's clock gives
/// them, ending each pass as the loop does.
fn play_steps(game: &mut Loop<'_>, at_once: u64) {
    for pass in 0..STEPS / at_once {
        let first = pass * at_once;
        let now = first * PASS;
        for event in moves(first) {
            assert_eq!(game.take_event(event, now), Some(false));
        }
        game.queue.poll(now);
        let keys = game.keys.take();
        for _ in 0..at_once {
            game.run_step(keys);
        }
        game.show().unwrap();
        game.end_pass();
    }
}

#[test]
#[ignore = "needs OPENTANK_IMAGE"]
fn passes_of_several_steps_leave_the_world_as_passes_of_one_do() {
    let (_files, data) = unpacked::own();
    let bytes = data.read_pack().unwrap();
    let pack = Pack::parse(&bytes).unwrap();
    let _platform_held = ONE_PLATFORM
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let mut platform = Platform::headless(APP).unwrap();
    let mut window = open_window(&mut platform, Display::default()).unwrap();
    let silent = Settings {
        effects: false,
        music: false,
        ..Settings::default()
    };
    let mut audio = Audio::open(&platform, &data, &pack, silent);
    for level in [0, 6] {
        let stage = Stage::read(&pack, level).unwrap();
        let pages = stage.pages().unwrap();
        let art = stage.art(&pages).unwrap();
        let mut played = |at_once| {
            let opening = Opening {
                carried: Carried::default(),
                options: crate::play::options::Options::default(),
                slot: Slot {
                    path: data.quicksave_path(),
                    level,
                },
                menu: None,
                view: None,
            };
            let mut game = level_loop(
                &stage,
                stage.level_art(&art),
                (&mut window, &mut audio),
                opening,
                None,
            )
            .unwrap();
            play_steps(&mut game, at_once);
            (game.game.world.clone(), hashed(&game).0)
        };
        let one = played(1);
        let several = played(STEPS_AT_ONCE);
        assert!(several.0 == one.0, "level {level}: the world");
        assert!(several.1 == one.1, "level {level}: the quicksave's state");
    }
}
