use super::pull::{LOOSE, switch};
use super::*;
use crate::object::{PartBits, Reaches, Side};
use crate::order::{Action, Order};
use crate::world::handlers::Hit;
use tt_maths::TurnOrder;

/// Where the tall wheels of these tests rest on the flat ground: half a map point up.
const TALL_REST: i32 = GROUND + ONE / 2;

/// The height of the carrier over the flat ground.
const CARRIER: i32 = GROUND + 504_480;

/// The bottom of the magnet's box, which is the carrier's, and the top of the wheels'.
const BOTTOM: i32 = -220 * 256;
const TOP: i32 = ONE / 2;

/// The y the wheels hang at within the carrier, and in the world.
const HUNG: i32 = BOTTOM - TOP;

/// The crane's objects after the wheels: the carrier is made first, then the flyer, and the
/// magnet after a number that is passed over.
pub(super) const CARRIER_OBJECT: usize = 1;
const FLYER: usize = 2;
pub(super) const MAGNET: usize = 4;

/// A crane of player 0 over (5, 3) of flat ground, with true trig tables, and one set of
/// loose wheels a map point tall at `place`, turned by `y_angle`. The wheels are object 0.
pub(super) fn crane_over(place: [i32; 3], y_angle: i16) -> (Pack, World) {
    let pack = Pack::round(&[
        (349, [-300, -100, -300], [300, 150, 300]),
        (348, [-50, -220, -60], [50, 30, 60]),
        (0, [-100, -128, -90], [100, 128, 90]),
    ]);
    let part = loose_part(LOOSE, place, [0, y_angle, 0], 0, 0);
    let record = crane(5 * ONE, 3 * ONE, 0);
    let world = world_of(
        map(|_, _| 2),
        &[(Array::LooseParts, &[&part]), (Array::Cranes, &[&record])],
        &[player(2)],
        &pack,
    )
    .unwrap();
    (pack, world)
}

/// Steps until the carrier of player 0's crane holds something, 20 times at the most.
pub(super) fn until_held(world: &mut World, pack: &Pack) -> Option<ObjectNumber> {
    (0..20).find_map(|_| {
        world.step(&pack.tables());
        world.held(Player::new(0))
    })
}

fn fly(world: &mut World, first: i16) {
    let flyer = u16::try_from(FLYER).unwrap();
    assert!(world.give(Order {
        player: Player::new(0),
        object: flyer,
        action: Action::MoveCrane { first, second: 0 },
    }));
}

fn world_place(world: &World, index: usize) -> [i32; 3] {
    world.objects()[index].matrix().translation()
}

