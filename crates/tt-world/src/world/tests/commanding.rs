use super::pointing::{fly_to, marker};
use super::weapons::armed_with_radars;
use super::*;
use crate::animation::{AnimationNumber, shared};
use crate::drive::Attack;
use crate::effect::Sort;
use crate::local::input::{Buttons, Edges};
use crate::local::keys::{KeyCode, Modifiers, Taken};
use crate::local::panel::PanelCall;
use crate::local::speech::Message;
use crate::object::{MarkerColour, TeamColour};
use crate::order::{Action, Order};
use crate::sound::Sample;
use crate::world::command::{order_square_of, spread};
use crate::world::pointer::Under;

const EAST: [i32; 3] = [9 * ONE + ONE / 2, 0, 4 * ONE + ONE / 2];
const SOUTH: [i32; 3] = [4 * ONE + ONE / 2, 0, 9 * ONE + ONE / 2];
const OPEN: [i32; 3] = [12 * ONE + ONE / 2, 0, 12 * ONE + ONE / 4];

/// The parts of each tank: wheels, engine, weapon and radar dish.
const WEAPON: usize = 3;
const RADAR: usize = 4;

const BOXES: [(u16, [i16; 3], [i16; 3]); 2] = [
    (349, [-300, -100, -300], [300, 150, 300]),
    (348, [-50, -220, -60], [50, 30, 60]),
];

/// A map of 16 points a side with the keyboard player's crane over open ground and three
/// tanks with radar dishes: two of the keyboard player's, here and to the south, and one
/// of player 1 to the east. The last two are marked as beaming in, so they stay where
/// they are. The input's edge bits are kept from step to step.
struct Field {
    world: World,
    flyer: usize,
    own: usize,
    theirs: usize,
    second: usize,
    edges: Edges,
}

impl Field {
    fn new(pack: &Pack) -> Self {
        let crane = crane(OPEN[0], OPEN[2], 0);
        let others: [(Array, &[&[u8]]); 1] = [(Array::Cranes, &[&crane])];
        let tanks = [(HERE, 3), (EAST, 3), (SOUTH, 3)];
        let mut world = armed_with_radars(map_of(16, |_, _| 0), pack, &tanks, &others);
        let made: Vec<usize> = (0..world.objects().len())
            .filter(|index| world.objects()[*index].kind() == Kind::Tank)
            .collect();
        let [own, theirs, second] = made[..] else {
            panic!("three tanks")
        };
        world.own(ObjectNumber::new(second).unwrap(), Player::new(0));
        for tank in [theirs, second] {
            world.beam_in(ObjectNumber::new(tank).unwrap());
        }
        for tank in [own, theirs, second] {
            world.driver_at(tank).unwrap().ranges = (512, 1_024);
            assert!(matches!(
                world.objects()[tank + RADAR].kind(),
                Kind::Part(Part::Radar(_))
            ));
        }
        Self {
            flyer: world.sim.cranes[0].flyer.index(),
            world,
            own,
            theirs,
            second,
            edges: Edges::default(),
        }
    }

    /// One step of the pointer over `place` with `held` down.
    fn point(&mut self, place: [i32; 3], held: Buttons, tables: &Tables<'_>) {
        fly_to(&mut self.world, self.flyer, place);
        let buttons = self.edges.step(held);
        self.world.step_pointer(buttons, tables);
    }

    /// The first button goes down over `place` with `held` down too, and comes up on
    /// the next step.
    fn click(&mut self, place: [i32; 3], held: Buttons, tables: &Tables<'_>) {
        self.point(place, held | Buttons::ACT, tables);
        self.point(place, held, tables);
    }

    fn chosen(&self) -> Vec<usize> {
        let tanks = self.world.selection().tanks().iter();
        tanks.map(|tank| tank.index()).collect()
    }

    /// The messages spoken so far, which are then forgotten.
    fn said(&mut self) -> Vec<u8> {
        let spoken = self.world.speech().spoken().iter();
        let said = spoken.map(|spoken| spoken.message.raw()).collect();
        self.world.local.speech.forget(usize::MAX);
        said
    }

    /// The marker picture on the radar dish of the tank at `tank`.
    fn dish(&self, tank: usize) -> Option<u8> {
        self.world.objects()[tank + RADAR].marker().picture()
    }

