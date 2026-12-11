use super::pull::{LOOSE, switch, tanks_under_a_magnet};
use super::*;
use crate::effect::{Model, Sort};
use crate::sound::Sample;

/// The objects of [`tanks_under_a_magnet`]: the crane, and then each tank before its
/// wheels, engine and radar.
const CARRIER: usize = 0;
const FLYER: usize = 1;
const MAGNET: usize = 3;
const TANK: usize = 4;
const WHEELS: usize = 5;
const SECOND_TANK: usize = 8;
const ITS_WHEELS: usize = 9;

/// Two tanks of player 0 at rest under a crane, the second two map points up x.
fn two_tanks() -> (Pack, World) {
    let places = [[3 * ONE, REST, 3 * ONE], [5 * ONE, REST, 3 * ONE]];
    let (pack, mut world) = tanks_under_a_magnet(&places, &[0, 0]);
    world.step(&pack.tables());
    world.step(&pack.tables());
    (pack, world)
}

#[test]
fn a_tank_that_meets_a_carrier_moves_only_the_carrier() {
    let (pack, mut world) = two_tanks();
    let tables = pack.tables();
    world.sim.objects[TANK].velocity = [ONE / 8, 0, 0].map(Fixed);
    let (before, stood) = (velocity(&world, TANK), *world.objects()[TANK].matrix());
    world.hand_on([(TANK, WHEELS), (CARRIER, MAGNET)], &tables);
    assert_eq!(velocity(&world, TANK), before);
    assert_eq!(*world.objects()[TANK].matrix(), stood);
    let [x, y, _] = velocity(&world, CARRIER);
    assert!(x > 6_553, "bounced on up x, and pushed apart from the tank: {x}");
    assert_eq!(
        y, 6_553,
        "level with the tank for the bounce, so only the push lifts it"
    );
    assert_eq!(world.held(Player::new(0)), None, "a tank is not hung by a touch");

    let (pack, mut world) = two_tanks();
    world.sim.objects[FLYER].gone = true;
    world.sim.objects[TANK].velocity = [ONE / 8, 0, 0].map(Fixed);
    world.hand_on([(CARRIER, MAGNET), (TANK, WHEELS)], &pack.tables());
    assert_eq!(
        velocity(&world, CARRIER),
        [0; 3],
        "the keyboard player has no crane"
    );
}

#[test]
fn a_tank_that_is_beaming_in_flattens_what_it_lands_on() {
    let (pack, mut world) = two_tanks();
    let tables = pack.tables();
    world.beam_in(ObjectNumber::new(TANK).unwrap());
    world.hand_on([(TANK, WHEELS), (SECOND_TANK, ITS_WHEELS)], &tables);
    let under = &world.objects()[SECOND_TANK];
    assert!(under.flags().contains(Flags::DESTROYED));
    assert!(!under.is_gone(), "it is freed when the step ends");
    assert_eq!(world.sounds().len(), 1);
    assert_eq!(world.sounds()[0].sample, Sample::SQUASHED);
    assert_eq!(velocity(&world, TANK), [0; 3], "and nothing bounces");
    let parts = [1, 2, 3].map(|part| SECOND_TANK + part);
    assert!(
        parts
            .iter()
            .all(|part| world.objects()[*part].flags().contains(Flags::DESTROYED)),
        "everything under a flattened object goes with it"
    );
    let copies: Vec<_> = since_set_up(&world).into_iter().map(|(_, copy)| *copy).collect();
    let mut matrices: Vec<_> = copies.iter().map(|copy| copy.matrix).collect();
    matrices.sort_by_key(|matrix| matrix.translation()[1]);
    let squashed = [1, 2, 3].map(|part| world.objects()[SECOND_TANK + part].world);
    assert_eq!(matrices, squashed, "a copy of each part where it is");
    assert!(copies.iter().all(|copy| matches!(
        copy.sort,
        Sort::Model(Model {
            life: 12,
            growth: Some(_),
            ..
        })
    )));

    world.step(&tables);
    let squeezed = world
        .effects()
        .iter()
        .next()
        .map(|(_, copy)| copy.matrix.rows()[1][1]);
    assert_eq!(
        squeezed,
        Some(52_224),
        "0.8 of its height a step, as the product of two matrices cuts it"
    );
    let gone = [0, 1, 2, 3].map(|part| world.objects()[SECOND_TANK + part].is_gone());
    assert_eq!(gone, [true; 4]);
    assert!(world.was_freed(ObjectNumber::new(SECOND_TANK).unwrap()));
    assert!(!world.objects()[TANK].is_gone());

    world.hand_on([(CARRIER, MAGNET), (TANK, WHEELS)], &tables);
    assert!(!world.objects()[CARRIER].flags().contains(Flags::DESTROYED));
    assert_eq!(
        velocity(&world, CARRIER)[1],
        6_553,
        "a carrier is pushed away as ever"
    );
}

