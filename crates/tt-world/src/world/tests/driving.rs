use super::tanks::{SETTLED, driving_world_of, tank, tank_pack, tank_part, wheels};
use super::*;
use crate::drive::TankNumber;

#[test]
fn a_move_order_finds_a_tank_a_way_and_heads_it_for_the_first_square() {
    use tt_formats::objects::WheelFlags;

    use crate::drive::{DriveFlags, RouteFlags};
    use crate::order::{Action, Order};

    let pack = tank_pack();
    let parts = [tank_part(0, 0)];
    let parts: Vec<&[u8]> = parts.iter().map(Vec::as_slice).collect();
    let tanks = [tank([3 * ONE, 0, 3 * ONE], [0; 3], 1)];
    let tanks: Vec<&[u8]> = tanks.iter().map(Vec::as_slice).collect();
    let mut world = world_of(
        map(|_, _| 0),
        &[(Array::Tanks, &tanks), (Array::TankParts, &parts)],
        &[player(0)],
        &pack,
    )
    .unwrap();
    world.open_ground(&[wheels(WheelFlags::empty(), ONE); 25], &[]);
    let standing = DriveFlags::HALTED | DriveFlags::HOLD_ASKED | DriveFlags::SEARCHES_ON_THE_WAY;
    let tank = ObjectNumber::new(0).unwrap();
    world.own(tank, Player::new(0));
    let order = Order {
        player: Player::new(0),
        object: tank.raw(),
        action: Action::MoveToPlace {
            x: 6 * 256,
            z: 3 * 256 + 200,
            distance: 0,
        },
    };
    assert!(world.give(order));
    let tables = pack.tables();
    world.step(&tables);
    assert_eq!(
        world.driver(tank).unwrap().flags,
        standing,
        "not on the step it is given"
    );
    world.step(&tables);
    let route = world.route(tank).unwrap();
    assert_eq!(route.flags, RouteFlags::ENDED | RouteFlags::FOUND);
    assert_eq!(route.way, [(3, 3), (4, 3), (5, 3), (6, 3)]);
    world.step(&tables);
    let driver = world.driver(tank).unwrap();
    assert!(
        driver
            .flags
            .contains(DriveFlags::MOVING | DriveFlags::DRIVING | DriveFlags::MAKING_FOR)
    );
    assert_eq!((driver.way_point(), driver.making_for()), (Some(1), (4, 3)));
    assert_eq!(driver.speed(), 0, "a tank with no engine has no speed to ask for");
}

#[test]
fn a_wall_shuts_the_squares_under_its_box_to_a_route() {
    use tt_formats::objects::WheelFlags;

    use crate::drive::{RouteFlags, SquareBits};
    use crate::order::{Action, Order};

    let pack = tank_pack();
    let parts = [tank_part(0, 0)];
    let parts: Vec<&[u8]> = parts.iter().map(Vec::as_slice).collect();
    let tanks = [tank([3 * ONE, 0, 3 * ONE], [0; 3], 1)];
    let tanks: Vec<&[u8]> = tanks.iter().map(Vec::as_slice).collect();
    let wall = placed(1_024, [5 * ONE + ONE / 2, 0, 3 * ONE + ONE / 2], [1, 0]);
    let mut world = world_of(
        map_of(16, |_, _| 0),
        &[
            (Array::Tanks, &tanks),
            (Array::TankParts, &parts),
            (Array::Walls, &[&wall]),
        ],
        &[player(0)],
        &pack,
    )
    .unwrap();
    world.open_ground(&[wheels(WheelFlags::empty(), ONE); 25], &[]);
    let (tank, wall) = (ObjectNumber::new(0).unwrap(), 2);
    assert_eq!(world.objects()[wall].kind(), Kind::Wall);
    world.own(tank, Player::new(0));
    let objects_at = |world: &World, square| world.sim.driving.squares.at(square) & SquareBits::OBJECTS;

    world.sim.objects[wall].hidden = true;
    world.mark_objects();
    assert_eq!(
        objects_at(&world, (5, 3)),
        SquareBits::empty(),
        "one that is hidden marks none"
    );
    world.sim.objects[wall].hidden = false;
    world.mark_objects();
    let both_players = SquareBits::from_bits_retain(0b1100_1100 << 24);
    assert_eq!(
        objects_at(&world, (5, 3)),
        both_players,
        "both tests, for players 0 and 1"
    );
    assert_eq!(
        objects_at(&world, (3, 3)),
        SquareBits::from_bits_retain(0b0100_0100 << 24),
        "a tank passes the first test alone, and is filed by the grid"
    );
    assert_eq!(
        objects_at(&world, (6, 4)),
        both_players,
        "to the far corner of its box"
    );
    assert_eq!(objects_at(&world, (7, 3)), SquareBits::empty());

    let order = Order {
        player: Player::new(0),
        object: tank.raw(),
        action: Action::MoveToPlace {
            x: 9 * 256,
            z: 3 * 256 + 200,
            distance: 0,
        },
    };
    assert!(world.give(order));
    let tables = pack.tables();
    world.step(&tables);
    world.step(&tables);
    let route = world.route(tank).unwrap();
    assert_eq!(route.flags, RouteFlags::ENDED | RouteFlags::FOUND);
    let under_the_wall = [(5, 3), (6, 3), (5, 4), (6, 4)];
    assert!(
        route.way.iter().all(|square| !under_the_wall.contains(square)),
        "round the wall: {:?}",
        route.way
    );
    assert_eq!(route.way.last(), Some(&(9, 3)));
}