    /// The marker's animation, its colour and whether it shows.
    fn sign(&self) -> (Option<AnimationNumber>, MarkerColour, bool) {
        let marker = marker(&self.world);
        let Some(TeamColour::Marker(colour)) = marker.colour else {
            panic!("the marker has a colour of its own")
        };
        (marker.animation.number(), colour, !marker.hidden)
    }

    fn given(&self) -> &[Order] {
        self.world.sim.orders.given()
    }
}

fn order(tank: usize, action: Action) -> Order {
    Order {
        player: LOCAL_PLAYER,
        object: u16::try_from(tank).unwrap(),
        action,
    }
}

const GREEN: MarkerColour = MarkerColour::Green;
const RED: MarkerColour = MarkerColour::Red;

#[test]
fn a_click_chooses_a_tank_the_add_button_keeps_the_rest_and_space_drops_them_all() {
    let pack = Pack::round(&BOXES);
    let tables = pack.tables();
    let mut field = Field::new(&pack);
    let (own, second) = (field.own, field.second);

    field.point(HERE, Buttons::empty(), &tables);
    assert_eq!(field.world.under(field.flyer), Under::Object(own));
    assert_eq!((field.chosen(), field.dish(own)), (vec![], None));
    field.point(HERE, Buttons::ACT, &tables);
    assert_eq!((field.chosen(), field.said()), (vec![own], vec![0]));
    assert_eq!(
        field.dish(own),
        Some(111),
        "the marker of a chosen tank of rank 0"
    );
    field.point(HERE, Buttons::ACT, &tables);
    assert_eq!(field.chosen(), [own], "held, the button does nothing more");
    field.point(HERE, Buttons::empty(), &tables);
    assert_eq!(field.chosen(), [own], "nor does it as it comes up");
    assert_eq!(
        field.sign(),
        (Some(shared::SIGN_OWN_TANK), GREEN, true),
        "choosing starts no flash"
    );

    field.world.driver_at(second).unwrap().rank.set(2);
    field.click(SOUTH, Buttons::ADD, &tables);
    assert_eq!((field.chosen(), field.said()), (vec![own, second], vec![0]));
    assert_eq!((field.dish(own), field.dish(second)), (Some(111), Some(113)));
    field.click(SOUTH, Buttons::ADD, &tables);
    assert_eq!((field.chosen(), field.said()), (vec![own], vec![9]));
    assert_eq!(field.dish(second), None);

    field.click(SOUTH, Buttons::empty(), &tables);
    assert_eq!(
        (field.chosen(), field.said()),
        (vec![second], vec![0]),
        "the rest go, silently"
    );
    assert_eq!((field.dish(own), field.dish(second)), (None, Some(113)));
    field.click(HERE, Buttons::ADD, &tables);
    field.click(HERE, Buttons::empty(), &tables);
    assert_eq!(
        (field.chosen(), field.said()),
        (vec![], vec![0, 9]),
        "a chosen tank clicked without the add button empties the list"
    );

    field.click(HERE, Buttons::empty(), &tables);
    field.click(SOUTH, Buttons::ADD, &tables);
    let space = Taken {
        code: KeyCode::Space,
        modifiers: Modifiers::empty(),
    };
    let with_shift = Taken {
        modifiers: Modifiers::SHIFT,
        ..space
    };
    field.world.key(with_shift, &tables);
    assert_eq!(
        field.chosen(),
        [own, second],
        "a code with a modifier bit is no case"
    );
    field.world.key(space, &tables);
    assert_eq!(field.chosen(), [0_usize; 0]);
    assert_eq!((field.dish(own), field.dish(second)), (None, None));
    assert_eq!(field.said(), [0, 0], "and says nothing");
}

