use tt_formats::font::Font;
use tt_formats::frontend::{Item, ItemKind, Screen as ScreenData};
use tt_formats::image::IndexedImage;
use tt_formats::kali::Language;
use tt_formats::panel::{Picture, Place};

use super::*;
use crate::picture;

mod options;
mod saves;
mod scores;
mod sheet;
mod warnings;

/// The fill of picture `picture` of an item numbered `id`.
fn fill(id: u16, picture: usize) -> u8 {
    u8::try_from(usize::from(id % 20) * 10 + picture + 1).unwrap()
}

fn leak(bytes: Vec<u8>) -> &'static [u8] {
    Box::leak(bytes.into_boxed_slice())
}

/// An item 4 by 4 at (`x`, `y`) with six pictures, each one fill.
fn item(kind: ItemKind, id: u16, (x, y): (u16, u16)) -> Item<'static> {
    Item {
        kind,
        id,
        place: Place { x, y, w: 4, h: 4 },
        frames: 2,
        kept: [0; 2],
        pictures: (0..6)
            .map(|picture| Some(leak(vec![fill(id, picture); 16])))
            .collect(),
        text: None,
    }
}

/// An item of `kind` and `id` at `place`, with three pictures of `id`'s fills.
fn sized(kind: ItemKind, id: u16, place: Place) -> Item<'static> {
    Item {
        kind,
        id,
        place,
        frames: 0,
        kept: [0; 2],
        pictures: (0..3)
            .map(|picture| Some(leak(vec![fill(id, picture); place.area()])))
            .collect(),
        text: None,
    }
}

/// A screen of `items` in file order, with the status bar last.
fn screen(mut items: Vec<Item<'static>>) -> ScreenData<'static> {
    items.push(item(ItemKind::Button, id::STATUS_BAR, (100, 400)));
    items.reverse();
    ScreenData {
        background: Picture {
            place: Place {
                x: 0,
                y: 0,
                w: 640,
                h: 480,
            },
            pixels: leak(vec![200; WIDTH * HEIGHT]),
        },
        front: items,
        back: Vec::new(),
    }
}

/// A font whose `A` is 2 by 2 of byte 7.
fn font() -> Font<'static> {
    let mut table = vec![0; 256 * 8];
    let at = usize::from(b'A') * 8;
    table[at..at + 4].copy_from_slice(&[2, 0, 2, 0]);
    Font::parse(leak(table), leak(vec![7; 4])).unwrap()
}

const MUSIC_KNOB: u16 = *id::MUSIC_SLIDER.start();
const MUSIC_TRACK: u16 = *id::MUSIC_SLIDER.end();
const FIRST_LOAD_SLOT: u16 = *id::LOAD_SLOTS.start();

