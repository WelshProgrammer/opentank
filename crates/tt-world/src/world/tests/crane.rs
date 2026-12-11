use tt_formats::era::EraNumber;

use super::*;
use crate::animation;
use crate::local::input::Buttons;
use crate::local::steer::{Keys, Steering};
use crate::order::{Action, Order};
use crate::sound::Sample;

const CARRIER_Y: i32 = GROUND + 504_480;
/// The crane's objects: the carrier is made first, then the flyer, and the magnet after a
/// number that is passed over.
const CARRIER: usize = 0;
const FLYER: usize = 1;
const MAGNET: usize = 3;

/// How far the flyer sits above the carrier: the magnet's highest y less the flyer's lowest.
const ABOVE: i32 = 30 * 256 + 100 * 256;

const BOXES: [(u16, [i16; 3], [i16; 3]); 2] = [
    (349, [-300, -100, -300], [300, 150, 300]),
    (348, [-50, -220, -60], [50, 30, 60]),
];

fn crane_world(owner: u8) -> (Pack, World) {
    crane_in(Pack::new(&BOXES), owner)
}

pub(super) fn crane_in(pack: Pack, owner: u8) -> (Pack, World) {
    let record = crane(5 * ONE, 3 * ONE, owner);
    let world = world_of(
        map(|_, _| 2),
        &[(Array::Cranes, &[&record])],
        &[player(2), player(2)],
        &pack,
    )
    .unwrap();
    (pack, world)
}

fn places(world: &World) -> [[i32; 3]; 2] {
    let [carrier, flyer, _, _] = world.objects() else {
        panic!("a crane takes four numbers");
    };
    [flyer, carrier].map(|object| object.position().map(|value| value.0))
}

fn push(first: i16, second: i16) -> Order {
    Order {
        player: Player::new(0),
        object: 1,
        action: Action::MoveCrane { first, second },
    }
}

#[test]
fn the_carrier_keeps_its_height_over_the_ground_with_the_flyer_above_it() {
    let (pack, mut world) = crane_world(0);
    let x = 5 * ONE;
    let z = 3 * ONE;
    world.step(&pack.tables());
    let rest = [[x, CARRIER_Y + ABOVE, z], [x, CARRIER_Y, z]];
    assert_eq!(places(&world), rest);
    assert_eq!(world.objects()[CARRIER].turn().y, 1_024);
    let magnet = world.objects()[MAGNET].matrix().translation();
    assert_eq!(magnet, [x, CARRIER_Y, z], "the magnet goes with the carrier");
    world.step(&pack.tables());
    assert_eq!(places(&world), rest);
}

#[test]
fn a_move_order_moves_the_crane_on_the_step_after_it_is_given() {
    let (pack, mut world) = crane_world(0);
    let x = 5 * ONE;
    let z = 3 * ONE;
    assert!(world.give(push(40, -3)));
    world.step(&pack.tables());
    assert_eq!(
        places(&world)[1],
        [x, CARRIER_Y, z],
        "not on the step it is given"
    );
    world.step(&pack.tables());
    let moved = [x + 40 * 2_048, CARRIER_Y, z - 3 * 2_048];
    let flown = [moved[0], CARRIER_Y + ABOVE, moved[2]];
    assert_eq!(places(&world), [flown, moved]);
    assert_eq!(world.objects()[FLYER].matrix().translation(), flown);
    assert_eq!(world.objects()[FLYER].velocity(), [Fixed::ZERO; 3]);
    world.step(&pack.tables());
    assert_eq!(places(&world), [flown, moved]);
    assert_eq!(
        world.objects()[CARRIER].velocity(),
        [Fixed::ZERO; 3],
        "no order, no velocity"
    );
}

#[test]
fn an_order_moves_the_crane_of_its_own_player_only() {
    let (pack, mut world) = crane_world(1);
    world.give(push(40, 40));
    world.step(&pack.tables());
    world.step(&pack.tables());
    assert_eq!(places(&world)[1], [5 * ONE, CARRIER_Y, 3 * ONE]);
}