#[test]
fn a_scripted_input_chooses_a_tank_sends_it_to_open_ground_and_then_at_an_enemy() {
    let pack = Pack::round(&BOXES);
    let tables = pack.tables();
    let mut field = Field::new(&pack);
    let (own, theirs) = (field.own, field.theirs);

    field.point(OPEN, Buttons::empty(), &tables);
    assert_eq!(field.world.under(field.flyer), Under::Ground);
    assert!(!field.sign().2, "with no tank chosen open ground shows nothing");
    field.click(OPEN, Buttons::empty(), &tables);
    assert_eq!(field.given(), [], "and a click there does nothing");

    field.click(HERE, Buttons::empty(), &tables);
    assert_eq!(field.chosen(), [own]);

    field.point(OPEN, Buttons::empty(), &tables);
    assert_eq!(
        field.sign(),
        (Some(shared::SIGN_GROUND), GREEN, true),
        "ground the tank can be sent to"
    );
    field.click(OPEN, Buttons::empty(), &tables);
    let to_open = Action::MoveToPlace {
        x: 12 * 256 + 128,
        z: 12 * 256 + 64,
        distance: 0,
    };
    assert_eq!(field.given(), [order(own, to_open)]);
    assert_eq!(field.said(), [0, 3]);
    field.world.step(&tables);
    assert_eq!(
        field.world.sim.orders.due(),
        [order(own, to_open)],
        "carried out a step later"
    );
    field.world.step(&tables);
    let route = field.world.route(ObjectNumber::new(own).unwrap());
    assert_eq!(route.map(|route| route.target), Some((12, 12)));

    field.point(EAST, Buttons::empty(), &tables);
    assert_eq!(field.world.under(field.flyer), Under::Object(theirs));
    let (animation, colour, shown) = field.sign();
    assert_eq!((animation, shown), (Some(shared::SIGN_TARGET), true));
    assert_eq!(
        colour,
        MarkerColour::Flash(3),
        "the move order's flash still runs"
    );
    assert_eq!(field.world.local.pointer.marked, Some(theirs));
    assert_eq!(field.world.objects()[theirs].shade_row(), Some(2));
    assert_eq!(
        field.dish(theirs),
        Some(117),
        "the marker of another player's tank"
    );
    field.world.local.speech.forget(usize::MAX);
    field.click(EAST, Buttons::empty(), &tables);
    let at_them = Action::AttackObject {
        target: u16::try_from(theirs).unwrap(),
        ownerless: Attack::SPARES_OWNERLESS,
    };
    assert_eq!(field.given(), [order(own, at_them)]);
    assert_eq!(field.said(), [1]);
    for part in 1..=RADAR {
        let part = &field.world.objects()[theirs + part];
        assert!(
            part.flags().contains(Flags::HIGHLIGHTED),
            "each part of the target pulses"
        );
    }
    field.world.step(&tables);
    field.world.step(&tables);
    let driver = field.world.driver_of(own).unwrap();
    let wanted = Attack::Object {
        target: u16::try_from(theirs).unwrap(),
        ownerless: Attack::SPARES_OWNERLESS,
    };
    assert!(driver.attack_order == wanted || driver.attack == wanted);

    field.point(OPEN, Buttons::empty(), &tables);
    assert_eq!(
        field.dish(theirs),
        None,
        "the marker ends as the crane leaves the tank"
    );
    assert_eq!(field.world.local.pointer.marked, None);
}

#[test]
fn the_marker_says_what_a_click_would_do_with_tanks_chosen() {
    let pack = Pack::round(&BOXES);
    let tables = pack.tables();
    let mut field = Field::new(&pack);
    let (own, theirs, second) = (field.own, field.theirs, field.second);
    field.click(HERE, Buttons::empty(), &tables);

    field.point(SOUTH, Buttons::empty(), &tables);
    assert_eq!(field.sign(), (Some(shared::SIGN_OWN_TANK), GREEN, true));
    assert_eq!(field.world.objects()[second].shade_row(), Some(5));

    field.point(EAST, Buttons::empty(), &tables);
    assert_eq!(field.sign(), (Some(shared::SIGN_TARGET), RED, true));

    field.point(OPEN, Buttons::empty(), &tables);
    field.world.sim.objects[theirs].owner = None;
    field.point(EAST, Buttons::empty(), &tables);
    assert_eq!(
        field.sign(),
        (Some(shared::SIGN_NO_ORDER), RED, false),
        "a tank nobody owns"
    );
    assert_eq!(field.world.local.pointer.marked, None);
    field.click(EAST, Buttons::empty(), &tables);
    assert_eq!(field.given(), [], "which gets no order");

    field.point(OPEN, Buttons::empty(), &tables);
    assert_eq!(field.sign(), (Some(shared::SIGN_GROUND), GREEN, true));
    field.point(OPEN, Buttons::TARGET, &tables);
    assert_eq!(
        field.sign(),
        (Some(shared::SIGN_TARGET), RED, true),
        "the target button aims at the ground"
    );
    field.world.driver_at(own).unwrap().ranges = (0, 0);
    field.point(OPEN, Buttons::TARGET, &tables);
    assert_eq!(
        field.sign(),
        (Some(shared::SIGN_TARGET), RED, false),
        "no chosen tank has a range"
    );
    field.click(OPEN, Buttons::TARGET, &tables);
    assert_eq!(field.given(), []);

    let weapon = own + WEAPON;
    field.world.take_off(own, weapon, tables.trig);
    field.world.sim.objects[weapon].flags.insert(Flags::HITS);
    let loose = [SOUTH[0] + 4 * ONE, 0, SOUTH[2]];
    field.world.sim.objects[weapon].world = field.world.sim.objects[weapon].world.with_translation(loose);
    field.point(loose, Buttons::empty(), &tables);
    assert_eq!(field.world.under(field.flyer), Under::Object(weapon));
    assert_eq!(
        field.sign(),
        (Some(shared::SIGN_TARGET), RED, false),
        "a loose part hides the marker"
    );
    assert_eq!(field.given(), []);
}

