use tt_formats::Parse;
use tt_formats::frontend::Screen as ScreenData;
use tt_formats::kali::{Chunk, Pack};
use tt_front::{Movie, Screen};
use tt_platform::{Display, Platform};
use tt_render::Order;

use super::script::{Script, Step};
use super::*;
use crate::data::Data;
use crate::play::{APP, Audio, Carried, ONE_PLATFORM, Pace, open_window};
use tt_sound::Settings;

/// The middle of item `id` of front end screen `screen`.
fn middle_of(pack: &Pack<'_>, screen: Screen, id: u16) -> (i32, i32) {
    let bytes = pack
        .items(Chunk::FrontEndScreens)
        .nth(usize::from(screen.raw()))
        .unwrap_or_else(|| panic!("screen {screen:?}"));
    let parsed = ScreenData::parse(bytes).unwrap_or_else(|error| panic!("screen {screen:?}: {error}"));
    let item = parsed
        .front
        .iter()
        .find(|item| item.id == id)
        .unwrap_or_else(|| panic!("item {id} of screen {screen:?}"));
    let place = item.place;
    (
        i32::from(place.x) + i32::from(place.w) / 2,
        i32::from(place.y) + i32::from(place.h) / 2,
    )
}

/// The passes the score sheet is given to count before its button is clicked: its loop
/// takes no input while it counts.
const SHEET_PASSES: u16 = 500;

/// The steps of the level played before the keyboard player is made the winner.
const WIN_AFTER: u32 = 50;

/// The Enter key's code, which ends a name typed into the high score table.
const ENTER: u16 = 28;

/// How long each opening movie plays before Space ends it.
const MOVIE_SHOWN: Duration = Duration::from_secs(1);

/// The most passes the run is given, about four minutes of them.
const PASSES: u64 = 12_000;

/// Whether `wanted` comes in `seen` in order, with anything between.
fn in_order(seen: &[Screen], wanted: &[Screen]) -> bool {
    let mut seen = seen.iter();
    wanted.iter().all(|screen| seen.any(|shown| shown == screen))
}

#[test]
#[ignore = "needs OPENTANK_IMAGE"]
fn the_first_stone_age_level_is_won_and_the_front_end_comes_back_to_the_map() {
    crate::logging::init_for_tests();
    let image = tt_disc::testutil::real::image();
    let dir = tt_formats::testutil::TempDir::new();
    tt_assets::unpack(&image, dir.path(), &tt_assets::NoProgress).expect("the image unpacks");
    if let Some(found) = tt_assets::ffmpeg::Ffmpeg::on_path() {
        tt_assets::ffmpeg::transcode_movies(&found, dir.path(), false, &mut |_, _| {})
            .expect("the movies are listed");
    }
    let data = Data::at(dir.path());
    let bytes = data.read_pack().unwrap();
    let pack = Pack::parse(&bytes).unwrap();
    let sheet_on = middle_of(&pack, Screen::ScoreSheet, tt_front::id::SHEET_EXIT);
    let scores_off = middle_of(&pack, Screen::HighScores, tt_front::id::HIGH_SCORES_EXIT);
    let movies = OPENING_MOVIES
        .iter()
        .filter(|(movie, _)| {
            let file = format!("{}.avi", movie.name());
            data.transcode_folder().join(file).is_file()
        })
        .map(|_| Step::Movie(MOVIE_SHOWN));
    let steps = [
        Step::Reach(Screen::MainMenu),
        Step::Click(60, 150),
        Step::Reach(Screen::CampaignMenu),
        Step::Click(400, 150),
        Step::Reach(Screen::StoneAgeMap),
        Step::Click(60, 160),
        Step::Reach(Screen::ScoreSheet),
        Step::Wait(SHEET_PASSES),
        Step::Click(sheet_on.0, sheet_on.1),
        Step::Reach(Screen::HighScores),
        Step::Key(ENTER),
        Step::Click(scores_off.0, scores_off.1),
        Step::Reach(Screen::StoneAgeMap),
    ];
    let mut script = Script::new(&movies.chain(steps).collect::<Vec<_>>(), WIN_AFTER);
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
    let mut session = Session {
        options: crate::play::options::Options {
            order: Order::Original,
            ..Default::default()
        },
        data: &data,
        pack: &pack,
        platform: &mut platform,
        window: &mut window,
        audio: &mut audio,
        carried: Carried::default(),
        pace: Pace::made_up(),
        front: FrontAssets::read(&pack),
        driver: Some(&mut script),
    };
    run(&mut session, Some(PASSES)).expect("the front end runs");
    drop(session);
    let (seen, left) = script.seen();
    assert!(left.is_empty(), "steps left {left:?} after screens {seen:?}");
    assert!(
        !dir.path().join("data/hstable").exists(),
        "no table in the original's layout is made"
    );
    let scores = std::fs::read(dir.path().join("saves/scores.sav")).expect("the result was kept");
    assert!(scores.starts_with(b"OTHS"));
    assert!(
        in_order(
            &seen,
            &[
                Screen::MainMenu,
                Screen::CampaignMenu,
                Screen::StoneAgeMap,
                Screen::ScoreSheet,
                Screen::HighScores,
                Screen::StoneAgeMap,
            ]
        ),
        "{seen:?}"
    );
}

#[test]
fn a_pass_is_due_a_pass_after_the_last_unless_that_is_more_than_a_pass_behind() {
    let start = Instant::now();
    let at = |ms: u64| start + Duration::from_millis(ms);
    assert_eq!(next_pass(at(0), at(3)), at(20), "early events wait");
    assert_eq!(next_pass(at(0), at(35)), at(20), "a little late runs at once");
    assert_eq!(
        next_pass(at(0), at(90)),
        at(90),
        "far behind starts again from now"
    );
}

#[test]
fn a_movie_with_no_transcode_is_skipped_at_once_as_one_the_disc_lacks() {
    let dir = tt_formats::testutil::TempDir::new();
    let data = Data::at(dir.path());
    let original = tt_disc::avi::build::TestMovie {
        frame_microseconds: 40_000,
        size: (320, 240),
        compression: *b"IV50",
        frames: vec![b"one", b"two", b"three"],
        sound: None,
    };
    std::fs::create_dir_all(data.movie_folder()).unwrap();
    std::fs::write(data.movie_folder().join("intro.avi"), original.bytes()).unwrap();
    let bytes = tt_formats::testutil::kali(&[], &[]);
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
    let mut session = Session {
        options: crate::play::options::Options::default(),
        data: &data,
        pack: &pack,
        platform: &mut platform,
        window: &mut window,
        audio: &mut audio,
        carried: Carried::default(),
        pace: Pace::WallClock,
        front: FrontAssets::read(&pack),
        driver: None,
    };
    let mut run = 0;
    for movie in [(Movie::Intro, true), (Movie::End, true)] {
        let open = show_movie(&mut session, movie, "in the test", (&mut run, None)).unwrap();
        assert!(open, "movie {movie:?} leaves the window open");
    }
    assert_eq!(run, 0, "a skipped movie runs no passes");
}