#[test]
fn what_is_destroyed_is_freed_when_the_step_ends() {
    let (pack, mut world) = hang::crane_over([5 * ONE, GROUND + ONE / 2, 3 * ONE], 0);
    let tables = pack.tables();
    let (wheels, carrier) = (ObjectNumber::new(0).unwrap(), hang::CARRIER_OBJECT);
    switch(&mut world);
    assert_eq!(hang::until_held(&mut world, &pack), Some(wheels));
    world.sim.cranes[0].target = Some(wheels);
    let magnet_box = world.objects()[hang::MAGNET].model_bounds();

    world.destroy(0);
    assert_eq!(
        world.held(Player::new(0)),
        Some(wheels),
        "nothing changes until the sweep"
    );
    world.step(&tables);
    assert!(world.objects()[0].is_gone());
    assert!(world.was_freed(wheels));
    assert_eq!(
        world.held(Player::new(0)),
        None,
        "the carrier lets go of it first"
    );
    assert_eq!(world.objects()[carrier].parts().len(), 1);
    assert_eq!(world.objects()[carrier].bounds(), magnet_box);
    assert_eq!(world.magnet_target(Player::new(0)), Some(wheels));

    world.step(&tables);
    assert_eq!(
        world.magnet_target(Player::new(0)),
        None,
        "a target that was freed is dropped"
    );
    assert!(!world.was_freed(wheels), "the table holds the last sweep alone");
    let stood = world.objects()[0].position();
    world.step(&tables);
    assert_eq!(world.objects()[0].position(), stood);
    assert_eq!(
        world.magnet_target(Player::new(0)),
        None,
        "and is not found again"
    );
}

/// A tank of player `owner` at rest as objects 0 to 3, and four crates as objects 4 to 7.
fn tank_and_crates(owner: u8) -> (Pack, World) {
    let pack = tanks::tank_pack();
    let parts = [
        tanks::tank_part(0, 0),
        tanks::tank_part(1, 0),
        tanks::tank_part(3, owner),
    ];
    let parts: Vec<&[u8]> = parts.iter().map(Vec::as_slice).collect();
    let record = tanks::tank([3 * ONE, REST, 3 * ONE], [0; 3], 3);
    let crates: Vec<Vec<u8>> = (1..=4)
        .map(|x| placed(0, [x * ONE, GROUND + ONE / 4, 6 * ONE], [0, 0]))
        .collect();
    let crates: Vec<&[u8]> = crates.iter().map(Vec::as_slice).collect();
    let mut world = world_of(
        map(|_, _| 2),
        &[
            (Array::Tanks, &[&record]),
            (Array::TankParts, &parts),
            (Array::Crates, &crates),
        ],
        &[player(0), player(0)],
        &pack,
    )
    .unwrap();
    world.step(&pack.tables());
    world.step(&pack.tables());
    (pack, world)
}

