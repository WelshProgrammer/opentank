use std::hash::{DefaultHasher, Hash as _, Hasher as _};

use tt_formats::Parse as _;
use tt_formats::kali::Pack;
use tt_platform::{MouseButton, Place};
use tt_sound::Settings;

use super::*;
use crate::play::config;
use crate::play::quicksave::Slot;
use crate::play::session::{Opening, Stage, level_loop};
use crate::play::unpacked;
use crate::play::{APP, Audio, Carried, ONE_PLATFORM, open_window};

fn down(key: Key, usage: i32) -> Event {
    Event::KeyDown {
        key,
        place: Place(usage),
        repeat: false,
    }
}

fn up(key: Key, usage: i32) -> Event {
    Event::KeyUp {
        key,
        place: Place(usage),
    }
}

/// The places of the keys the options screen is driven with: Enter, the arrows and O.
const ENTER: (Key, i32) = (Key::RETURN, 40);
const RIGHT: (Key, i32) = (Key::RIGHT, 79);
const LEFT: (Key, i32) = (Key::LEFT, 80);
const DOWN: (Key, i32) = (Key::DOWN, 81);
const O: (Key, i32) = (Key::O, 18);

/// The pass the options screen opens on, after which no key or button is held, and the
/// passes played in all.
const OPENED_ON: u64 = 150;
const PASSES: u64 = 300;

/// The milliseconds between two passes.
const PASS_LENGTH: u64 = 49;

/// The events of pass `pass` of the level's script, which leaves nothing held across
/// [`OPENED_ON`].
fn events(pass: u64) -> Vec<Event> {
    let moved = |across: f32, down: f32| Event::MouseMoved {
        across,
        down,
        x: 320.0,
        y: 240.0,
    };
    match pass {
        0 => vec![down(Key::RIGHT, 79)],
        40 => vec![up(Key::RIGHT, 79), down(Key::DOWN, 81)],
        60 | 200 => vec![down(Key::G, 10), up(Key::G, 10)],
        80 => vec![up(Key::DOWN, 81), moved(40.0, -25.0)],
        100..130 => vec![moved(-12.0, 9.0)],
        170 => vec![Event::MouseDown(MouseButton::First)],
        171 => vec![Event::MouseUp(MouseButton::First)],
        180 => vec![down(Key::UP, 82)],
        240 => vec![up(Key::UP, 82)],
        _ => Vec::new(),
    }
}

/// Plays passes `passes` of the script on `game`, one step to a pass.
fn play(game: &mut Loop<'_>, passes: std::ops::RangeInclusive<u64>) {
    play_with(game, passes, |_| Vec::new());
}

/// Plays passes `passes` of the script on `game`, one step to a pass, with the events
/// `more` gives for a pass after the script's own.
fn play_with(game: &mut Loop<'_>, passes: std::ops::RangeInclusive<u64>, more: impl Fn(u64) -> Vec<Event>) {
    for pass in passes {
        let now = pass * PASS_LENGTH;
        for event in events(pass).into_iter().chain(more(pass)) {
            assert_eq!(game.take_event(event, now), Some(false));
        }
        game.queue.poll(now);
        let keys = game.keys.take();
        game.run_step(keys);
        game.show().unwrap();
        game.end_pass();
    }
}

fn hashed(game: &Loop<'_>) -> u64 {
    let bytes = postcard::to_stdvec(&game.game.save()).unwrap();
    let mut hasher = DefaultHasher::new();
    bytes.hash(&mut hasher);
    hasher.finish()
}

/// The keys pressed on the options screen, one to a pass: each volume down by 5 twice
/// and up once, the music and the effects switched on and off again, the speed, the draw
/// order, the UI scale, the scale, the full screen, the scaling and the zoom limit each
/// stepped, then down to the exit.
const MENU_KEYS: [(Key, i32); 29] = [
    DOWN, LEFT, LEFT, RIGHT, DOWN, LEFT, LEFT, RIGHT, DOWN, ENTER, ENTER, DOWN, ENTER, ENTER, DOWN, RIGHT,
    DOWN, RIGHT, DOWN, RIGHT, DOWN, LEFT, DOWN, RIGHT, DOWN, RIGHT, DOWN, RIGHT, DOWN,
];