#[test]
fn an_object_tanks_load_shows_its_own_marker_with_a_sample_and_is_moved_to() {
    let pack = Pack::round(&BOXES);
    let tables = pack.tables();
    let mut field = Field::new(&pack);
    let own = field.own;
    field.click(HERE, Buttons::empty(), &tables);
    field.world.local.speech.forget(usize::MAX);

    let theirs = field.theirs;
    let dish = theirs + RADAR;
    field.world.take_off(theirs, dish, tables.trig);
    field.world.sim.objects[dish].kind = Kind::Crate;
    field.world.sim.objects[dish]
        .flags
        .insert(Flags::HITS | Flags::LOADED_BY_TANKS);
    let at = field.world.objects()[dish].world.translation();
    let over = [at[0], 0, at[2] - 2 * ONE];
    field.world.sim.objects[dish].world = field.world.sim.objects[dish].world.with_translation(over);
    field.world.local.sounds.clear();

    field.point(over, Buttons::empty(), &tables);
    assert_eq!(field.world.under(field.flyer), Under::Object(dish));
    assert_eq!(field.sign(), (Some(shared::SIGN_LOAD), GREEN, true));
    assert!(matches!(marker(&field.world).sort, Sort::Marker { kind: 7, .. }));
    let heard: Vec<Sample> = field.world.sounds().iter().map(|sound| sound.sample).collect();
    assert_eq!(heard, [Sample::LOAD_SIGN], "as the animation starts");
    field.point(over, Buttons::empty(), &tables);
    assert_eq!(field.world.sounds().len(), 1, "and not again while it runs");

    field.click(over, Buttons::empty(), &tables);
    let to_it = Action::MoveToPlace {
        x: u16::try_from(over[0] / 256).unwrap(),
        z: u16::try_from(over[2] / 256).unwrap(),
        distance: 0,
    };
    assert_eq!(field.given(), [order(own, to_it)]);
    assert_eq!(field.said(), [3]);

    field.world.step(&tables);
    assert_eq!(
        field
            .world
            .sounds()
            .iter()
            .filter(|sound| sound.sample == Sample::LOAD_SIGN)
            .count(),
        1,
        "kept for the step that follows"
    );
    field.world.step(&tables);
    assert_eq!(
        field
            .world
            .sounds()
            .iter()
            .filter(|sound| sound.sample == Sample::LOAD_SIGN)
            .count(),
        0
    );
}

#[test]
fn the_target_button_sends_the_chosen_tanks_at_a_place_or_at_one_of_themselves() {
    let pack = Pack::round(&BOXES);
    let tables = pack.tables();
    let mut field = Field::new(&pack);
    let (own, second) = (field.own, field.second);
    field.click(HERE, Buttons::empty(), &tables);
    field.click(SOUTH, Buttons::ADD, &tables);
    field.world.driver_at(second).unwrap().rank.set(3);
    field.world.local.speech.forget(usize::MAX);

    field.click(OPEN, Buttons::TARGET, &tables);
    let at_place = Action::AttackPlace {
        x: 12 * 256 + 128,
        y: 0,
        z: 12 * 256 + 64,
    };
    assert_eq!(field.given(), [order(own, at_place), order(second, at_place)]);
    let spoken = field.world.speech().spoken()[0];
    assert_eq!(
        (spoken.message, spoken.rank),
        (Message::Attack, 3),
        "the first tank answers with the highest rank"
    );

    field.world.sim.orders.turn_over();
    field.point(SOUTH, Buttons::TARGET, &tables);
    assert_eq!(
        field.world.objects()[second].shade_row(),
        Some(2),
        "marked as a target"
    );
    field.click(SOUTH, Buttons::TARGET, &tables);
    let at_second = Action::AttackObject {
        target: u16::try_from(second).unwrap(),
        ownerless: Attack::ATTACKS_OWNERLESS,
    };
    assert_eq!(
        field.given(),
        [order(own, at_second), order(second, Action::Stop)],
        "a chosen tank that is itself the target gets a stop"
    );

    field.world.sim.orders.turn_over();
    field.world.driver_at(own).unwrap().ranges = (0, 0);
    field.click(OPEN, Buttons::TARGET, &tables);
    assert_eq!(
        field.given(),
        [order(second, at_place)],
        "a tank with no range gets none"
    );

    field.world.sim.orders.turn_over();
    field.click(OPEN, Buttons::empty(), &tables);
    let spread_out = Action::MoveToPlace {
        x: 12 * 256 + 128,
        z: 12 * 256 + 64,
        distance: 1_448,
    };
    assert_eq!(field.given(), [order(own, spread_out), order(second, spread_out)]);
}