#[test]
fn a_tank_of_the_keyboard_player_loads_the_crates_it_meets() {
    let (pack, mut world) = tank_and_crates(0);
    let tables = pack.tables();
    let (tank, wheels) = (0, 1);
    let behind = -PART_REACH - 128 * 256 - 13_107;
    let within = |world: &World, index: usize| world.objects()[index].position().map(|part| part.0);

    world.hand_on([(4, 4), (tank, wheels)], &tables);
    let loaded = &world.objects()[4];
    assert_eq!(loaded.parent(), ObjectNumber::new(tank));
    assert!(!loaded.flags().contains(Flags::HITS));
    assert_eq!(
        within(&world, 4),
        [0, (64 - 20) * 256, behind],
        "level with the bottom of the wheels, 13,107 behind them as kind 28 is"
    );
    assert_eq!(world.objects()[4].turn().y, 0, "with no angles");
    assert_eq!(world.objects()[tank].parts().len(), 3);

    world.hand_on([(tank, wheels), (5, 5)], &tables);
    world.hand_on([(6, 6), (tank, wheels)], &tables);
    let number = |index: usize| ObjectNumber::new(index).unwrap();
    assert_eq!(
        world.objects()[tank].cargo(),
        [6, 5, 4].map(number),
        "the last loaded first"
    );
    assert_eq!(world.objects()[tank].parts(), [1, 2, 3].map(number));
    let heights = [6, 5, 4].map(|index| within(&world, index)[1]);
    assert_eq!(
        heights,
        [44, 44 + 256, 44 + 512].map(|units| units * 256),
        "each one after the first stands on the one before"
    );

    world.hand_on([(7, 7), (tank, wheels)], &tables);
    let left = &world.objects()[7];
    assert_eq!(left.parent(), None, "the list has room for three");
    assert!(
        left.is_aloft() && velocity(&world, 7)[1] < 6_553,
        "bounced, and a crate is not pushed apart as other kinds are"
    );
}

#[test]
fn a_tank_loads_only_what_bit_31_marks_and_only_for_the_keyboard_player() {
    let (pack, mut world) = tank_and_crates(1);
    world.hand_on([(4, 4), (0, 1)], &pack.tables());
    assert_eq!(world.objects()[4].parent(), None, "a tank of player 1");
    assert!(world.objects()[4].is_aloft());

    let (pack, mut world) = tank_and_crates(0);
    world.sim.objects[4].flags.remove(Flags::LOADED_BY_TANKS);
    world.hand_on([(4, 4), (0, 1)], &pack.tables());
    assert_eq!(world.objects()[4].parent(), None, "bit 31 is clear");
}

#[test]
fn a_transmitter_has_the_tank_put_down_its_loads_and_then_takes_all_the_room() {
    let (pack, mut world) = tank_and_crates(0);
    let tables = pack.tables();
    let (tank, wheels) = (0, 1);
    let number = |index: usize| ObjectNumber::new(index).unwrap();
    world.hand_on([(4, 4), (tank, wheels)], &tables);
    world.hand_on([(5, 5), (tank, wheels)], &tables);
    assert_eq!(world.objects()[tank].cargo(), [5, 4].map(number));
    let carried = [4, 5].map(|index| world.objects()[index].matrix().translation());

    world.sim.objects[6].kind = Kind::Transmitter(crate::object::Transmitter::default());
    world.hand_on([(6, 6), (tank, wheels)], &tables);
    assert_eq!(
        world.objects()[tank].cargo(),
        [number(6)],
        "the transmitter alone"
    );
    for (index, at) in [4, 5].into_iter().zip(carried) {
        let down = &world.objects()[index];
        assert_eq!(down.parent(), None);
        assert!(down.flags().contains(Flags::HITS), "it can be hit again");
        assert_eq!(
            down.position().map(|part| part.0),
            at,
            "left where it was in the world"
        );
        assert_eq!((down.turn().x, down.turn().y, down.turn().z), (0, 0, 0));
        assert_eq!(down.shade_row(), Some(0));
    }

    world.hand_on([(7, 7), (tank, wheels)], &tables);
    assert_eq!(
        world.objects()[7].parent(),
        None,
        "a tank with a transmitter loads nothing else"
    );
    world.sim.objects[4].kind = Kind::Transmitter(crate::object::Transmitter::default());
    world.hand_on([(4, 4), (tank, wheels)], &tables);
    assert_eq!(
        world.objects()[tank].cargo(),
        [number(6)],
        "not even another transmitter"
    );
}

