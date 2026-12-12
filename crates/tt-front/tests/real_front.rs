//! Walks the front end of a player's own image of the retail CD. The test is ignored
//! unless asked for, and takes the image from `OPENTANK_IMAGE`, the path of an `.mds`
//! descriptor or a `.cue` sheet:
//!
//! ```sh
//! OPENTANK_IMAGE=/path/to/TANKTICS.mds cargo test -p tt-front -- --ignored
//! ```
//!
//! Only counts and places are checked, so no game data lives here.

use tt_disc::testutil::real;
use tt_formats::Parse;
use tt_formats::frontend::{ItemKind, Screen as ScreenData};
use tt_formats::kali::{Chunk, Language};
use tt_formats::palette::Palette;
use tt_formats::panel::Place;
use tt_front::{Assets, FrontEnd, Input, Mode, Outcome, Request, Screen};

/// The screens that are 2-byte placeholders.
const PLACEHOLDERS: [usize; 11] = [7, 12, 13, 14, 15, 16, 17, 18, 19, 22, 23];

/// The status bar's place on every screen.
const STATUS_BAR: Place = Place {
    x: 90,
    y: 424,
    w: 466,
    h: 40,
};

#[test]
#[ignore = "needs OPENTANK_IMAGE"]
fn every_screen_parses_with_the_status_bar_and_the_maps_list_their_levels_last_first() {
    let pack = real::pack();
    let items: Vec<&[u8]> = pack.items(Chunk::FrontEndScreens).collect();
    assert_eq!(items.len(), 25);
    for (number, bytes) in items.iter().enumerate() {
        if PLACEHOLDERS.contains(&number) {
            assert_eq!(bytes.len(), 2, "screen {number}");
            continue;
        }
        let screen = ScreenData::parse(bytes).unwrap_or_else(|error| panic!("screen {number}: {error}"));
        assert_eq!(screen.background.place.area(), 640 * 480, "screen {number}");
        let bar = screen
            .front
            .iter()
            .find(|item| item.id == tt_front::id::STATUS_BAR)
            .expect("a status bar");
        assert_eq!(bar.place, STATUS_BAR, "screen {number}");
        assert_eq!(
            bar.kind,
            if number == 11 {
                ItemKind::Inert
            } else {
                ItemKind::Button
            },
            "screen {number}"
        );
        assert_eq!(
            screen.back.len(),
            if number == 11 { 2 } else { 0 },
            "screen {number}"
        );
        let levels: Vec<u16> = screen
            .front
            .iter()
            .filter(|item| item.kind == ItemKind::LevelIcon)
            .map(|item| item.id)
            .collect();
        assert!(levels.is_sorted_by(|a, b| a > b), "screen {number}: {levels:?}");
        let expected = match number {
            2 | 24 => 8,
            3..=6 => 6,
            _ => 0,
        };
        assert_eq!(levels.len(), expected, "screen {number}");
    }
}

/// A game folder with no files in it.
#[derive(Debug)]
struct NoFiles;

impl tt_front::Storage for NoFiles {
    fn holds(&mut self, _name: &str) -> bool {
        false
    }

    fn rename(&mut self, _name: &str, _to: &str) -> bool {
        false
    }

    fn read(&mut self, _: &str) -> Option<Vec<u8>> {
        None
    }

    fn write(&mut self, _: &str, _: &[u8]) {}
}