#[test]
fn the_keys_steer_the_keyboard_players_crane_and_no_other() {
    let mut steering = Steering::default();
    let (pack, mut world) = crane_world(0);
    let tables = pack.tables();
    assert!(!world.steer(&mut steering, Keys::empty(), [0, 0], tables.trig));
    assert!(world.steer(&mut steering, Keys::RIGHT, [0, 0], tables.trig));
    world.step(&tables);
    world.step(&tables);
    let [x, _, z] = places(&world)[1];
    assert_eq!([x - 5 * ONE, z - 3 * ONE], [4 * 2_048, -4 * 2_048]);

    let mut steering = Steering::default();
    let (_, mut other) = crane_world(1);
    assert!(!other.steer(&mut steering, Keys::RIGHT, [0, 0], tables.trig));
    assert_eq!(steering, Steering::default());
}

#[test]
fn the_crane_stops_at_the_maps_edge() {
    let (pack, mut world) = crane_world(0);
    let tables = pack.tables();
    let far = 8 * ONE - ONE - 50 * 256;
    assert!(world.give(push(127, 20)));
    world.step(&tables);
    world.step(&tables);
    let z = 3 * ONE + 20 * 2_048;
    assert_eq!(
        places(&world),
        [[far, CARRIER_Y + ABOVE, z], [far, CARRIER_Y, z]],
        "the magnet's box flush with the last square but one"
    );
    let carrier = &world.objects()[CARRIER];
    assert_eq!(carrier.matrix().translation(), [far, CARRIER_Y, z]);
    assert_eq!(
        carrier.velocity().map(|part| part.0),
        [0; 3],
        "a carrier has no weight of its own, so the wall stops it dead, and with the test \
         tables' arccosines all 0 nothing is kept across the wall"
    );

    assert!(world.give(push(-127, -127)));
    world.step(&tables);
    world.step(&tables);
    world.step(&tables);
    let near = [far - 127 * 2_048, CARRIER_Y, 60 * 256];
    assert_eq!(places(&world)[1], near, "at 0 on the near side of z");
}

#[test]
fn the_switch_key_turns_the_magnet_on_and_off_a_step_after_it_goes_down() {
    use crate::magnet::{Button, Requests};

    let (pack, mut world) = crane_world(0);
    let tables = pack.tables();
    let mut button = Button::default();
    let on = |world: &World| world.magnet(Player::new(0)).unwrap().is_on();
    assert!(!on(&world));

    assert!(world.switch_magnet(&mut button, Buttons::MAGNET));
    world.step(&tables);
    assert!(!on(&world), "the order is not due on the step it is given");
    assert!(
        !world.switch_magnet(&mut button, Buttons::MAGNET | Buttons::ADD),
        "held, the key gives no second order"
    );
    world.step(&tables);
    assert!(on(&world));
    assert_eq!(
        world.magnet(Player::new(0)).unwrap().requests(),
        Requests::empty()
    );
    world.step(&tables);
    assert!(on(&world), "and stays on");

    assert!(!world.switch_magnet(&mut button, Buttons::empty()));
    assert!(world.switch_magnet(&mut button, Buttons::MAGNET));
    world.step(&tables);
    world.step(&tables);
    assert!(!on(&world), "the next press turns it off");
    assert_eq!(
        places(&world)[1],
        [5 * ONE, CARRIER_Y, 3 * ONE],
        "nothing else moves"
    );
}

#[test]
fn a_switch_order_goes_to_the_magnet_of_the_orders_player() {
    use crate::magnet::Button;

    let (pack, mut world) = crane_world(1);
    let tables = pack.tables();
    assert_eq!(world.magnet(Player::new(0)), None);
    assert!(
        !world.switch_magnet(&mut Button::default(), Buttons::MAGNET),
        "the keyboard player has no crane"
    );
    let switch = |player: u8| Order {
        player: Player::new(player),
        object: 1,
        action: Action::SwitchMagnet,
    };
    assert!(world.give(switch(0)));
    world.step(&tables);
    world.step(&tables);
    assert!(
        !world.magnet(Player::new(1)).unwrap().is_on(),
        "another player's order"
    );

    assert!(world.give(switch(1)));
    assert!(world.give(switch(1)));
    world.step(&tables);
    world.step(&tables);
    assert!(
        world.magnet(Player::new(1)).unwrap().is_on(),
        "two orders in one step set the one bit"
    );
}

#[test]
fn the_number_a_crane_passes_over_is_handed_out_after_number_511() {
    let (pack, mut world) = crane_world(0);
    let mut make = || {
        let made = world.add(Object::new(Kind::Wall, Pose::NEW), &pack.trig);
        made.map(ObjectNumber::index)
    };
    for number in 4..512 {
        assert_eq!(make(), Some(number));
    }
    assert_eq!(make(), Some(2), "the number between the flyer's and the magnet's");
    assert_eq!(make(), None, "and then the world is full");
}