#[test]
fn the_load_put_down_is_the_one_loaded_first_and_a_tank_that_falls_apart_puts_all_down() {
    let (pack, mut world) = tank_and_crates(0);
    let tables = pack.tables();
    let (tank, wheels) = (0, 1);
    let number = |index: usize| ObjectNumber::new(index).unwrap();
    for load in [4, 5, 6] {
        world.hand_on([(load, load), (tank, wheels)], &tables);
        world.sim.objects[load].glow.light = 30;
    }
    world.unload(tank, tables.trig);
    assert_eq!(world.objects()[tank].cargo(), [6, 5].map(number));
    assert_eq!(world.objects()[4].parent(), None);
    assert_eq!(
        [4, 5].map(|load| world.objects()[load].glow().light),
        [0, 30],
        "the light of the load put down goes back to 0"
    );
    assert_eq!(world.objects()[tank].parts().len(), 3);

    world.take_off(tank, 2, tables.trig);
    assert!(
        world.objects()[tank].flags().contains(Flags::DESTROYED),
        "wheels under a radar are no tank"
    );
    assert_eq!(world.objects()[tank].cargo(), []);
    assert_eq!([5, 6].map(|load| world.objects()[load].parent()), [None; 2]);

    let (_pack, mut world) = tank_and_crates(0);
    world.unload(tank, tables.trig);
    assert_eq!(world.objects()[tank].cargo(), [], "nothing to put down");
}

/// Loose wheels, a boulder of number `boulder` and a sheep on flat ground, as objects 0, 1
/// and 2, and a tank at rest as objects 3 to 5.
fn rollers(boulder: u8) -> (Pack, World) {
    let pack = tanks::tank_pack();
    let part = loose_part(LOOSE, [ONE, REST, ONE], [0; 3], 0, 0);
    let things = [
        placed(8_192, [2 * ONE, GROUND + ONE / 4, ONE], [0, boulder]),
        placed(0, [3 * ONE, GROUND + ONE / 4, ONE], [0, 4]),
    ];
    let things: Vec<&[u8]> = things.iter().map(Vec::as_slice).collect();
    let parts = [tanks::tank_part(0, 0), tanks::tank_part(1, 0)];
    let parts: Vec<&[u8]> = parts.iter().map(Vec::as_slice).collect();
    let record = tanks::tank([5 * ONE, REST, 5 * ONE], [0; 3], 2);
    let mut world = world_of(
        map(|_, _| 2),
        &[
            (Array::BouldersAndSheep, &things),
            (Array::LooseParts, &[&part]),
            (Array::Tanks, &[&record]),
            (Array::TankParts, &parts),
        ],
        &[player(0)],
        &pack,
    )
    .unwrap();
    world.step(&pack.tables());
    world.step(&pack.tables());
    (pack, world)
}

/// Puts the object at `index` in the air a map point above the one at `over`.
fn raise(world: &mut World, pack: &Pack, index: usize, over: usize) {
    let [x, y, z] = world.objects()[over].matrix().translation();
    let mut pose = world.sim.objects[index].pose;
    pose.position = [x, y + ONE, z].map(Fixed);
    world.place(index, pose, &pack.trig);
    world.sim.objects[index].aloft = true;
}

#[test]
fn boulder_0_squashes_what_it_falls_on() {
    let (part, boulder, sheep) = (0, 1, 2);
    let destroyed = |world: &World, index: usize| world.objects()[index].flags().contains(Flags::DESTROYED);
    for (under, mover_first) in [(part, true), (part, false), (sheep, true), (sheep, false)] {
        let (pack, mut world) = rollers(0);
        world.sim.objects[under].aloft = false;
        raise(&mut world, &pack, boulder, under);
        let pair = if mover_first {
            [(boulder, boulder), (under, under)]
        } else {
            [(under, under), (boulder, boulder)]
        };
        world.hand_on(pair, &pack.tables());
        assert!(destroyed(&world, under), "object {under}");
        assert!(!destroyed(&world, boulder));
        let squashed: Vec<Sample> = world.sounds().iter().map(|sound| sound.sample).collect();
        assert_eq!(squashed, [Sample::SQUASHED]);
        assert_eq!(world.score(), 0, "what is squashed here scores nothing");
        world.step(&pack.tables());
        assert!(world.objects()[under].is_gone());
    }

    let (pack, mut world) = rollers(0);
    world.sim.objects[part].aloft = false;
    world.hand_on([(boulder, boulder), (part, part)], &pack.tables());
    assert!(
        !destroyed(&world, part),
        "a boulder that is not in the air bounces"
    );
    assert!(world.objects()[part].is_aloft());

    let (pack, mut world) = rollers(0);
    raise(&mut world, &pack, boulder, part);
    world.sim.objects[part].aloft = true;
    world.hand_on([(boulder, boulder), (part, part)], &pack.tables());
    assert!(
        !destroyed(&world, part),
        "and so does one over a part that is in the air"
    );

    let (pack, mut world) = rollers(1);
    world.sim.objects[part].aloft = false;
    raise(&mut world, &pack, boulder, part);
    world.hand_on([(boulder, boulder), (part, part)], &pack.tables());
    assert!(!destroyed(&world, part), "and any other boulder");
}