fn assets() -> Assets<'static> {
    let mut screens = vec![None; 25];
    screens[Screen::MainMenu.index()] = Some(screen(vec![
        item(ItemKind::Button, id::MAIN_CAMPAIGN, (10, 10)),
        item(ItemKind::Toggle, id::MAIN_DIFFICULTY, (30, 10)),
        item(ItemKind::Button, id::MAIN_QUIT, (50, 10)),
        item(ItemKind::Animation, id::MAIN_ANIMATION, (70, 10)),
        item(ItemKind::Button, id::MAIN_OPTIONS, (90, 10)),
    ]));
    let place = |x, w| Place { x, y: 178, w, h: 41 };
    let mut options = screen(vec![
        sized(ItemKind::SliderKnob, MUSIC_KNOB, place(291, 58)),
        sized(ItemKind::SliderUp, MUSIC_KNOB + 1, place(468, 20)),
        sized(ItemKind::SliderDown, MUSIC_KNOB + 2, place(139, 20)),
        sized(ItemKind::Button, id::SOUND_OPTIONS_EXIT, place(278, 20)),
    ]);
    options.back = vec![sized(ItemKind::SliderTrack, MUSIC_TRACK, place(186, 266))];
    screens[Screen::SoundOptions.index()] = Some(options);
    let slot = Place {
        x: 192,
        y: 120,
        w: 256,
        h: 20,
    };
    let exit = Place {
        x: 303,
        y: 380,
        w: 34,
        h: 34,
    };
    screens[Screen::Load.index()] = Some(screen(vec![
        sized(ItemKind::LoadSlot, FIRST_LOAD_SLOT, slot),
        sized(ItemKind::Button, id::LOAD_EXIT, exit),
    ]));
    screens[Screen::CampaignMenu.index()] = Some(screen(
        (id::ERA_ICON_TIME_TRIAL..=id::ERA_ICON_TRAINING)
            .map(|icon| item(ItemKind::EraIcon, icon, (10 * (icon - 9), 50)))
            .collect(),
    ));
    let mut map: Vec<_> = id::ERA_LEVELS[0]
        .clone()
        .map(|icon| item(ItemKind::LevelIcon, icon, (10 * (icon - 40), 100)))
        .collect();
    map.push(item(ItemKind::Button, id::ERA_MAP_EXIT[0], (200, 100)));
    screens[Screen::StoneAgeMap.index()] = Some(screen(map));
    screens[Screen::HighScores.index()] = Some(screen(vec![item(
        ItemKind::Button,
        id::HIGH_SCORES_EXIT,
        (10, 150),
    )]));
    screens[Screen::ScoreSheet.index()] =
        Some(screen(vec![item(ItemKind::Button, id::SHEET_EXIT, (10, 200))]));
    let mut strings = vec![Vec::new(); 400];
    strings[0] = vec![u16::from(b'A')];
    strings[usize::from(Screen::GameOptions.title())] = vec![u16::from(b'A')];
    let mut cursor = vec![0; 360 * 36];
    cursor[0] = 9;
    let cursor = IndexedImage::cursor_sheet(leak(cursor)).unwrap();
    Assets::of(
        screens,
        strings,
        [font(), font(), font()],
        cursor,
        leak(vec![5; 108]),
    )
}

const CONFIG: Config = Config {
    language: Language::UsEnglish,
    music_volume: 75,
    effects_volume: 75,
    music: true,
    effects: true,
};

/// Files kept in memory, shared with the test that made them, and whether the folder refuses
/// to move one.
#[derive(Debug, Clone, Default)]
struct Files(
    std::rc::Rc<std::cell::RefCell<std::collections::HashMap<String, Vec<u8>>>>,
    std::rc::Rc<std::cell::Cell<bool>>,
);

impl Files {
    fn get(&self, name: &str) -> Option<Vec<u8>> {
        self.0.borrow().get(name).cloned()
    }

    fn put(&self, name: &str, bytes: Vec<u8>) {
        self.0.borrow_mut().insert(name.to_owned(), bytes);
    }
}

impl Storage for Files {
    fn read(&mut self, name: &str) -> Option<Vec<u8>> {
        self.get(name)
    }

    fn write(&mut self, name: &str, bytes: &[u8]) {
        self.put(name, bytes.to_vec());
    }

    fn holds(&mut self, name: &str) -> bool {
        self.0.borrow().contains_key(name)
    }

    fn rename(&mut self, name: &str, to: &str) -> bool {
        let mut files = self.0.borrow_mut();
        if self.1.get() || files.contains_key(to) {
            return false;
        }
        let Some(bytes) = files.remove(name) else {
            return false;
        };
        files.insert(to.to_owned(), bytes);
        true
    }
}

/// A palette of one red but for colour 0, so that only colour 0 lies outside the rim of an
/// item of the game options.
fn palette() -> Vec<[u8; 3]> {
    let mut palette = vec![[200, 0, 0]; 256];
    palette[0] = [0; 3];
    palette
}

fn front_with(files: &Files) -> FrontEnd<'static> {
    FrontEnd::new(assets(), palette(), CONFIG, Box::new(files.clone()), 0)
}

fn front() -> FrontEnd<'static> {
    front_with(&Files::default())
}

fn pixel(front: &mut FrontEnd<'_>, (x, y): (usize, usize)) -> u8 {
    front.picture()[y * WIDTH + x]
}

/// Runs a pass with the pointer at `at` and the left button `held`, `now` milliseconds in.
fn pass(front: &mut FrontEnd<'_>, at: (i32, i32), held: bool, now: u64) -> Outcome {
    front.pass(
        Input {
            pointer: at,
            left: held,
            ..Input::default()
        },
        &mut || None,
        now,
    )
}

/// Runs a pass with the pointer at `at` that takes `code` as its key.
fn key_pass(front: &mut FrontEnd<'_>, at: (i32, i32), code: u16, now: u64) -> Outcome {
    let mut code = Some(code);
    front.pass(
        Input {
            pointer: at,
            ..Input::default()
        },
        &mut || code.take(),
        now,
    )
}