#[test]
fn an_order_flashes_the_marker_through_eleven_colours_a_step_each() {
    let pack = Pack::round(&BOXES);
    let tables = pack.tables();
    let mut field = Field::new(&pack);
    field.click(HERE, Buttons::empty(), &tables);
    field.point(OPEN, Buttons::ACT, &tables);
    let mut colours = vec![field.sign().1];
    for _ in 0..12 {
        field.point(OPEN, Buttons::empty(), &tables);
        colours.push(field.sign().1);
    }
    let flash: Vec<MarkerColour> = (1..=11).map(MarkerColour::Flash).collect();
    assert_eq!(colours[..11], flash[..]);
    assert_eq!(
        colours[11..],
        [GREEN, GREEN],
        "the step after the eleventh leaves the colour"
    );
}

#[test]
fn a_crane_that_takes_no_orders_does_not_act_and_a_lost_radar_takes_its_tank_out() {
    let pack = Pack::round(&BOXES);
    let tables = pack.tables();
    let mut field = Field::new(&pack);
    let own = field.own;
    field.world.sim.cranes[0].frozen = true;
    field.click(HERE, Buttons::empty(), &tables);
    assert_eq!(field.chosen(), [0_usize; 0], "bit 7 of the flyer's record");
    assert_eq!(
        field.sign(),
        (Some(shared::SIGN_OWN_TANK), GREEN, true),
        "the marker still shows"
    );

    field.world.sim.cranes[0].frozen = false;
    field.click(HERE, Buttons::empty(), &tables);
    assert_eq!((field.chosen(), field.dish(own)), (vec![own], Some(111)));
    field.world.take_off(own, own + RADAR, tables.trig);
    assert_eq!(field.chosen(), [0_usize; 0]);
    assert_eq!(field.world.objects()[own + RADAR].marker().picture(), None);
}

#[test]
fn a_move_order_spreads_more_tanks_wider() {
    let distances: Vec<u16> = [0, 1, 2, 9, 10, 25, 26, 200].map(spread).to_vec();
    assert_eq!(distances, [0, 0, 1_448, 1_448, 2_172, 2_172, 2_896, 2_896]);
    assert_eq!(order_square_of([5 * ONE + 7, 9, 130 * ONE - 1]), (5, 129));
    assert_eq!(order_square_of([-ONE / 2, 0, ONE]), (0, 1), "towards 0");
}

#[test]
fn the_stop_key_gives_each_chosen_tank_a_stop_order_and_says_nothing() {
    let pack = Pack::round(&BOXES);
    let tables = pack.tables();
    let mut field = Field::new(&pack);
    let (own, second) = (field.own, field.second);
    field.click(HERE, Buttons::empty(), &tables);
    field.click(SOUTH, Buttons::ADD, &tables);
    field.said();
    let stop = Taken {
        code: KeyCode::Stop,
        modifiers: Modifiers::empty(),
    };
    let with_ctrl = Taken {
        modifiers: Modifiers::CTRL,
        ..stop
    };
    let before = field.given().len();
    field.world.key(with_ctrl, &tables);
    assert_eq!(
        field.given().len(),
        before,
        "a code with a modifier bit is no case"
    );
    field.world.key(stop, &tables);
    assert_eq!(
        field.given()[before..],
        [order(own, Action::Stop), order(second, Action::Stop)]
    );
    assert_eq!(field.said(), [0_u8; 0]);
    assert_eq!(field.chosen(), [own, second], "the list stays as it is");
}