/// Drives the options screen open over `game` with [`MENU_KEYS`], then Enter on the exit,
/// and gives the passes it took.
fn drive_menu(game: &mut Loop<'_>, open: &mut Open<'_>) -> u64 {
    let mut now = 0;
    for (key, usage) in MENU_KEYS.into_iter().chain([ENTER]) {
        now += 20;
        assert!(game.menu_event(open, down(key, usage), now));
        assert!(game.menu_event(open, up(key, usage), now));
        open.reading.repeat(now);
        if !game.menu_pass(open, now).unwrap() {
            return now / 20;
        }
    }
    for _ in 0..5 {
        now += 20;
        if !game.menu_pass(open, now).unwrap() {
            return now / 20;
        }
    }
    panic!("the options screen did not close");
}

/// Opens the options screen with O over `game`, `at` milliseconds in.
fn open_with_o<'a>(game: &mut Loop<'a>, at: u64) -> Open<'a> {
    assert_eq!(game.take_event(down(O.0, O.1), at), Some(false));
    assert!(std::mem::take(&mut game.menu_due), "O opens the options screen");
    assert!(
        game.queue.take(game.modifiers).is_none(),
        "O does not reach the game"
    );
    game.open_menu().expect("the loop has the options screen")
}

#[test]
#[ignore = "needs OPENTANK_IMAGE"]
fn a_level_plays_on_after_the_options_screen_as_it_would_have_without_it() {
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
    let front = FrontAssets::read(&pack).unwrap();
    let menu = Menu {
        front: &front,
        data: &data,
    };
    let stage = Stage::read(&pack, 0).unwrap();
    let pages = stage.pages().unwrap();
    let art = stage.art(&pages).unwrap();
    let opening = || Opening {
        carried: Carried::default(),
        options: Options::default(),
        slot: Slot {
            path: data.quicksave_path(),
            level: 0,
        },
        menu: Some(&menu),
        view: None,
    };

    let mut straight = level_loop(
        &stage,
        stage.level_art(&art),
        (&mut window, &mut audio),
        opening(),
        None,
    )
    .unwrap();
    play(&mut straight, 0..=PASSES);
    let straight_hash = hashed(&straight);
    drop(straight);

    let mut game = level_loop(
        &stage,
        stage.level_art(&art),
        (&mut window, &mut audio),
        opening(),
        None,
    )
    .unwrap();
    play(&mut game, 0..=OPENED_ON);
    let before = hashed(&game);
    assert_ne!(
        before, straight_hash,
        "the level moves on after the options screen"
    );
    let mut open = open_with_o(&mut game, OPENED_ON * PASS_LENGTH);
    let passes = drive_menu(&mut game, &mut open);
    game.close_menu(&open).unwrap();
    tracing::info!("the options screen ran {passes} passes");
    assert_eq!(hashed(&game), before, "the options screen steps nothing");
    assert_eq!(game.options.speed, Speed::Fast);
    assert_eq!(game.options.order, Order::Original);
    assert_eq!(game.options.ui_scale, UiScale::Whole(1));
    assert_eq!(game.options.zoom_limit.quarters(), 9);
    assert_eq!(
        (game.options.display.scale, game.window.scale()),
        (2, 1),
        "the dummy desktop fits scale 1 alone, so the scale asked for stays"
    );
    assert_eq!(game.options.display.scaling, Scaling::Smooth);
    assert_eq!(game.options.display.full_screen, game.window.is_full_screen());
    let sound = game.audio.settings();
    assert_eq!(
        (
            sound.music_volume,
            sound.effects_volume,
            sound.music,
            sound.effects
        ),
        (70, 70, false, false)
    );
    assert_eq!(
        config::load(&data),
        config::Config {
            sound,
            options: game.options,
        },
        "leaving writes the settings"
    );
    play(&mut game, OPENED_ON + 1..=PASSES);
    assert_eq!(hashed(&game), straight_hash, "the level plays on as it did");
}