#[test]
fn a_part_pulled_up_to_the_magnet_is_hung_from_the_carrier() {
    let (pack, mut world) = crane_over([5 * ONE, TALL_REST, 3 * ONE], 300);
    let tables = pack.tables();
    let magnet_box = world.objects()[MAGNET].model_bounds();
    let part_box = world.objects()[0].bounds();
    assert_eq!(world.objects()[CARRIER_OBJECT].bounds(), magnet_box);
    switch(&mut world);
    assert_eq!(until_held(&mut world, &pack), ObjectNumber::new(0));

    let [part, carrier, ..] = world.objects() else {
        panic!("wheels and a crane");
    };
    assert_eq!(part.parent(), ObjectNumber::new(CARRIER_OBJECT));
    assert_eq!(carrier.parts().len(), 2, "the magnet and the wheels");
    assert_eq!(part.position().map(|part| part.0), [0, HUNG, 0]);
    assert_eq!(world_place(&world, 0), [5 * ONE, CARRIER + HUNG, 3 * ONE]);
    assert_eq!(part.velocity(), [Fixed::ZERO; 3]);
    let turn = part.turn();
    assert_eq!((turn.order, turn.x, turn.z), (TurnOrder::Zxy, 0, 0));
    assert!(
        (turn.y - (4_096 + 300 - 1_024)).abs() <= 12,
        "as the carrier, a quarter turn round, saw it, to an entry of the arcsine table: {}",
        turn.y
    );
    assert_eq!(
        carrier.weight(),
        part.weight(),
        "a carrier weighs nothing of its own"
    );
    assert_eq!(carrier.velocity(), [Fixed::ZERO; 3]);

    let grown = carrier.model_bounds();
    assert_eq!(
        (grown.lowest[1].0, grown.highest[1]),
        (BOTTOM - ONE, magnet_box.highest[1]),
        "the bottom drops by the height of the wheels"
    );
    assert_eq!(
        [
            grown.lowest[0].0,
            grown.highest[0].0,
            grown.lowest[2].0,
            grown.highest[2].0
        ],
        [-100 * 256, 100 * 256, -90 * 256, 90 * 256],
        "the wider of the two models each way"
    );
    let wide = carrier.bounds();
    assert_eq!(
        [wide.lowest[1].0, wide.highest[1].0],
        [HUNG + part_box.lowest[1].0, magnet_box.highest[1].0],
        "the mover, aloft with bit 5, refills the box from the magnet and the wheels"
    );
    for axis in [0, 2] {
        assert_eq!(wide.lowest[axis], part_box.lowest[axis]);
        assert_eq!(wide.highest[axis], part_box.highest[axis]);
    }
    let hung = Bounds {
        lowest: [part_box.lowest[0], magnet_box.lowest[1], part_box.lowest[2]],
        highest: [part_box.highest[0], magnet_box.highest[1], part_box.highest[2]],
    };
    assert_eq!(
        carrier.reaches(),
        Reaches::of(&hung),
        "the reaches are those of the box the hang gave, which the refill leaves"
    );

    for _ in 0..3 {
        world.step(&tables);
    }
    assert_eq!(
        world.magnet_target(Player::new(0)),
        ObjectNumber::new(0),
        "the table keeps its entry"
    );
    assert_eq!(
        world.objects()[0].velocity(),
        [Fixed::ZERO; 3],
        "what is held is not pulled"
    );

    fly(&mut world, 32);
    world.step(&tables);
    world.step(&tables);
    assert_eq!(world.objects()[CARRIER_OBJECT].velocity()[0], Fixed(ONE));
    assert_eq!(
        world_place(&world, 0),
        [6 * ONE, CARRIER + HUNG, 3 * ONE],
        "it moves with the carrier"
    );
    assert_eq!(world.objects()[0].position().map(|part| part.0), [0, HUNG, 0]);
}

#[test]
fn a_magnet_that_goes_off_lets_go_a_quarter_point_down() {
    let (pack, mut world) = crane_over([5 * ONE, TALL_REST, 3 * ONE], 300);
    let tables = pack.tables();
    let magnet_box = world.objects()[MAGNET].model_bounds();
    switch(&mut world);
    assert!(until_held(&mut world, &pack).is_some());
    switch(&mut world);
    world.step(&tables);
    assert!(
        world.held(Player::new(0)).is_some(),
        "an order is carried out a step later"
    );
    world.step(&tables);

    assert_eq!(world.held(Player::new(0)), None);
    assert_eq!(world.magnet_target(Player::new(0)), None);
    let [part, carrier, ..] = world.objects() else {
        panic!("wheels and a crane");
    };
    assert_eq!(part.parent(), None);
    assert_eq!(carrier.parts().len(), 1);
    assert_eq!(carrier.weight(), Fixed::ZERO);
    assert_eq!([carrier.bounds(), carrier.model_bounds()], [magnet_box; 2]);
    assert_eq!(carrier.reaches(), Reaches::of(&magnet_box));
    let turn = part.turn();
    assert_eq!((turn.order, turn.x, turn.z), (TurnOrder::Zxy, 0, 0));
    assert!(
        (turn.y - 300).abs() <= 12,
        "turned as it was, to an entry of the arcsine table: {}",
        turn.y
    );
    assert_eq!(part.part_marks().bits, PartBits::empty());
    assert!(part.is_aloft());
    assert_eq!(
        part.velocity().map(|part| part.0),
        [0, -8_120, 0],
        "stopped as the magnet's target, and then a step of its fall"
    );
    assert_eq!(
        world_place(&world, 0),
        [5 * ONE, CARRIER + HUNG - 16_384 - 8_120, 3 * ONE]
    );

    let landed = (0..200).find(|_| {
        world.step(&tables);
        let part = &world.objects()[0];
        !part.is_aloft() && part.velocity() == [Fixed::ZERO; 3]
    });
    assert!(landed.is_some());
    assert_eq!(world_place(&world, 0), [5 * ONE, TALL_REST, 3 * ONE]);
}