#[test]
fn the_spread_draws_one_number_only_when_it_stands_on_a_target_nearer_than_the_least() {
    use tt_formats::objects::WheelFlags;

    use crate::drive::{Ring, RouteFlags};

    const SQUARE: i32 = 65_536;
    let pack = tank_pack();
    let parts = [tank_part(0, 0)];
    let parts: Vec<&[u8]> = parts.iter().map(Vec::as_slice).collect();
    let tanks = [tank([3 * ONE, 0, 3 * ONE], [0; 3], 1)];
    let tanks: Vec<&[u8]> = tanks.iter().map(Vec::as_slice).collect();
    let mut world = world_of(
        map(|_, _| 0),
        &[(Array::Tanks, &tanks), (Array::TankParts, &parts)],
        &[player(0)],
        &pack,
    )
    .unwrap();
    world.open_ground(&[wheels(WheelFlags::empty(), ONE); 25], &[]);
    world.own(ObjectNumber::new(0).unwrap(), Player::new(0));
    let search = |world: &mut World, target: (i32, i32), least: i32| {
        let route = world.sim.driving.routes.record_mut(TankNumber::new(0)).unwrap();
        route.ask((3 * SQUARE, 3 * SQUARE), target, false);
        route.ring = Ring {
            nearest: least,
            farthest: least,
        };
        let before = world.sim.random.clone();
        world.search_routes();
        let route = world.sim.driving.routes.record(TankNumber::new(0)).unwrap();
        assert_eq!(route.flags, RouteFlags::ENDED | RouteFlags::FOUND);
        let mut drawn = 0;
        let mut counted = before;
        while counted != world.sim.random && drawn < 2 {
            counted.draw();
            drawn += 1;
        }
        (drawn, route.way.clone())
    };

    let own_square = (3 * SQUARE + 100, 3 * SQUARE + 100);
    let (drawn, way) = search(&mut world, own_square, 4 * SQUARE);
    assert_eq!(drawn, 1, "the target is the start and nearer than the least");
    let end = way.last().copied().unwrap();
    let apart = (i32::from(end.0) - 3, i32::from(end.1) - 3);
    assert_eq!(apart.0 * apart.0 + apart.1 * apart.1, 4, "{way:?}");
    assert_eq!(
        search(&mut world, own_square, 0).0,
        0,
        "the start is close enough"
    );
    let (drawn, way) = search(&mut world, (6 * SQUARE + 100, 3 * SQUARE), 4 * SQUARE);
    assert_eq!(
        (drawn, way),
        (0, vec![(3, 3), (4, 3)]),
        "a way that never reaches the target"
    );
}

