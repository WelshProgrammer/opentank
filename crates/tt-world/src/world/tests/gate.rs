use super::*;
use crate::object::{GateBits, GateHolder};
use crate::sound::{Bank, Sample};

const HOLDER: usize = 0;
const HALVES: [usize; 2] = [3, 4];

fn gate_world(pack: &Pack) -> World {
    let mut record = placed(0, [8 * ONE, 0, 6 * ONE], [1, 0]);
    put_place(&mut record, 4, [8 * ONE, 0, 6 * ONE], 2, [0; 3]);
    world_of(
        super::machine::wide_map(),
        &[(Array::Gates, &[&record])],
        &[],
        pack,
    )
    .unwrap()
}

fn gate(world: &World) -> GateHolder {
    match world.objects()[HOLDER].kind() {
        Kind::GateHolder(gate) => gate,
        other => panic!("a gate's holder, and it is {other:?}"),
    }
}

fn angles(world: &World) -> [i16; 2] {
    HALVES.map(|half| world.objects()[half].turn().y)
}

#[test]
fn a_gate_is_a_holder_two_towers_and_two_halves_along_its_line() {
    let pack = Pack::round(&[]);
    let world = gate_world(&pack);
    let kinds: Vec<Kind> = world.objects().iter().map(Object::kind).collect();
    let number = |index: usize| ObjectNumber::new(index);
    assert_eq!(
        kinds[1..],
        [
            Kind::GateTower,
            Kind::GateTower,
            Kind::GateFence(number(HOLDER)),
            Kind::GateFence(number(HOLDER))
        ]
    );
    let made = gate(&world);
    assert_eq!((made.bits, made.kind, made.count), (GateBits::SHUTS_SQUARE, 1, 0));
    assert_eq!(
        (made.towers, made.halves),
        ([number(1), number(2)], [number(3), number(4)])
    );
    let types = [1, 2, 3, 4].map(|index| world.objects()[index].type_number().map(TypeNumber::get));
    assert_eq!(
        types,
        [Some(219), Some(220), Some(221), Some(222)],
        "class 21 steps down and 23 up"
    );
    let along = |index: usize| world.objects()[index].position()[0].0 - 8 * ONE;
    assert_eq!(
        [0, 3, 4, 1, 2].map(along),
        [0, -124_518, 124_518, -203_161, 203_161],
        "the halves 1.9 map points out and the towers 3.1, at no angle"
    );
    assert!(
        [0, 1, 2, 3, 4]
            .iter()
            .all(|index| world.objects()[*index].position()[2].0 == 6 * ONE)
    );
    let holder = &world.objects()[HOLDER];
    assert_eq!(holder.bounds().highest[0].0, 2 * ONE);
    assert_eq!(holder.bounds().highest[2].0, 0);
    assert!(holder.flags().contains(Flags::HITS));
    assert!(!world.objects()[HALVES[0]].flags().contains(Flags::HITS));
}

#[test]
fn a_gate_swings_open_over_18_steps_and_shuts_its_squares_until_the_19th() {
    let pack = Pack::round(&[]);
    let mut world = gate_world(&pack);
    let tables = pack.tables();
    world.ask_gate(HOLDER, false);
    world.step(&tables);
    assert_eq!(
        gate(&world).bits,
        GateBits::SHUTS_SQUARE,
        "an ask to close a shut gate is dropped"
    );
    assert_eq!(world.sounds(), []);

    world.ask_gate(HOLDER, true);
    world.step(&tables);
    assert_eq!(gate(&world).bits, GateBits::OPENING | GateBits::SHUTS_SQUARE);
    assert_eq!(
        (gate(&world).count, angles(&world)),
        (1, [-56, 56]),
        "the first swing comes with the ask"
    );
    assert_eq!(
        world
            .sounds()
            .iter()
            .map(|sound| sound.sample)
            .collect::<Vec<_>>(),
        [Sample::new(Bank::MEDIEVAL, 6)]
    );
    for _ in 0..8 {
        world.step(&tables);
    }
    assert!(
        world.objects()[HOLDER].flags().contains(Flags::HITS),
        "touched up to a count of 9"
    );
    world.step(&tables);
    assert!(!world.objects()[HOLDER].flags().contains(Flags::HITS));
    for _ in 0..8 {
        world.step(&tables);
    }
    assert_eq!((gate(&world).count, angles(&world)), (18, [-1_008, 1_008]));
    assert_eq!(gate(&world).bits, GateBits::OPENING | GateBits::SHUTS_SQUARE);
    world.step(&tables);
    assert_eq!(gate(&world).bits, GateBits::empty(), "open");

    world.ask_gate(HOLDER, false);
    world.step(&tables);
    assert_eq!((gate(&world).bits, gate(&world).count), (GateBits::CLOSING, 17));
    for _ in 0..17 {
        world.step(&tables);
    }
    assert_eq!((gate(&world).bits, angles(&world)), (GateBits::CLOSING, [0, 0]));
    assert_eq!(world.shakes().running(), []);
    world.step(&tables);
    assert_eq!(gate(&world).bits, GateBits::SHUTS_SQUARE, "shut");
    assert!(world.objects()[HOLDER].flags().contains(Flags::HITS));
    let shakes: Vec<(u16, i32, i32)> = world
        .shakes()
        .running()
        .iter()
        .map(|shake| (shake.strength, shake.x, shake.z))
        .collect();
    assert_eq!(shakes, [(16, 8, 6)]);
}

#[test]
fn an_ask_to_open_stops_a_closing_gate_where_it_is() {
    let pack = Pack::round(&[]);
    let mut world = gate_world(&pack);
    let tables = pack.tables();
    world.ask_gate(HOLDER, true);
    for _ in 0..19 {
        world.step(&tables);
    }
    world.ask_gate(HOLDER, false);
    for _ in 0..5 {
        world.step(&tables);
    }
    assert_eq!((gate(&world).bits, gate(&world).count), (GateBits::CLOSING, 13));
    world.ask_gate(HOLDER, true);
    world.step(&tables);
    assert_eq!((gate(&world).bits, gate(&world).count), (GateBits::OPENING, 14));
}

#[test]
fn a_closing_gates_holder_moves_a_carrier_it_touches_whatever_part_touched() {
    let pack = Pack::new(&[]);
    let mut gate_record = placed(0, [8 * ONE, 0, 6 * ONE], [1, 0]);
    put_place(&mut gate_record, 4, [8 * ONE, 0, 6 * ONE], 2, [0; 3]);
    let crane_record = crane(8 * ONE, 6 * ONE, 0);
    let mut world = world_of(
        super::machine::wide_map(),
        &[(Array::Cranes, &[&crane_record]), (Array::Gates, &[&gate_record])],
        &[player(2)],
        &pack,
    )
    .unwrap();
    let holder = world
        .objects()
        .iter()
        .position(|object| matches!(object.kind(), Kind::GateHolder(_)))
        .unwrap();
    let carrier = 0;
    let before = world.objects()[carrier].position();
    world.hand_on([(holder, holder), (carrier, carrier)], &pack.tables());
    assert_eq!(
        world.objects()[carrier].position(),
        before,
        "an open gate only bounces"
    );
    if let Kind::GateHolder(gate) = &mut world.sim.objects[holder].kind {
        gate.bits.insert(GateBits::CLOSING);
    }
    world.hand_on([(holder, holder), (carrier, carrier)], &pack.tables());
    assert_ne!(world.objects()[carrier].position(), before);
}