#[test]
fn shift_and_a_number_files_the_chosen_tanks_in_a_group_and_the_number_alone_chooses_it() {
    let pack = Pack::round(&BOXES);
    let tables = pack.tables();
    let mut field = Field::new(&pack);
    let (own, second) = (field.own, field.second);
    let number = |tank: usize| ObjectNumber::new(tank).unwrap();
    let colour = |field: &Field, tank: usize| field.world.objects()[tank + RADAR].colour();
    assert_eq!(
        field.world.group(6),
        [number(second), number(own)],
        "filed last, first"
    );
    assert_eq!(colour(&field, own), Some(TeamColour::Entry(0)));

    field.click(HERE, Buttons::empty(), &tables);
    field.click(SOUTH, Buttons::ADD, &tables);
    field.said();
    field.world.take_panel_calls();
    let group_2 = |modifiers| Taken {
        code: KeyCode::Group(2),
        modifiers,
    };
    field.world.key(group_2(Modifiers::SHIFT), &tables);
    assert_eq!(field.world.group(2), [number(second), number(own)]);
    assert_eq!(field.world.group(6), []);
    assert_eq!(colour(&field, own), Some(TeamColour::Entry(114)));
    let animation = |field: &Field, tank: usize| field.world.objects()[tank + RADAR].marker().animation();
    assert_eq!(
        animation(&field, own),
        Some(20),
        "6 times the slot, plus 8 and the rank"
    );
    assert_eq!(field.said(), [4], "the last tank of the selection answers");
    assert_eq!(field.world.take_panel_calls(), [PanelCall::Refresh]);

    field.world.key(group_2(Modifiers::empty()), &tables);
    assert_eq!(
        field.chosen(),
        [own, second],
        "the number alone is the panel's key"
    );
    field.world.drop_all();
    field.world.choose_group(2);
    assert_eq!(field.chosen(), [second, own], "the chain's order");

    field.world.drop_all();
    field.world.fill_group(2);
    assert_eq!(field.world.group(2), []);
    assert_eq!(field.world.group(6), [number(own), number(second)]);
    assert_eq!(colour(&field, second), Some(TeamColour::Entry(0)));
}

#[test]
fn backspace_takes_the_chosen_tanks_out_of_their_group_and_the_brackets_walk_the_group() {
    let pack = Pack::round(&BOXES);
    let tables = pack.tables();
    let mut field = Field::new(&pack);
    let (own, second) = (field.own, field.second);
    let number = |tank: usize| ObjectNumber::new(tank).unwrap();
    field.click(HERE, Buttons::empty(), &tables);
    field.click(SOUTH, Buttons::ADD, &tables);
    field.world.fill_group(2);
    assert_eq!(field.world.group(2), [number(second), number(own)]);

    field.world.drop_pointed();
    field.world.take_panel_calls();
    field.world.next_in_group(2);
    assert_eq!(
        field.world.pointed(),
        Some(number(own)),
        "the one after the head, which the one before becomes when it is none"
    );
    field.world.next_in_group(2);
    assert_eq!(field.world.pointed(), Some(number(second)), "round to the head");
    assert_eq!(field.world.take_panel_calls(), [PanelCall::Refresh; 2]);
    field.world.previous_in_group(2);
    assert_eq!(
        field.world.pointed(),
        Some(number(own)),
        "the head gives way to the last"
    );
    field.world.previous_in_group(2);
    assert_eq!(field.world.pointed(), Some(number(second)));
    field.world.next_in_group(2);
    assert_eq!(
        field.world.pointed(),
        Some(number(own)),
        "from where `]` last left it"
    );

    let backspace = Taken {
        code: KeyCode::Backspace,
        modifiers: Modifiers::empty(),
    };
    field.world.key(backspace, &tables);
    assert_eq!(field.world.group(2), []);
    assert_eq!(field.world.group(6), [number(second), number(own)]);
    assert_eq!(field.chosen(), [0_usize; 0], "the selection is emptied");
    assert_eq!(
        field.world.pointed(),
        None,
        "a chosen tank that leaves the selection"
    );
    field.world.point_panel_at(Some(number(own)));
    field.world.previous_in_group(2);
    assert_eq!(
        field.world.pointed(),
        Some(number(own)),
        "an empty group: nothing"
    );
    field.world.next_in_group(2);
    assert_eq!(field.world.pointed(), None, "an empty group: dropped");
}