/// The level's speech, which the harness never plays to its end, is stopped after pass
/// [`OPENED_ON`] in both runs, so a click left on the speech channel would be heard by the
/// level.
#[test]
#[ignore = "needs OPENTANK_IMAGE"]
fn a_click_still_playing_as_the_options_screen_closes_never_reaches_the_level() {
    let (_files, data) = unpacked::own();
    let bytes = data.read_pack().unwrap();
    let pack = Pack::parse(&bytes).unwrap();
    let _platform_held = ONE_PLATFORM
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let mut platform = Platform::headless(APP).unwrap();
    let mut window = open_window(&mut platform, Display::default()).unwrap();
    let effects = Settings {
        music: false,
        ..Settings::default()
    };
    let front = FrontAssets::read(&pack).unwrap();
    let menu = Menu {
        front: &front,
        data: &data,
    };
    let stage = Stage::read(&pack, 0).unwrap();
    let pages = stage.pages().unwrap();
    let art = stage.art(&pages).unwrap();
    let opening = || Opening {
        carried: Carried::default(),
        options: Options::default(),
        slot: Slot {
            path: data.quicksave_path(),
            level: 0,
        },
        menu: Some(&menu),
        view: None,
    };

    let mut audio = Audio::open(&platform, &data, &pack, effects);
    let mut straight = level_loop(
        &stage,
        stage.level_art(&art),
        (&mut window, &mut audio),
        opening(),
        None,
    )
    .unwrap();
    play(&mut straight, 0..=OPENED_ON);
    straight.audio.stop_every_sound();
    play(&mut straight, OPENED_ON + 1..=PASSES);
    let straight_hash = hashed(&straight);
    drop(straight);

    let mut audio = Audio::open(&platform, &data, &pack, effects);
    let mut game = level_loop(
        &stage,
        stage.level_art(&art),
        (&mut window, &mut audio),
        opening(),
        None,
    )
    .unwrap();
    play(&mut game, 0..=OPENED_ON);
    game.audio.stop_every_sound();
    let before = hashed(&game);
    assert!(!game.audio.is_speaking(), "nothing is spoken as the screen opens");
    let mut open = open_with_o(&mut game, OPENED_ON * PASS_LENGTH);
    let mut now = 0;
    for (key, usage) in [DOWN, DOWN, LEFT] {
        now += 20;
        assert!(game.menu_event(&mut open, down(key, usage), now));
        assert!(game.menu_event(&mut open, up(key, usage), now));
        open.reading.repeat(now);
        assert!(game.menu_pass(&mut open, now).unwrap());
    }
    assert!(
        game.audio.is_front_end_playing(),
        "the effects slider's click plays"
    );
    assert!(game.menu_event(&mut open, down(O.0, O.1), now + 20));
    assert!(
        !game.menu_pass(&mut open, now + 20).unwrap(),
        "O closes the screen"
    );
    assert!(
        game.audio.is_front_end_playing(),
        "the click still plays as the screen closes"
    );
    game.close_menu(&open).unwrap();
    assert!(
        !game.audio.is_speaking(),
        "the level hears no speech after the screen, as before it"
    );
    assert_eq!(hashed(&game), before, "the options screen steps nothing");
    play(&mut game, OPENED_ON + 1..=PASSES);
    assert_eq!(hashed(&game), straight_hash, "the level plays on as it did");
}