/// A tank of wheels 0 and engine 0 at the corner of square (3, 3) of a map with the height
/// `at(x, z)` at each point, owned by player 0, on wheels with `flags` that go an eighth of
/// a map point a step and an engine of power 4.
fn driving_world(flags: tt_formats::objects::WheelFlags, at: impl Fn(u8, u8) -> u8) -> (Pack, World) {
    driving_world_of(flags, at, &[[3 * ONE, 0, 3 * ONE]])
}

/// Orders tank 0 of `world` to square (`x`, `z`) and steps until it stands still again, at
/// most 200 steps. Gives the steps taken.
fn drive_to(world: &mut World, pack: &Pack, (x, z): (u16, u16)) -> usize {
    use crate::order::{Action, Order};

    let tank = ObjectNumber::new(0).unwrap();
    let order = Order {
        player: Player::new(0),
        object: tank.raw(),
        action: Action::MoveToPlace {
            x: x * 256,
            z: z * 256,
            distance: 0,
        },
    };
    assert!(world.give(order));
    let tables = pack.tables();
    world.step(&tables);
    world.step(&tables);
    let steps = (2..200).find(|_| {
        world.step(&tables);
        world.driver(tank).unwrap().flags == SETTLED
    });
    steps.expect("the tank arrives") + 1
}

#[test]
fn a_move_order_drives_a_tank_along_its_way_and_stops_it_at_the_target() {
    use tt_formats::objects::WheelFlags;

    let (pack, mut world) = driving_world(WheelFlags::GROUNDED, |_, _| 0);
    let tables = pack.tables();
    let steps = drive_to(&mut world, &pack, (6, 5));
    assert_eq!(steps, 24);
    let tank = &world.objects()[0];
    let [x, y, z] = tank.position().map(|value| value.0);
    assert_eq!([x, y, z], [387_517, 5_120, 322_169]);
    let apart = crate::drive::follow::distance(6 * ONE - x, 5 * ONE - z);
    assert!(apart <= ONE / 2, "within half a map point of the square's corner");
    assert_eq!(tank.velocity(), [Fixed::ZERO; 3]);
    assert_eq!(
        tank.turn().y,
        16_904,
        "three turns the short way and four the long way"
    );
    assert_eq!(tank.matrix().translation(), [x, y, z]);
    world.step(&tables);
    assert_eq!(world.objects()[0].position().map(|value| value.0), [x, y, z]);
}

#[test]
fn a_tank_gains_speed_by_its_thrust_and_turns_30_degrees_a_step() {
    use tt_formats::objects::WheelFlags;

    use crate::order::{Action, Order};

    let (pack, mut world) = driving_world(WheelFlags::GROUNDED, |_, _| 0);
    let tables = pack.tables();
    let order = Order {
        player: Player::new(0),
        object: 0,
        action: Action::MoveToPlace {
            x: 6 * 256,
            z: 3 * 256,
            distance: 0,
        },
    };
    assert!(world.give(order));
    for _ in 0..3 {
        world.step(&tables);
    }
    let tank = &world.objects()[0];
    assert_eq!(tank.turn().y, 341, "towards +x, a quarter turn away");
    let forward = tank.matrix().rows().map(|row| row[2]);
    assert_eq!(forward[0], pack.trig.sin(341).0, "placed with the new angle");
    assert_eq!(
        tank.velocity().map(|part| part.0),
        [1_279, 0, 2_218],
        "a gain of 2,560 along the heading it has just turned to"
    );
    assert_eq!(
        tank.position().map(|part| part.0),
        [3 * ONE + 1_279, 5_120, 3 * ONE + 2_218]
    );
    assert_eq!(tank.weight(), Fixed(3 * ONE), "record 980 and two parts");
    assert_eq!(
        world.driver(ObjectNumber::new(0).unwrap()).unwrap().thrust,
        178,
        "half the weight times the square of the limit's speed"
    );
}