#[test]
#[ignore = "needs OPENTANK_IMAGE"]
fn the_first_stone_age_level_is_chosen_through_the_menus() {
    let pack = real::pack();
    let assets = Assets::read(&pack, Language::UsEnglish.chunk()).expect("the front end reads");
    let mut front = FrontEnd::new(
        assets,
        vec![[0; 3]; 256],
        tt_front::Config {
            language: Language::UsEnglish,
            music_volume: 75,
            effects_volume: 75,
            music: true,
            effects: true,
        },
        Box::new(NoFiles),
        0,
    );
    let mut now = 0;
    let mut click = |front: &mut FrontEnd<'_>, at: (i32, i32)| {
        let mut outcome = Outcome::Stay;
        for left in [false, true, false] {
            now += 20;
            outcome = front.pass(
                Input {
                    pointer: at,
                    left,
                    ..Input::default()
                },
                &mut || None,
                now,
            );
        }
        outcome
    };
    click(&mut front, (60, 150));
    assert_eq!(front.screen(), Screen::CampaignMenu);
    click(&mut front, (400, 150));
    assert_eq!(front.screen(), Screen::StoneAgeMap);
    let outcome = click(&mut front, (60, 160));
    assert_eq!(
        outcome,
        Outcome::Start {
            mode: Mode::StoneAge,
            level: 0
        }
    );
}

#[test]
#[ignore = "needs OPENTANK_IMAGE"]
fn the_sound_options_button_opens_the_game_options_and_its_exit_goes_back() {
    let pack = real::pack();
    let assets = Assets::read(&pack, Language::UsEnglish.chunk()).expect("the front end reads");
    let config = tt_front::Config {
        language: Language::UsEnglish,
        music_volume: 75,
        effects_volume: 75,
        music: true,
        effects: false,
    };
    let mut front = FrontEnd::new(assets, vec![[0; 3]; 256], config, Box::new(NoFiles), 0);
    let mut now = 0;
    let mut click = |front: &mut FrontEnd<'_>, at: (i32, i32), right: bool| {
        let mut outcome = Outcome::Stay;
        for held in [false, true, false] {
            now += 20;
            outcome = front.pass(
                Input {
                    pointer: at,
                    left: held && !right,
                    right: held && right,
                },
                &mut || None,
                now,
            );
        }
        outcome
    };
    click(&mut front, (450, 280), false);
    assert_eq!(front.screen(), Screen::GameOptions);
    let plain = front.picture()[330 * 640 + 38];
    assert_eq!(
        front.picture()[200 * 640 + 600],
        plain,
        "cleared to the plain blue"
    );
    assert_ne!(front.picture()[175 * 640 + 320], plain, "the title is drawn");
    front.take_requests();
    click(&mut front, (60, 320), false);
    assert_eq!(
        front.sound_switches(),
        (true, true),
        "the effects' box switches them on"
    );
    click(&mut front, (470, 220), false);
    assert_eq!(front.volumes().0, 80);
    click(&mut front, (60, 296), true);
    assert_eq!(
        front.sound_switches(),
        (false, true),
        "a right click on the music's box"
    );
    let requests = front.take_requests();
    assert!(requests.contains(&Request::EffectsOn(true)) && requests.contains(&Request::MusicOn(false)));
    click(&mut front, (320, 395), false);
    assert_eq!(front.screen(), Screen::MainMenu);
    assert_eq!(front.take_requests().last(), Some(&Request::WriteSettings));
}

/// Room round the game options' boxes, sliders' arrows and exit, as `(x, y, w, h)`: each
/// takes in the item and some of the plain blue round it.
const ROUND_ITEMS: [(usize, usize, usize, usize); 13] = [
    (40, 283, 264, 28),
    (40, 307, 264, 28),
    (40, 331, 264, 28),
    (40, 355, 264, 28),
    (336, 283, 264, 28),
    (336, 307, 264, 28),
    (336, 331, 264, 28),
    (336, 355, 264, 28),
    (298, 375, 44, 44),
    (134, 194, 44, 44),
    (134, 240, 44, 44),
    (463, 194, 44, 44),
    (463, 240, 44, 44),
];