#[test]
fn what_is_let_go_and_is_no_target_leaves_with_the_carriers_velocity() {
    let (pack, mut world) = crane_over([5 * ONE, TALL_REST, 3 * ONE], 0);
    let tables = pack.tables();
    switch(&mut world);
    assert!(until_held(&mut world, &pack).is_some());
    world.sim.cranes[0].target = None;
    fly(&mut world, 32);
    switch(&mut world);
    world.step(&tables);
    world.step(&tables);
    let part = &world.objects()[0];
    assert_eq!(part.parent(), None);
    assert_eq!(
        part.velocity().map(|part| part.0),
        [63_898, -7_987, 0],
        "the carrier's map point a step, less the air's drag and with a step of the fall"
    );
    assert_eq!(
        part.part_marks().bits,
        PartBits::NO_STEER,
        "nothing was forgotten"
    );
}

/// The touch of the magnet of the crane and object 0, as the carrier's handler gets it.
const TOUCH: Hit = Hit {
    a: CARRIER_OBJECT,
    b: 0,
    part_a: MAGNET,
    part_b: 0,
};

/// A crane with its magnet on and loose wheels on the ground under it, which are far from
/// touching it.
/// A crane of player 0 with its magnet on over loose wheels whose box reaches `half` units
/// of 256 above and below their middle, at rest on the ground under it.
fn crane_over_wheels_of(half: i16) -> (Pack, World) {
    let pack = Pack::round(&[
        (349, [-300, -100, -300], [300, 150, 300]),
        (348, [-50, -220, -60], [50, 30, 60]),
        (0, [-100, -half, -90], [100, half, 90]),
    ]);
    let rest = GROUND + i32::from(half) * 256;
    let part = loose_part(LOOSE, [5 * ONE, rest, 3 * ONE], [0; 3], 0, 0);
    let record = crane(5 * ONE, 3 * ONE, 0);
    let arrays: [(Array, &[&[u8]]); 2] = [(Array::LooseParts, &[&part]), (Array::Cranes, &[&record])];
    let mut world = world_of(map(|_, _| 2), &arrays, &[player(2)], &pack).unwrap();
    switch(&mut world);
    (pack, world)
}

#[test]
fn a_low_part_is_not_caught_under_a_still_crane() {
    for half in [20, 40] {
        let (pack, mut world) = crane_over_wheels_of(half);
        for step in 0..300 {
            world.step(&pack.tables());
            assert_eq!(
                world.held(Player::new(0)),
                None,
                "half height {half}, step {step}"
            );
        }
        assert_eq!(
            world.magnet_target(Player::new(0)),
            ObjectNumber::new(0),
            "it stays the target"
        );
        assert!(
            world.objects()[0].is_aloft(),
            "pulled up under the magnet, and never hung"
        );
    }
    for half in [64, 128] {
        let (pack, mut world) = crane_over_wheels_of(half);
        assert_eq!(
            until_held(&mut world, &pack),
            ObjectNumber::new(0),
            "a taller part is caught, the lower of the two as the magnet's pulse draws the point in"
        );
    }
}

fn magnet_on() -> (Pack, World) {
    let (pack, mut world) = crane_over([5 * ONE, TALL_REST, 3 * ONE], 0);
    world.sim.cranes[0].switch.ask(crate::magnet::Requests::SWITCH);
    world.sim.cranes[0].switch.step();
    (pack, world)
}