fn click(front: &mut FrontEnd<'_>, at: (i32, i32), now: u64) -> Outcome {
    pass(front, at, true, now);
    pass(front, at, false, now + 20)
}

#[test]
fn the_yes_key_follows_the_language() {
    assert_eq!(Language::ALL.map(yes_code), [21, 24, 21, 36]);
}

#[test]
fn a_screen_is_entered_with_its_background_and_each_items_f0() {
    let mut front = front();
    assert_eq!(front.screen(), Screen::MainMenu);
    assert_eq!(pixel(&mut front, (0, 0)), 200);
    assert_eq!(pixel(&mut front, (10, 10)), fill(0, 0));
    assert_eq!(front.take_requests(), [Request::Music(MenuMusic::Menus)]);
    pass(&mut front, (500, 300), false, 20);
    assert_eq!(
        pixel(&mut front, (100, 401)),
        fill(id::STATUS_BAR, 0),
        "no title for a missing string"
    );
}

#[test]
fn hovering_draws_f1_over_names_the_item_and_sounds_after_the_first_pass() {
    let mut front = front();
    front.take_requests();
    pass(&mut front, (12, 12), false, 20);
    assert_eq!(pixel(&mut front, (13, 13)), fill(0, 1));
    assert_eq!(front.take_requests(), Vec::new(), "no sound on the first pass");
    pass(&mut front, (32, 14), false, 40);
    assert_eq!(pixel(&mut front, (13, 13)), fill(0, 0), "put back");
    assert_eq!(front.take_requests(), [Request::Sound(FrontSound::Hover)]);
    pass(&mut front, (34, 14), false, 60);
    assert_eq!(front.take_requests(), Vec::new());
    pass(&mut front, (14, 14), false, 80);
    assert_eq!(
        pixel(&mut front, (101, 401)),
        7,
        "string 0 centred in the status bar"
    );
    assert_eq!(pixel(&mut front, (100, 401)), fill(id::STATUS_BAR, 0));
}

#[test]
fn both_edges_of_an_item_are_on_it_and_a_later_item_in_the_file_wins() {
    let front = front();
    let held = |at| front.items.iter().position(|item| item.holds(at));
    assert_eq!(
        held((14, 14)).map(|index| front.items[index].id),
        Some(id::MAIN_CAMPAIGN)
    );
    assert_eq!(held((15, 14)), None);
    assert_eq!(
        front.items[0].id,
        id::STATUS_BAR,
        "the front list is the reverse of the file"
    );
}

#[test]
fn the_toggle_flips_the_tough_game_and_names_it() {
    let mut front = front();
    click(&mut front, (31, 11), 20);
    assert!(front.is_tough());
    let toggle = front
        .items
        .iter()
        .find(|item| item.id == id::MAIN_DIFFICULTY)
        .unwrap();
    assert_eq!(toggle.shown, picture::toggle::TOUGH);
    click(&mut front, (31, 11), 100);
    assert!(!front.is_tough());
}

#[test]
fn a_campaign_is_chosen_and_its_first_level_started() {
    let mut front = front();
    assert_eq!(click(&mut front, (11, 11), 20), Outcome::Stay);
    assert_eq!(front.screen(), Screen::CampaignMenu);
    let shown = |front: &FrontEnd<'_>, id| front.items.iter().find(|item| item.id == id).unwrap().shown;
    assert_eq!(
        [12, 13, 14].map(|id| shown(&front, id)),
        [picture::era::LOCKED; 3]
    );
    assert_eq!(front.chosen().0, Mode::StoneAge);
    click(&mut front, (30, 52), 100);
    assert_eq!(front.screen(), Screen::CampaignMenu, "a locked era is refused");
    click(&mut front, (20, 52), 200);
    assert_eq!(front.screen(), Screen::StoneAgeMap);
    assert_eq!(
        shown(&front, *id::ERA_LEVELS[0].start()),
        picture::level::UNWON,
        "the next level"
    );
    assert_eq!(
        shown(&front, id::ERA_LEVELS[0].start() + 1),
        picture::level::LOCKED
    );
    pass(&mut front, (21, 102), false, 300);
    assert_eq!(click(&mut front, (21, 102), 320), Outcome::Stay, "locked");
    assert_eq!(
        front.chosen(),
        (Mode::StoneAge, 1),
        "the level is kept though refused"
    );
    let started = click(&mut front, (11, 102), 400);
    assert_eq!(
        started,
        Outcome::Start {
            mode: Mode::StoneAge,
            level: 0
        }
    );
}