#[test]
fn a_tank_squashes_a_sheep_under_its_wheels_and_boulder_0_does_not_bounce_off_a_tank() {
    let (boulder, sheep, tank, wheels, engine) = (1, 2, 3, 4, 5);
    let destroyed = |world: &World, index: usize| world.objects()[index].flags().contains(Flags::DESTROYED);

    let (pack, mut world) = rollers(0);
    world.sim.objects[sheep].aloft = false;
    raise(&mut world, &pack, tank, sheep);
    world.hand_on([(tank, wheels), (sheep, sheep)], &pack.tables());
    assert!(destroyed(&world, sheep));

    let (pack, mut world) = rollers(0);
    world.sim.objects[sheep].aloft = false;
    raise(&mut world, &pack, tank, sheep);
    world.hand_on([(tank, engine), (sheep, sheep)], &pack.tables());
    assert!(
        !destroyed(&world, sheep),
        "any other part of the tank bounces off it"
    );
    assert!(world.objects()[sheep].is_aloft());

    let (pack, mut world) = rollers(0);
    world.sim.objects[boulder].velocity = [ONE / 8, 0, 0].map(Fixed);
    let aloft = world.objects()[boulder].is_aloft();
    world.hand_on([(boulder, boulder), (tank, wheels)], &pack.tables());
    assert_eq!(
        velocity(&world, boulder),
        [ONE / 8, 0, 0],
        "it harms the tank and does not bounce"
    );
    assert_eq!(velocity(&world, tank), [0; 3]);
    assert_eq!(world.objects()[boulder].is_aloft(), aloft);
    assert!(destroyed(&world, boulder), "hit for 4,096 itself");
    assert!(world.objects()[wheels].strength() < FULL_STRENGTH);

    let (pack, mut world) = rollers(1);
    world.hand_on([(boulder, boulder), (tank, wheels)], &pack.tables());
    assert!(world.objects()[tank].is_aloft(), "any other boulder bounces");
}

#[test]
fn a_freed_carrier_drops_its_magnet_and_the_player_has_no_crane() {
    let (pack, mut world) = two_tanks();
    let tables = pack.tables();
    world.destroy(CARRIER);
    world.sweep(&tables);
    assert!(world.objects()[CARRIER].is_gone());
    let magnet = &world.objects()[MAGNET];
    assert!(magnet.flags().contains(Flags::DESTROYED));
    assert_eq!((magnet.parent(), magnet.velocity()), (None, [Fixed::ZERO; 3]));
    assert!(world.crane(LOCAL_PLAYER).is_none());
    world.sweep(&tables);
    assert!(world.objects()[MAGNET].is_gone());
}

#[test]
fn a_load_plays_sample_65_where_it_comes_to_stand_on_the_tank() {
    let (pack, mut world) = tank_and_crates(0);
    let tables = pack.tables();
    let (tank, wheels) = (0, 1);
    world.local.sounds.clear();
    world.hand_on([(4, 4), (tank, wheels)], &tables);
    let [x, _, z] = world.objects()[4].matrix().translation();
    let loaded: Vec<_> = world
        .sounds()
        .iter()
        .filter(|sound| sound.sample == Sample::LOADED)
        .map(|sound| sound.at)
        .collect();
    assert_eq!(
        loaded,
        [(Fixed(x), Fixed(z))],
        "at its world position on the tank"
    );
    assert_ne!(
        world.objects()[4].position()[2],
        Fixed(z),
        "which is not its place within the tank"
    );
}