/// Plays the script on level 0 at `ui_scale` in `window` and gives the state's hash and the
/// picture the level drew.
fn played_at(
    ui_scale: UiScale,
    (data, pack, window): (&Data, &Pack<'_>, &mut Window),
    platform: &Platform,
) -> (u64, tt_render::Layout) {
    let silent = Settings {
        effects: false,
        music: false,
        ..Settings::default()
    };
    let mut audio = Audio::open(platform, data, pack, silent);
    let stage = Stage::read(pack, 0).unwrap();
    let pages = stage.pages().unwrap();
    let art = stage.art(&pages).unwrap();
    let opening = Opening {
        carried: Carried::default(),
        options: Options {
            ui_scale,
            ..Options::default()
        },
        slot: Slot {
            path: data.quicksave_path(),
            level: 0,
        },
        menu: None,
        view: None,
    };
    let mut game = level_loop(&stage, stage.level_art(&art), (window, &mut audio), opening, None).unwrap();
    play(&mut game, 0..=PASSES);
    (hashed(&game), tt_render::Layout::of(&game.surface))
}

/// The dummy display fills 1,024 by 768 full screen, which a UI scale of 1 draws whole.
#[test]
#[ignore = "needs OPENTANK_IMAGE"]
fn a_level_plays_the_same_in_a_larger_picture() {
    let (_files, data) = unpacked::shared();
    let bytes = data.read_pack().unwrap();
    let pack = Pack::parse(&bytes).unwrap();
    let _platform_held = ONE_PLATFORM
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let mut platform = Platform::headless(APP).unwrap();
    let mut window = open_window(&mut platform, Display::default()).unwrap();
    let (original_hash, original) = played_at(UiScale::Auto, (&data, &pack, &mut window), &platform);
    window.set_full_screen(true).unwrap();
    let (larger_hash, larger) = played_at(UiScale::Whole(1), (&data, &pack, &mut window), &platform);
    assert_eq!(original, tt_render::Layout::ORIGINAL);
    assert_eq!((larger.width(), larger.height()), (1_024, 768));
    assert_eq!(window.picture_size(), (1_024, 768));
    assert_eq!(
        larger_hash, original_hash,
        "the world steps as it does at 640 by 480"
    );
}

/// The wheel and Z through the script: out to the limit of 2, in a quarter, Z, then out to
/// 1.75 with smooth scaling, which takes the other way of shrinking.
fn zooming(pass: u64) -> Vec<Event> {
    match pass {
        20 => vec![Event::Wheel(-4.0)],
        70 => vec![Event::Wheel(1.0)],
        120 => vec![down(Key::Z, 29), up(Key::Z, 29)],
        160 => vec![Event::Wheel(-1.5), Event::Wheel(-1.5)],
        _ => Vec::new(),
    }
}

#[test]
#[ignore = "needs OPENTANK_IMAGE"]
fn a_level_plays_the_same_while_the_map_view_zooms() {
    let (_files, data) = unpacked::shared();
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
    let stage = Stage::read(&pack, 0).unwrap();
    let pages = stage.pages().unwrap();
    let art = stage.art(&pages).unwrap();
    let opening = || Opening {
        carried: Carried::default(),
        options: Options::default(),
        slot: Slot {
            path: data.quicksave_path(),
            level: 0,
        },
        menu: None,
        view: None,
    };

    let mut straight = level_loop(
        &stage,
        stage.level_art(&art),
        (&mut window, &mut audio),
        opening(),
        None,
    )
    .unwrap();
    play(&mut straight, 0..=PASSES);
    let straight_hash = hashed(&straight);
    drop(straight);

    let mut game = level_loop(
        &stage,
        stage.level_art(&art),
        (&mut window, &mut audio),
        opening(),
        None,
    )
    .unwrap();
    play_with(&mut game, 0..=60, zooming);
    assert_eq!(game.zoom.quarters(), 8, "out to the limit");
    assert_eq!(
        tt_render::Layout::of(&game.zoomed.surface),
        tt_render::Layout::new(1_280, 960)
    );
    play_with(&mut game, 61..=130, zooming);
    assert_eq!(game.zoom.quarters(), 4, "Z puts it back");
    let now = 131 * PASS_LENGTH;
    while game.queue.take(game.modifiers).is_some() {}
    game.take_event(down(Key::Z, 29), now);
    game.take_event(Event::Wheel(1.0), now);
    assert!(
        game.queue.take(game.modifiers).is_none(),
        "Z does not reach the game"
    );
    game.take_event(up(Key::Z, 29), now);
    game.window.set_scaling(Scaling::Smooth).unwrap();
    play_with(&mut game, 131..=PASSES, zooming);
    assert_eq!(game.zoom.quarters(), 7);
    assert_eq!(game.zoomed.rgb.len(), 640 * 480 * 3, "shrunk smoothly");
    assert_eq!(
        hashed(&game),
        straight_hash,
        "the world steps as it does unzoomed"
    );
}

/// Plays passes `passes` of the script on `game` with P in pass `pause_at`, a paused pass
/// once the level is paused.
fn play_pausing(game: &mut Loop<'_>, passes: std::ops::RangeInclusive<u64>, pause_at: u64) {
    for pass in passes {
        let now = pass * PASS_LENGTH;
        let p = [down(Key::P, 19), up(Key::P, 19)];
        for event in events(pass)
            .into_iter()
            .chain(p.into_iter().filter(|_| pass == pause_at))
        {
            assert_eq!(game.take_event(event, now), Some(false));
        }
        game.queue.poll(now);
        let keys = game.keys.take();
        game.run_step(keys);
        game.show().unwrap();
        game.end_pass();
    }
}

/// The music's state with where its track has got to left out, which moves on as the
/// track plays under the options screen.
fn music_state(game: &Loop<'_>) -> String {
    let state = format!("{:?}", game.audio.music());
    let place = state.find("next: ").map_or(state.len(), |at| at + 6);
    let end = state[place..].find(',').map_or(state.len(), |at| place + at);
    format!("{}{}", &state[..place], &state[end..])
}

/// Level 0 played to pass 120 with P in pass `pause_at`, then the options screen opened with
/// O, left open for 10 passes and closed with O: the music's state before it opens, while
/// it is open and after it closes.
fn music_round_the_options(pause_at: u64) -> [String; 3] {
    let (_files, data) = unpacked::own();
    let bytes = data.read_pack().unwrap();
    let pack = Pack::parse(&bytes).unwrap();
    let _platform_held = ONE_PLATFORM
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let mut platform = Platform::headless(APP).unwrap();
    let mut window = open_window(&mut platform, Display::default()).unwrap();
    let mut audio = Audio::open(&platform, &data, &pack, Settings::default());
    let front = FrontAssets::read(&pack).unwrap();
    let menu = Menu {
        front: &front,
        data: &data,
    };
    let stage = Stage::read(&pack, 0).unwrap();
    let pages = stage.pages().unwrap();
    let art = stage.art(&pages).unwrap();
    let opening = Opening {
        carried: Carried::default(),
        options: Options::default(),
        slot: Slot {
            path: data.quicksave_path(),
            level: 0,
        },
        menu: Some(&menu),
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
    play_pausing(&mut game, 0..=120, pause_at);
    game.audio.feed();
    let before = music_state(&game);
    let mut open = open_with_o(&mut game, 121 * PASS_LENGTH);
    for pass in 1..=10 {
        assert!(game.menu_pass(&mut open, pass * 20).unwrap());
    }
    let during = music_state(&game);
    assert!(game.menu_event(&mut open, down(O.0, O.1), 220));
    assert!(
        !game.menu_pass(&mut open, 240).unwrap(),
        "O closes the options screen"
    );
    game.close_menu(&open).unwrap();
    assert_eq!(
        game.game.pause.is_paused(),
        pause_at <= 120,
        "the pause is as it was"
    );
    game.audio.feed();
    [before, during, music_state(&game)]
}

#[test]
#[ignore = "needs OPENTANK_IMAGE"]
fn the_options_leave_the_music_of_a_level_playing_as_it_was() {
    let [before, during, after] = music_round_the_options(u64::MAX);
    assert!(before.contains("track: TrackNumber(6)"), "{before}");
    assert_eq!(during, before);
    assert_eq!(after, before);
}

#[test]
#[ignore = "needs OPENTANK_IMAGE"]
fn the_options_leave_the_music_of_a_paused_level_as_it_was() {
    let _both_rounds = unpacked::shared();
    for pause_at in [110, 50] {
        let [before, during, after] = music_round_the_options(pause_at);
        assert!(before.contains("volume: 0, cd_volume: 0"), "{before}");
        assert_eq!(
            before.contains("track: TrackNumber(11)"),
            pause_at == 50,
            "{before}"
        );
        assert_eq!(during, before, "paused at {pause_at}");
        assert_eq!(after, before, "paused at {pause_at}");
    }
}

#[test]
fn each_setting_is_the_choice_of_its_place_on_the_screen() {
    for (place, setting) in Setting::ALL.into_iter().enumerate() {
        assert_eq!(setting.choice(), place);
        assert_eq!(Setting::of_choice(place), Some(setting));
    }
    assert_eq!(Setting::of_choice(Setting::ALL.len()), None);
}