#[test]
fn a_won_campaign_level_goes_by_the_score_sheet_and_the_high_scores_to_the_next() {
    let mut front = front();
    click(&mut front, (11, 11), 20);
    click(&mut front, (20, 52), 100);
    click(&mut front, (11, 102), 200);
    front.take_requests();
    front.after_level(
        LevelEnd {
            won: true,
            era_movie: Some(2),
            score: 0,
            clock: 0,
            tally: Tally::default(),
            cheated: false,
        },
        1_000,
    );
    assert_eq!(front.screen(), Screen::ScoreSheet);
    let music_and_movies = |requests: Vec<Request>| {
        requests
            .into_iter()
            .filter(|request| matches!(request, Request::Music(_) | Request::Movie(_)))
            .collect::<Vec<_>>()
    };
    assert_eq!(
        music_and_movies(front.take_requests()),
        [Request::Music(MenuMusic::Menus), Request::Movie(2)],
        "the menus' music starts before the movie, which stops it"
    );
    pass(&mut front, (11, 201), false, 1_050);
    click(&mut front, (11, 201), 1_100);
    assert_eq!(front.screen(), Screen::HighScores);
    click(&mut front, (11, 151), 1_200);
    assert_eq!(front.screen(), Screen::StoneAgeMap);
    assert_eq!(
        music_and_movies(front.take_requests()),
        [],
        "the score sheet, the high scores and the map ask for no music"
    );
    assert_eq!(front.progress().of(Mode::StoneAge), 1);
    front.after_level(
        LevelEnd {
            won: false,
            era_movie: None,
            score: 0,
            clock: 0,
            tally: Tally::default(),
            cheated: false,
        },
        2_000,
    );
    assert_eq!(front.screen(), Screen::StoneAgeMap);
    assert_eq!(front.progress().of(Mode::StoneAge), 1);
}

#[test]
fn quitting_waits_for_the_yes_key() {
    let mut front = front();
    let key = |front: &mut FrontEnd<'_>, key, now| key_pass(front, (0, 0), key, now);
    key(&mut front, 1, 20);
    assert_eq!(
        key(&mut front, 21 + 256, 40),
        Outcome::Stay,
        "Shift spoils the code"
    );
    assert_eq!(key(&mut front, 49, 60), Outcome::Stay);
    assert_eq!(key(&mut front, 21, 80), Outcome::Stay, "no question asked");
    key(&mut front, 1, 100);
    assert_eq!(key(&mut front, 21, 120), Outcome::Quit);
}

#[test]
fn the_cursor_is_drawn_every_third_tick_held_on_the_screen_and_put_back() {
    let mut front = front();
    pass(&mut front, (630, 470), false, 50);
    assert_eq!(pixel(&mut front, (604, 444)), 200);
    pass(&mut front, (630, 470), false, 75);
    assert_eq!(pixel(&mut front, (604, 444)), 9);
    pass(&mut front, (300, 300), false, 150);
    assert_eq!(pixel(&mut front, (604, 444)), 200);
}

#[test]
fn animations_step_on_each_tick_of_their_timer() {
    let mut front = front();
    let frame = |front: &FrontEnd<'_>| {
        front
            .items
            .iter()
            .find(|item| item.id == id::MAIN_ANIMATION)
            .unwrap()
            .shown
    };
    pass(&mut front, (500, 300), false, 60);
    assert_eq!(frame(&front), 0);
    pass(&mut front, (500, 300), false, 80);
    assert_eq!(
        (frame(&front), pixel(&mut front, (70, 10))),
        (1, fill(id::MAIN_ANIMATION, 1))
    );
    pass(&mut front, (500, 300), false, 160);
    assert_eq!(frame(&front), 0, "modulo the frame count");
}