#[test]
fn a_flyer_keeps_the_model_and_box_it_was_made_with_for_its_shadow_on_every_wing_frame() {
    for (era, made, frames) in [(0, 73, 13), (1, 201, 13), (2, 349, 8)] {
        let record = crane(5 * ONE, 3 * ONE, 0);
        let pack = Pack::round(&BOXES);
        let mut world = world_of(
            map(|_, _| 2),
            &[(Array::Cranes, &[&record])],
            &[player(era)],
            &pack,
        )
        .unwrap();
        let flyer = |world: &World| {
            let object = &world.objects()[FLYER];
            (object.model(), object.made_model(), object.model_bounds())
        };
        let (_, first_made, first_box) = flyer(&world);
        assert_eq!(first_made.map(TypeNumber::get), Some(made), "era {era}");
        let mut shown = std::collections::BTreeSet::new();
        for _ in 0..2 * frames {
            let (model, made, bounds) = flyer(&world);
            shown.insert(model.map(TypeNumber::get));
            assert_eq!((made, bounds), (first_made, first_box), "era {era}");
            world.step(&pack.tables());
        }
        assert_eq!(shown.len(), frames, "era {era} shows each frame of its wingbeat");
    }
}

#[test]
fn a_flyer_is_animated_and_leans_into_its_flight() {
    let (pack, mut world) = crane_in(Pack::round(&BOXES), 0);
    let shown = |world: &World| world.objects()[FLYER].model().map(TypeNumber::get);
    assert_eq!(
        world.objects()[FLYER].animation.number(),
        animation::flyer(EraNumber::from(2))
    );
    assert_eq!(shown(&world), Some(349));
    assert!(world.give(push(40, 0)));
    world.step(&pack.tables());
    assert_eq!(
        shown(&world),
        Some(350),
        "a modern flyer's animation moves on once a step"
    );
    assert_eq!(world.objects()[FLYER].pose.turn.y, 0);
    world.step(&pack.tables());
    let turn = world.objects()[FLYER].pose.turn;
    assert_eq!(
        (turn.x, turn.y, turn.z),
        (227, 250, 3_959),
        "a quarter of the way to its heading of 90 degrees, banked and pitched"
    );
    for _ in 0..7 {
        world.step(&pack.tables());
    }
    assert_eq!(shown(&world), Some(350), "eight frames, round and round");
}

#[test]
fn the_camera_looks_ahead_of_the_flyer_until_a_trigger_asks_for_an_object_or_a_point() {
    use crate::script::Camera;

    let (_, mut world) = crane_world(LOCAL_PLAYER.raw());
    world.sim.objects[FLYER].pose.position[1] = Fixed(GROUND + 7);
    world.sim.objects[FLYER].velocity = [Fixed(8_000), Fixed(-4_000), Fixed(-2_000)];
    let [x, _, z] = world.objects()[FLYER].position().map(|part| part.0);
    assert_eq!(
        world.camera_place(),
        Some([x + 8_000, GROUND + 3, z - 2_000]),
        "a step ahead, and half way down to the ground rounded toward 0"
    );
    world.sim.script.camera = Some(Camera::Flyer);
    assert_eq!(world.camera_place(), Some([x + 8_000, GROUND + 3, z - 2_000]));

    world.sim.script.camera = Some(Camera::Object(u16::try_from(MAGNET).unwrap()));
    assert_eq!(
        world.camera_place(),
        Some(world.objects()[MAGNET].matrix().translation())
    );
    world.sim.script.camera = Some(Camera::Object(500));
    assert_eq!(world.camera_place(), None, "past the last object");

    world.sim.script.camera = Some(Camera::Point { x: 4, z: 2 });
    assert_eq!(world.camera_place(), Some([4 * ONE, GROUND, 2 * ONE]));

    let (_, mut world) = crane_world(1);
    assert_eq!(world.camera_place(), None, "the keyboard player has no crane");
    world.sim.script.camera = Some(Camera::Point { x: 1, z: 2 });
    assert_eq!(world.camera_place(), Some([ONE, GROUND, 2 * ONE]));
}