/// The pixels of `room` in `picture` reached from its edge, up, down, left and right,
/// through `plain`.
fn plain_outside(
    picture: &[u8],
    (x, y, w, h): (usize, usize, usize, usize),
    plain: u8,
) -> Vec<(usize, usize)> {
    let mut reached = vec![false; w * h];
    let at = |(i, j): (usize, usize)| picture[(y + j) * 640 + x + i];
    let mut waiting: Vec<(usize, usize)> = (0..w)
        .flat_map(|i| [(i, 0), (i, h - 1)])
        .chain((0..h).flat_map(|j| [(0, j), (w - 1, j)]))
        .collect();
    while let Some((i, j)) = waiting.pop() {
        if reached[j * w + i] || at((i, j)) != plain {
            continue;
        }
        reached[j * w + i] = true;
        waiting.extend(
            [
                (i.wrapping_sub(1), j),
                (i + 1, j),
                (i, j.wrapping_sub(1)),
                (i, j + 1),
            ]
            .into_iter()
            .filter(|&(i, j)| i < w && j < h),
        );
    }
    (0..w * h)
        .filter(|&n| reached[n])
        .map(|n| (x + n % w, y + n / w))
        .collect()
}

#[test]
#[ignore = "needs OPENTANK_IMAGE"]
fn the_game_options_items_keep_the_blue_round_their_rims_hovered_and_left() {
    let pack = real::pack();
    let assets = Assets::read(&pack, Language::UsEnglish.chunk()).expect("the front end reads");
    let colours: Palette = pack
        .parse_item(Chunk::FrontEndPalette, 0)
        .expect("the front end's palette parses");
    let config = tt_front::Config {
        language: Language::UsEnglish,
        music_volume: 75,
        effects_volume: 75,
        music: true,
        effects: true,
    };
    let mut front = FrontEnd::new(assets, colours.to_display(), config, Box::new(NoFiles), 0);
    let choice = |name: &str| {
        Some(tt_front::Choice {
            name: name.to_owned(),
            values: vec!["A".to_owned(), "B".to_owned()],
            chosen: 0,
            help: "A".to_owned(),
        })
    };
    front.set_choices(vec![
        choice("A"),
        choice("B"),
        choice("C"),
        choice("D"),
        choice("E"),
        choice("F"),
    ]);
    let mut now = 0;
    let mut pass = |front: &mut FrontEnd<'_>, pointer: (i32, i32), left: bool| {
        now += 20;
        front.pass(
            Input {
                pointer,
                left,
                right: false,
            },
            &mut || None,
            now,
        );
    };
    for held in [false, true, false] {
        pass(&mut front, (450, 280), held);
    }
    assert_eq!(front.screen(), Screen::GameOptions);
    let away = (630, 150);
    pass(&mut front, away, false);
    let composed = front.picture().to_vec();
    let plain = composed[200 * 640 + 40];
    let near = |(x, y): (usize, usize), pointer: (i32, i32)| {
        let (x, y) = (i32::try_from(x).unwrap(), i32::try_from(y).unwrap());
        (pointer.0 - 2..pointer.0 + 40).contains(&x) && (pointer.1 - 2..pointer.1 + 40).contains(&y)
    };
    for room in ROUND_ITEMS {
        let outside = plain_outside(&composed, room, plain);
        let (x, y, w, h) = room;
        assert!(outside.len() > w * 4, "{room:?}: blue round the item");
        let middle = (
            i32::try_from(x + w / 2).unwrap(),
            i32::try_from(y + h / 2).unwrap(),
        );
        for (when, pointer) in [("hovered", middle), ("left", away)] {
            pass(&mut front, pointer, false);
            pass(&mut front, pointer, false);
            let picture = front.picture();
            let changed: Vec<_> = outside
                .iter()
                .filter(|&&at| !near(at, pointer) && picture[at.1 * 640 + at.0] != plain)
                .collect();
            assert!(
                changed.is_empty(),
                "{room:?} {when}: {} pixels of the blue changed, first {:?}",
                changed.len(),
                changed.first()
            );
        }
        let picture = front.picture();
        assert!(
            outside.iter().all(|&(x, y)| picture[y * 640 + x] == plain),
            "{room:?}: put back"
        );
    }
}
