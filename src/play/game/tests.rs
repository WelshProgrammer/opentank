use tt_formats::Parse as _;
use tt_formats::kali::Pack;
use tt_formats::level::Array;
use tt_formats::objects::Eras;
use tt_render::{Art, Frame, Panel};
use tt_world::Setting;
use tt_world::local::input::Buttons;
use tt_world::local::keys::Modifiers;
use tt_world::testutil::{self, crane, map, player, world_of};

use super::*;
use crate::play::options::Options;
use crate::play::quicksave::{State, decode, encode};
use crate::play::session::{Stage, level_game};
use crate::play::{Carried, start_view, unpacked};

/// The steps of each run, and the step after which a run is saved and loaded.
const STEPS: usize = 360;
const HALF: usize = 180;

/// The level of the pack the real-disc runs play, and the place the synthetic world's save
/// is sealed for.
const LEVEL: u8 = 0;

/// What step `step` of the runs takes, and whether speech is playing at its frame. Over the
/// run the crane flies and is pushed, its magnet switches, group 2 is shown, the panel and its
/// gauge switch, the chosen tanks stop and the selection empties, an arrow's code steers, and
/// the game pauses and unpauses. A message is spoken for a while, and is still playing one
/// step longer at the frame.
fn input(step: usize) -> (StepInput, bool) {
    let keys = match step {
        0..40 => Keys::RIGHT,
        40..60 => Keys::DOWN,
        150..180 => Keys::UP,
        200..220 => Keys::LEFT | Keys::UP,
        _ => Keys::empty(),
    };
    let counts = match step {
        80..100 => [40, -25],
        120..140 => [-12, 9],
        250..270 => [15, 4],
        _ => [0, 0],
    };
    let buttons = match step {
        60..62 | 160..162 | 300..302 => Buttons::MAGNET,
        _ => Buttons::empty(),
    };
    let code = match step {
        30 => Some(KeyCode::Group(2)),
        50 | 230 => Some(KeyCode::Panel),
        70 => Some(KeyCode::Tab),
        110 => Some(KeyCode::Stop),
        115 => Some(KeyCode::Space),
        130 => Some(KeyCode::Arrow(Keys::LEFT)),
        170 | 176 => Some(KeyCode::Pause),
        _ => None,
    };
    let input = StepInput {
        keys,
        record: Input { counts, buttons },
        code: code.map(|code| Taken {
            code,
            modifiers: Modifiers::empty(),
        }),
        speaking: (100..120).contains(&step),
    };
    (input, (101..121).contains(&step))
}

/// A seat that the test tells whether speech is playing at the frame.
trait Replayed: Seat {
    /// The reading [`Seat::speaking`] gives at the next step's frame.
    fn hear(&mut self, speaking: bool);
}

/// Steps `game` through steps `steps` of [`input`], reaching `seat`.
fn play(game: &mut Game<'_>, seat: &mut impl Replayed, steps: std::ops::Range<usize>) {
    for step in steps {
        let (input, speaking) = input(step);
        seat.hear(speaking);
        game.step(&input, seat);
    }
}

/// The bytes of the quicksave of `game`.
fn saved(game: &Game<'_>) -> Vec<u8> {
    encode(LEVEL, &game.save()).unwrap()
}

/// Where the flyer of the keyboard player's crane is in `game`.
fn flown(game: &Game<'_>) -> Option<[Fixed; 3]> {
    game.world.flyer(LOCAL_PLAYER).map(tt_world::Object::position)
}

/// The state of `game`, sealed as a quicksave and read back.
fn reloaded(game: &Game<'_>) -> State {
    decode(&saved(game), LEVEL).unwrap()
}

/// A seat with no sound, no mouse and no panel, whose frames see nothing. A group's key
/// presses the group's button.
#[derive(Debug, Default)]
struct Bare {
    speaking: bool,
}

impl Replayed for Bare {
    fn hear(&mut self, speaking: bool) {
        self.speaking = speaking;
    }
}

impl Seat for Bare {
    fn sounds(&mut self, _: (&World, &TrigTable), _: Option<(Fixed, Fixed)>, _: bool) {}

    fn speaking(&self) -> bool {
        self.speaking
    }

    fn stream_playing(&self) -> bool {
        false
    }

    fn pause_sound(&mut self) {}

    fn restore_sound(&mut self) {}

    fn click(&mut self) {}

    fn warn(&mut self, _: Warning) {}

    fn switch_mouse(&mut self, _: bool) {}

    fn press(&mut self, code: Option<Taken>) -> Option<Group> {
        match code?.code {
            KeyCode::Group(group) => Group::new(group),
            _ => None,
        }
    }

    fn switch_panel(&mut self, _: &World) {}

    fn tab(&mut self, _: &World) {}

    fn zoom_radar(&mut self, _: bool) {}

    fn step_panel(&mut self, _: &World, _: &PanelFrame, _: ScreenPoint) {}

    fn show_loaded(&mut self, _: &World) {}

    fn observe(&mut self, _: &World, _: ScreenPoint) -> Observed<'_> {
        Observed {
            drawn: &[],
            stirred: &[],
        }
    }
}

/// The synthetic world's game: a crane of the keyboard player's on a flat map of 8 points a
/// side, with no texts, as a level's set-up leaves it.
fn bare_game(pack: &testutil::Pack) -> Game<'_> {
    let record = crane(5 * Fixed::ONE.0, 3 * Fixed::ONE.0, 0);
    let world = world_of(
        map(|_, _| 2),
        &[(Array::Cranes, &[&record])],
        &[player(2), player(2)],
        pack,
    )
    .unwrap();
    let view = start_view(None, &world, true);
    let mut game = Game::new(view, world, pack.tables(), Vec::new());
    game.observe(&mut Bare::default());
    game
}