#[test]
fn a_touched_carrier_gains_a_tenth_of_the_push_and_keeps_its_velocity_with_none() {
    let (_pack, mut world) = crane_world(0);
    let start = [Fixed(1_000), Fixed(77), Fixed(-1_000)];
    world.sim.objects[CARRIER].flags.insert(Flags::TOUCHED);
    world.sim.objects[CARRIER].velocity = start;
    world.sim.cranes[0].push = Some([40 * 256, -3 * 256]);
    world.step_flyer(FLYER);
    assert_eq!(
        world.objects()[CARRIER].velocity().map(|part| part.0),
        [1_000 + 8_191, 77, -1_000 - 614],
        "81,920 and −6,144 times 6,553 / 65,536, rounded to the nearest"
    );
    world.step_flyer(FLYER);
    assert_eq!(world.objects()[CARRIER].velocity()[0].0, 9_191, "no push, kept");
    world.sim.objects[CARRIER].flags.remove(Flags::TOUCHED);
    world.step_flyer(FLYER);
    assert_eq!(world.objects()[CARRIER].velocity().map(|part| part.0), [0, 77, 0]);
}

#[test]
fn a_locked_crane_takes_no_move_and_no_switch() {
    let (pack, mut world) = crane_world(0);
    world.sim.cranes[0].frozen = true;
    assert!(world.give(push(40, 40)));
    assert!(world.give(Order {
        player: Player::new(0),
        object: 1,
        action: Action::SwitchMagnet,
    }));
    world.step(&pack.tables());
    world.step(&pack.tables());
    assert_eq!(places(&world)[1], [5 * ONE, CARRIER_Y, 3 * ONE]);
    assert!(!world.sim.cranes[0].switch.is_on());
}

#[test]
fn action_48_on_the_magnet_asks_it_to_switch() {
    let (pack, mut world) = crane_world(0);
    world.ask_gate(MAGNET, false);
    world.step(&pack.tables());
    assert!(
        !world.sim.cranes[0].switch.is_on(),
        "bit 2 asks nothing of a magnet"
    );
    world.ask_gate(MAGNET, true);
    world.step(&pack.tables());
    assert!(world.sim.cranes[0].switch.is_on());
}

#[test]
fn a_box_refilled_from_the_children_starts_at_the_objects_own_x_and_z() {
    let (pack, mut world) = crane_world(0);
    world.step(&pack.tables());
    let at = world.sim.objects[CARRIER].world.translation();
    let magnet = &mut world.sim.objects[MAGNET];
    magnet.bounds = Bounds {
        lowest: [Fixed(1_000), Fixed(-3_000), Fixed(2_000)],
        highest: [Fixed(4_000), Fixed(-1_000), Fixed(5_000)],
    };
    let below = magnet.world.translation();
    world.sim.objects[CARRIER].bounds = Bounds {
        lowest: [Fixed(-ONE); 3],
        highest: [Fixed(ONE); 3],
    };
    world.refill_from_children(CARRIER);
    let off = |axis: usize| below[axis] - at[axis];
    let boxed = world.sim.objects[CARRIER].bounds;
    assert_eq!(
        boxed.lowest.map(|value| value.0),
        [0.min(1_000 + off(0)), -3_000 + off(1), 0.min(2_000 + off(2))],
        "x and z reach back to the carrier's own place, and the old box plays no part"
    );
    assert_eq!(
        boxed.highest.map(|value| value.0),
        [0.max(4_000 + off(0)), -1_000 + off(1), 0.max(5_000 + off(2))]
    );
}

#[test]
fn a_pterodactyl_or_a_dragon_beats_its_wings_as_frame_7_gives_way_to_a_later_one() {
    let eras = [
        (0, Some(Sample::PTERODACTYL_WINGBEAT), "the stone age"),
        (1, Some(Sample::DRAGON_WINGBEAT), "the medieval era"),
        (2, None, "the modern era"),
    ];
    for (era, beat, name) in eras {
        let record = crane(5 * ONE, 3 * ONE, 0);
        let pack = Pack::new(&BOXES);
        let mut world = world_of(
            map(|_, _| 2),
            &[(Array::Cranes, &[&record])],
            &[player(era)],
            &pack,
        )
        .unwrap();
        let mut beats = Vec::new();
        for frame in [3, 7, 8, 9, 12, 0, 6, 10] {
            world.sim.objects[FLYER].animation.set_frame(frame);
            world.local.sounds.clear();
            world.beat_wings(FLYER);
            beats.push(world.local.sounds.first().map(|sound| sound.sample));
        }
        assert_eq!(
            beats,
            [None, None, beat, None, None, None, None, beat],
            "in {name}"
        );
    }
}