#[test]
fn a_part_that_touches_the_magnet_goes_to_the_carriers_handler() {
    let wheels = (0, 0);
    for pair in [
        [wheels, (CARRIER_OBJECT, MAGNET)],
        [(CARRIER_OBJECT, MAGNET), wheels],
    ] {
        let (pack, mut world) = magnet_on();
        world.hand_on(pair, &pack.tables());
        assert_eq!(world.held(Player::new(0)), ObjectNumber::new(0), "{pair:?}");
    }
    let (pack, mut world) = magnet_on();
    world.hand_on([wheels, (CARRIER_OBJECT, CARRIER_OBJECT)], &pack.tables());
    assert_eq!(world.held(Player::new(0)), None, "another part of the carrier");
    assert!(world.objects()[0].is_aloft(), "which is a bounce");
}

#[test]
fn a_magnet_hangs_only_what_it_can_take() {
    let hung = |change: fn(&mut World)| {
        let (pack, mut world) = magnet_on();
        change(&mut world);
        world.carrier_hit(TOUCH, &pack.trig);
        let bounced = world.objects()[0].is_aloft();
        (world.held(Player::new(0)).map(ObjectNumber::index), bounced)
    };
    assert_eq!(hung(|_| {}), (Some(0), false), "wholly under a magnet that is on");
    assert_eq!(
        hung(|world| world.sim.objects[0].side = Side::Player(Player::new(0))),
        (Some(0), false),
        "the magnet's own side"
    );
    let no = (None, true);
    assert_eq!(
        hung(|world| world.sim.objects[0].side = Side::Player(Player::new(1))),
        no
    );
    assert_eq!(hung(|world| world.sim.objects[0].side = Side::Nobody), no);
    assert_eq!(
        hung(|world| {
            world.sim.cranes[0].switch.ask(crate::magnet::Requests::SWITCH);
            world.sim.cranes[0].switch.step();
        }),
        no,
        "a magnet that is off"
    );
    let high = |world: &mut World| {
        let part = &mut world.sim.objects[0];
        part.own = part.own.with_translation([5 * ONE, CARRIER - ONE / 2, 3 * ONE]);
    };
    assert_eq!(hung(high), no, "a part that is not wholly under the magnet");
    assert_eq!(
        hung(|world| world.sim.cranes[0].held = ObjectNumber::new(FLYER)),
        (Some(FLYER), true),
        "a carrier that holds something already"
    );
}

#[test]
fn the_top_part_of_a_tank_is_taken_off_and_hung_and_no_other_is() {
    let rest = GROUND + 20 * 256;
    let (pack, mut world) = super::pull::tanks_under_a_magnet(&[[5 * ONE, rest, 3 * ONE]], &[0]);
    let tables = pack.tables();
    world.step(&tables);
    world.step(&tables);
    world.sim.cranes[0].switch.ask(crate::magnet::Requests::SWITCH);
    world.sim.cranes[0].switch.step();
    let (carrier, magnet, tank, engine, radar) = (0, 3, 4, 6, 7);
    let touch = |part: usize| Hit {
        a: carrier,
        b: tank,
        part_a: magnet,
        part_b: part,
    };

    world.carrier_hit(touch(engine), &pack.trig);
    assert_eq!(world.held(Player::new(0)), None, "the engine is under the radar");
    assert_eq!(world.objects()[tank].parts().len(), 3);
    assert!(
        world.objects()[tank].is_aloft(),
        "the tank bounces off the carrier"
    );

    assert!(world.objects()[radar].has_no_shadow(), "a radar on a tank");
    world.carrier_hit(touch(radar), &pack.trig);
    assert_eq!(world.held(Player::new(0)), ObjectNumber::new(radar));
    assert!(
        !world.objects()[radar].has_no_shadow(),
        "hung, it casts one again"
    );
    assert_eq!(world.objects()[tank].parts().len(), 2);
    assert_eq!(world.objects()[radar].parent(), ObjectNumber::new(carrier));
    assert_eq!(world.objects()[tank].side(), Side::Anyone, "the engine's");
}