#[test]
fn two_games_given_the_same_inputs_end_in_the_same_world_and_the_same_save() {
    let pack = testutil::Pack::new(&[]);
    let fresh = bare_game(&pack);
    let (mut first, mut second) = (bare_game(&pack), bare_game(&pack));
    play(&mut first, &mut Bare::default(), 0..STEPS);
    play(&mut second, &mut Bare::default(), 0..STEPS);
    assert!(first.world == second.world, "the worlds end alike");
    assert_eq!(saved(&first), saved(&second), "and so do their saves");
    assert_ne!(flown(&first), flown(&fresh), "the crane flew");
    assert!(first.pause == fresh.pause, "the game was unpaused again");
}

#[test]
fn a_game_saved_and_loaded_halfway_plays_on_as_the_game_that_was_not() {
    let pack = testutil::Pack::new(&[]);
    let mut whole = bare_game(&pack);
    play(&mut whole, &mut Bare::default(), 0..STEPS);
    let mut halved = bare_game(&pack);
    play(&mut halved, &mut Bare::default(), 0..HALF);
    let state = reloaded(&halved);
    let mut loaded = bare_game(&pack);
    loaded.load(state, &mut Bare::default());
    assert_eq!(saved(&loaded), saved(&halved), "the load is the save");
    play(&mut loaded, &mut Bare::default(), HALF..STEPS);
    assert_eq!(
        saved(&loaded),
        saved(&whole),
        "the loaded game plays on as the whole did"
    );
}

/// A seat with no sound and no mouse, with the level's panel and a frame that observes the
/// world without drawing it.
struct Headless<'a> {
    panel: Panel<'a>,
    frame: Frame,
    art: &'a Art<'a>,
    eras: &'a Eras,
    speaking: bool,
}

impl<'a> Headless<'a> {
    /// The seat of `panel`, drawn from `art`, as a loop starts with it.
    fn new(panel: Panel<'a>, art: &'a Art<'a>, eras: &'a Eras) -> Self {
        let mut frame = Frame::new(Options::default().order);
        frame.show_panel(panel.is_shown());
        Self {
            panel,
            frame,
            art,
            eras,
            speaking: false,
        }
    }
}

impl Replayed for Headless<'_> {
    fn hear(&mut self, speaking: bool) {
        self.speaking = speaking;
    }
}

impl Seat for Headless<'_> {
    fn sounds(&mut self, _: (&World, &TrigTable), _: Option<(Fixed, Fixed)>, _: bool) {}

    fn speaking(&self) -> bool {
        self.speaking
    }

    fn stream_playing(&self) -> bool {
        false
    }

    fn pause_sound(&mut self) {}

    fn restore_sound(&mut self) {}

    fn click(&mut self) {}

    fn warn(&mut self, _: Warning) {}

    fn switch_mouse(&mut self, _: bool) {}

    fn press(&mut self, code: Option<Taken>) -> Option<Group> {
        self.panel.press(code)
    }

    fn switch_panel(&mut self, world: &World) {
        self.panel.switch(world, self.art, self.eras);
        self.frame.show_panel(self.panel.is_shown());
    }

    fn tab(&mut self, world: &World) {
        self.panel.tab(world);
    }

    fn zoom_radar(&mut self, closer: bool) {
        self.panel.zoom(closer);
    }

    fn step_panel(&mut self, world: &World, frame: &PanelFrame, view: ScreenPoint) {
        self.panel.step(world, frame, view, self.art, self.eras);
    }

    fn show_loaded(&mut self, world: &World) {
        self.panel.show(world, self.art, self.eras);
        self.frame.show_panel(world.panel().shown);
    }

    fn observe(&mut self, world: &World, view: ScreenPoint) -> Observed<'_> {
        self.frame.observe(self.art, world, view)
    }
}

#[test]
#[ignore = "needs OPENTANK_IMAGE"]
fn games_of_a_real_level_given_the_same_inputs_end_alike_with_a_load_halfway_or_without() {
    let (_files, data) = unpacked::shared();
    let bytes = data.read_pack().unwrap();
    let pack = Pack::parse(&bytes).unwrap();
    let stage = Stage::read(&pack, LEVEL).unwrap();
    let pages = stage.pages().unwrap();
    let art = stage.art(&pages).unwrap();
    let level = stage.level_art(&art);
    let set_up = || {
        let (game, panel) = level_game(&stage, level, Carried::default(), None, Setting::default()).unwrap();
        (game, Headless::new(panel, &art, level.tables.eras))
    };
    let observed = || {
        let (mut game, mut seat) = set_up();
        game.observe(&mut seat);
        (game, seat)
    };
    let (fresh, _) = observed();
    let (mut first, mut first_seat) = observed();
    let (mut second, mut second_seat) = observed();
    play(&mut first, &mut first_seat, 0..STEPS);
    play(&mut second, &mut second_seat, 0..STEPS);
    assert!(first.world == second.world, "the worlds end alike");
    assert_eq!(saved(&first), saved(&second), "and so do their saves");
    assert_ne!(flown(&first), flown(&fresh), "the crane flew");

    let (mut halved, mut halved_seat) = observed();
    play(&mut halved, &mut halved_seat, 0..HALF);
    let (mut loaded, mut loaded_seat) = set_up();
    loaded.load(reloaded(&halved), &mut loaded_seat);
    assert_eq!(saved(&loaded), saved(&halved), "the load is the save");
    play(&mut loaded, &mut loaded_seat, HALF..STEPS);
    assert_eq!(
        saved(&loaded),
        saved(&first),
        "the loaded game plays on as the whole did"
    );
}