#[test]
fn a_tough_game_shows_the_toggles_f2_and_the_status_bar_keeps_the_last_items_text() {
    let mut front = front();
    pass(&mut front, (500, 300), false, 20);
    front.tough = true;
    front.change_screen(Screen::CampaignMenu);
    front.change_screen(Screen::MainMenu);
    let toggle = front
        .items
        .iter()
        .find(|item| item.id == id::MAIN_DIFFICULTY)
        .unwrap();
    assert_eq!(toggle.shown, picture::toggle::TOUGH);
    assert_eq!(
        pixel(&mut front, (31, 11)),
        fill(id::MAIN_DIFFICULTY, picture::toggle::TOUGH)
    );
    let bar = |front: &FrontEnd<'_>| {
        let bar = front.items.iter().find(|item| item.id == id::STATUS_BAR).unwrap();
        bar.text.clone()
    };
    pass(&mut front, (500, 300), false, 40);
    let on_entry = bar(&front);
    pass(&mut front, (12, 12), false, 60);
    let hovered = bar(&front);
    assert_ne!(hovered, on_entry, "the hovered item's string");
    pass(&mut front, (500, 300), false, 80);
    pass(&mut front, (500, 300), false, 100);
    assert_eq!(bar(&front), hovered, "kept once the pointer leaves the item");
}

/// The colour of every pixel of a cursor frame [`solid_cursor`] gives, which nothing else
/// draws.
const CURSOR_COLOUR: u8 = 251;

/// `front` with ten cursor frames each of [`CURSOR_COLOUR`] all over.
fn solid_cursor(front: &mut FrontEnd<'_>) {
    let sheet = vec![CURSOR_COLOUR; 360 * 36];
    front.assets.cursor = IndexedImage::cursor_sheet(leak(sheet)).unwrap();
}

/// Passes `front` along `path`, the pointer at each place for 100 milliseconds in passes of
/// 25 from `now`, and gives the time after.
fn walk(front: &mut FrontEnd<'_>, path: &[(i32, i32)], mut now: u64) -> u64 {
    for &at in path {
        for _ in 0..4 {
            now += 25;
            pass(front, at, false, now);
        }
    }
    now
}

/// The pixels of the cursor's colour the shown picture of `front` holds outside the frame
/// at the pointer's place, held to 604 and 444.
fn trail(front: &mut FrontEnd<'_>) -> usize {
    let (x, y) = (front.pointer.0.min(604), front.pointer.1.min(444));
    let inside = |at: usize| {
        let (px, py) = (
            i32::try_from(at % WIDTH).unwrap(),
            i32::try_from(at / WIDTH).unwrap(),
        );
        (x..x + 36).contains(&px) && (y..y + 36).contains(&py)
    };
    front
        .picture()
        .iter()
        .enumerate()
        .filter(|&(at, pixel)| *pixel == CURSOR_COLOUR && !inside(at))
        .count()
}

#[test]
fn hovering_from_item_to_item_leaves_no_cursor_behind() {
    let mut front = front();
    solid_cursor(&mut front);
    let path = [
        (11, 11),
        (31, 11),
        (51, 11),
        (71, 11),
        (91, 11),
        (300, 300),
        (101, 401),
    ];
    let now = walk(&mut front, &path, 0);
    walk(&mut front, &[(500, 300)], now);
    assert_eq!(trail(&mut front), 0);
    assert_eq!(
        pixel(&mut front, (500, 300)),
        CURSOR_COLOUR,
        "drawn at the pointer"
    );
}

#[test]
fn the_cursor_stays_shown_through_a_new_screen() {
    let mut front = front();
    solid_cursor(&mut front);
    pass(&mut front, (500, 300), false, 75);
    front.change_screen(Screen::CampaignMenu);
    assert_eq!(pixel(&mut front, (500, 300)), CURSOR_COLOUR);
    pass(&mut front, (400, 300), false, 100);
    assert_eq!(pixel(&mut front, (400, 300)), CURSOR_COLOUR, "between ticks");
    assert_eq!(trail(&mut front), 0);
}

/// Whether pixel `at` of the screen is on an item of `front` that a hover leaves as it is
/// not: the status bar, which names what was hovered, or an animation, which steps.
fn changes_by_itself(front: &FrontEnd<'_>, at: usize) -> bool {
    let point = (
        i32::try_from(at % WIDTH).unwrap(),
        i32::try_from(at / WIDTH).unwrap(),
    );
    front
        .items
        .iter()
        .any(|item| (item.id == id::STATUS_BAR || item.kind == ItemKind::Animation) && item.holds(point))
}