#[test]
fn a_tank_on_wheels_that_hover_lifts_off_once_its_engines_start_and_drives_in_the_air() {
    use tt_formats::objects::{Part, WheelFlags, WheelNumber};

    use crate::order::{Action, Order};

    const FALL: i32 = -8_192;
    const HOVER: i32 = 49_152;
    let (pack, mut world) = driving_world(WheelFlags::empty(), |_, _| 0);
    let wheels = world.sim.objects[0].parts()[0].index();
    world.sim.objects[wheels].kind = Kind::Part(Part::Wheels(WheelNumber::new(14).unwrap()));
    let tables = pack.tables();
    let state = |world: &World| {
        let tank = &world.objects()[0];
        let places = [tank.position(), tank.velocity()];
        (places.map(|place| place.map(|part| part.0)), tank.is_aloft())
    };
    let parked = [[3 * ONE, 5_120, 3 * ONE], [0, FALL, 0]];
    world.step(&tables);
    assert_eq!(
        state(&world),
        ([parked[0], [0, -FALL / 2, 0]], true),
        "a new tank meets the ground, and the surface gives back half its fall, but bit 19 of \
         its flags, from its wheels, keeps it in the air"
    );
    let mut idle = Vec::new();
    for _ in 0..3 {
        world.step(&tables);
        idle.push(state(&world));
    }
    assert_eq!(
        idle,
        [([parked[0], [0, -FALL / 2, 0]], true); 3],
        "with its engines off it meets the ground each step and is given back half its fall"
    );

    let order = Order {
        player: Player::new(0),
        object: 0,
        action: Action::MoveToPlace {
            x: 6 * 256,
            z: 3 * 256,
            distance: 0,
        },
    };
    assert!(world.give(order));
    for _ in 0..3 {
        world.step(&tables);
    }
    assert_eq!(
        state(&world),
        (
            [
                [3 * ONE + 1_279, 5_120 + HOVER / 2, 3 * ONE + 2_218],
                [1_279, HOVER / 2, 2_218]
            ],
            true
        ),
        "half the gap upwards, and already in the air it rises by it on the same step"
    );
    world.step(&tables);
    assert_eq!(state(&world).0[0][1], 5_120 + HOVER / 2 + HOVER / 4);
    world.step(&tables);
    assert_eq!(state(&world).0[0][1], 5_120 + HOVER / 2 + HOVER / 4 + HOVER / 8);

    let mut leans = Vec::new();
    for _ in 0..35 {
        world.step(&tables);
        let turn = world.objects()[0].turn();
        leans.push((turn.x, turn.z));
    }
    assert_eq!(
        leans[..3],
        [(0, 11), (0, 11), (0, 22)],
        "the side drops half the way to 16 degrees a map point of x velocity, 2 or 3 here"
    );
    assert!(
        leans[3..].iter().all(|lean| *lean == (0, 22)),
        "and stays once the tank stops at its height, since a tank that does not move is not \
         rested again"
    );
    assert_eq!(
        state(&world),
        ([[376_672, 5_120 + HOVER - 1, 196_206], [0; 3]], true),
        "it arrives and stays three quarters of a map point up, a little short for its lean"
    );
    let driver = world.driver(ObjectNumber::new(0).unwrap()).unwrap();
    assert_eq!(driver.flags, SETTLED);
    assert!(
        driver.engines_started(),
        "the drive's end leaves the engines of wheels of class 5 running"
    );
}

#[test]
fn a_tank_climbing_is_pulled_back_and_takes_the_height_of_the_ground() {
    use tt_formats::objects::WheelFlags;

    let (pack, mut world) = driving_world(WheelFlags::GROUNDED, |x, _| x);
    drive_to(&mut world, &pack, (6, 3));
    let tank = &world.objects()[0];
    let [x, y, z] = tank.position().map(|value| value.0);
    let apart = crate::drive::follow::distance(6 * ONE - x, 3 * ONE - z);
    assert!(apart <= ONE / 2);
    let level = 12_612;
    assert!(
        (5 * level..6 * level).contains(&(y - 5_120)),
        "between the heights of the points either side"
    );
    assert_eq!((tank.turn().x, tank.turn().z), (0, 122), "leant to the slope");
}