/// Hovers over each item of `front`'s screen in turn from `now`, then moves off them all,
/// and checks that every pixel is back as the screen was before, but those
/// [`changes_by_itself`] names. Gives the time after.
fn hover_each_and_compare(front: &mut FrontEnd<'_>, away: (i32, i32), now: u64) -> u64 {
    let before = front.picture.clone();
    let path: Vec<(i32, i32)> = front
        .items
        .iter()
        .filter(|item| item.id != id::STATUS_BAR)
        .map(|item| {
            (
                i32::from(item.place.x) + i32::from(item.place.w) / 2,
                i32::from(item.place.y) + i32::from(item.place.h) / 2,
            )
        })
        .collect();
    let now = walk(front, &path, now);
    let now = walk(front, &[away], now);
    let changed: Vec<usize> = (0..WIDTH * HEIGHT)
        .filter(|&at| front.picture[at] != before[at] && !changes_by_itself(front, at))
        .collect();
    assert_eq!(
        changed.len(),
        0,
        "first changed at {:?}",
        changed.first().map(|at| (at % WIDTH, at / WIDTH))
    );
    now
}

#[test]
fn an_era_icon_is_put_back_whole_and_a_locked_one_takes_no_press() {
    let mut front = front();
    click(&mut front, (11, 11), 20);
    assert_eq!(front.screen(), Screen::CampaignMenu);
    let now = hover_each_and_compare(&mut front, (600, 40), 100);
    let shown = |front: &FrontEnd<'_>, id| front.items.iter().find(|item| item.id == id).unwrap().shown;

    pass(&mut front, (31, 52), false, now);
    front.take_requests();
    pass(&mut front, (31, 52), true, now + 20);
    assert_eq!(front.take_requests(), Vec::new(), "a locked icon takes no press");
    pass(&mut front, (31, 52), false, now + 40);
    assert_eq!(front.take_requests(), [Request::Sound(FrontSound::Refused)]);
    assert_eq!(shown(&front, 12), picture::era::LOCKED);

    pass(&mut front, (21, 52), false, now + 60);
    front.take_requests();
    pass(&mut front, (21, 52), true, now + 80);
    assert_eq!(front.take_requests(), [Request::Sound(FrontSound::Press)]);
    assert_eq!(shown(&front, 11), picture::PRESSED);
    assert_eq!(
        pixel(&mut front, (22, 53)),
        fill(11, 1),
        "f1 over the pressed picture"
    );
    pass(&mut front, (600, 40), true, now + 100);
    assert_eq!(shown(&front, 11), picture::era::OPEN);
    assert_eq!(pixel(&mut front, (22, 53)), fill(11, 0), "put back whole");
}

#[test]
fn the_cursor_follows_the_pointer_every_pass_and_takes_a_new_frame_every_third_tick() {
    let mut front = front();
    let sheet: Vec<u8> = (0..36)
        .flat_map(|_| (0..360).map(|x| 240 + u8::try_from(x / 36).unwrap()))
        .collect();
    front.assets.cursor = IndexedImage::cursor_sheet(leak(sheet)).unwrap();
    pass(&mut front, (300, 300), false, 75);
    assert_eq!(pixel(&mut front, (300, 300)), 240);
    pass(&mut front, (320, 300), false, 95);
    assert_eq!(pixel(&mut front, (320, 300)), 240, "moved with the same frame");
    assert_ne!(pixel(&mut front, (300, 300)), 240);
    pass(&mut front, (340, 300), false, 150);
    assert_eq!(
        pixel(&mut front, (340, 300)),
        241,
        "the next frame on the third tick"
    );
}

#[test]
fn the_button_flags_tell_a_press_a_release_and_a_drag() {
    assert!(Buttons::LEFT.left_pressed());
    assert!(!Buttons::LEFT.left_released() && !Buttons::LEFT.left_dragging());
    assert!(Buttons::LEFT_CHANGED.left_released());
    assert!(!Buttons::LEFT_CHANGED.left_pressed());
    assert!(Buttons::LEFT_HELD.left_dragging());
    assert!(Buttons::RIGHT_CHANGED.right_released());
    assert!(!Buttons::RIGHT.right_released());
    assert!(!(Buttons::RIGHT | Buttons::LEFT_HELD).left_released());
}
