//! Flies the crane of level 0 of a player's own image of the retail CD over a loose part,
//! lifts the part with the magnet, carries it and lets it go, on the ground and on loose
//! wheels. The tests are ignored unless asked for, and take the image from
//! `OPENTANK_IMAGE`, the path of an `.mds` descriptor or a `.cue` sheet:
//!
//! ```sh
//! OPENTANK_IMAGE=/path/to/TANKTICS.mds cargo test -p tt-world -- --ignored
//! ```
//!
//! Only hashes of where the part went are pinned; no game data lives here.

mod common;

use tt_disc::testutil::real;
use tt_formats::{Fixed, StableHash as _};
use tt_map::Map;
use tt_random::Random;
use tt_world::local::input::Buttons;
use tt_world::magnet::Button;
use tt_world::order::{Action, Order};
use tt_world::{Kind, LOCAL_PLAYER, Object, ObjectNumber, Setting, Side, Tables, World};

/// The world positions of the loose part nearest the crane of level 0 after each step from
/// the one that turns the magnet on over it: the lift, the flight that ends with the part
/// hung from the carrier, the flight with it, and its fall to rest once the magnet is off.
const PATH_OF_A_CARRIED_PART: &str = "65c8113d618b9a133df2cdeeddd8ca529cc6504291e96737aea52ccaa28e47bd";

/// The world positions of that part, an engine, after each step from the one that turns the
/// magnet off over the nearest loose wheels of its era: its fall onto the wheels, and the
/// tank the two make coming to rest, and the engine settling back on the wheels.
const PATH_OF_A_STACKED_ENGINE: &str = "e79cc8c7c5ed79811516627475c03959c65d575b66cb1cebd2bb19ceafa00aa8";

/// What one unit of a move order's value moves the crane in a step.
const UNIT: i32 = 2_048;

/// The value of a move order that flies the crane a map point a step.
const POINT_A_STEP: i16 = 32;

/// Builds the world of level 0 with its ground open to tanks and hands it to `run` with
/// the tables it steps by.
fn with_level_0(run: impl FnOnce(World, &Tables<'_>)) {
    let read = common::tables();
    let tables = read.tables();
    let level = real::levels().swap_remove(0);
    let map = Map::load(&level.terrain, &mut Random::new(Random::LEVEL_SEED)).expect("a map");
    let mut world = World::new(
        map,
        &level.water,
        &level.objects,
        &level.players,
        &tables,
        Setting::Tough,
    )
    .expect("level 0 builds");
    world.open_ground(read.wheels.records(), read.engines.records());
    run(world, &tables);
}

/// The crane of the player at the keyboard, the magnet's switch and the part it is after.
struct Flight<'a> {
    world: World,
    tables: &'a Tables<'a>,
    button: Button,
    part: ObjectNumber,
    path: Vec<[i32; 3]>,
}

impl Flight<'_> {
    fn of(&self, kind: Kind) -> (ObjectNumber, &Object) {
        self.world
            .numbered()
            .find(|(_, object)| object.kind() == kind && object.owner() == Some(LOCAL_PLAYER))
            .expect("the crane's object")
    }

    fn part(&self) -> &Object {
        self.world.objects().get(self.part.index()).expect("the part")
    }

    /// One step, with a move order of `first` along x when it is not 0 and the switch key
    /// down when `key` says so.
    fn step(&mut self, first: i16, key: bool) {
        if first != 0 {
            let (flyer, _) = self.of(Kind::Flyer);
            self.world.give(Order {
                player: LOCAL_PLAYER,
                object: flyer.raw(),
                action: Action::MoveCrane { first, second: 0 },
            });
        }
        let buttons = if key { Buttons::MAGNET } else { Buttons::empty() };
        self.world.switch_magnet(&mut self.button, buttons);
        self.world.step(self.tables);
        self.path.push(self.part().matrix().translation());
    }

    /// Flies the crane until its flyer is within a 32nd of a map point of `x` and `z`, and
    /// says whether it got there in 200 orders.
    fn fly_over(&mut self, [x, z]: [i32; 2]) -> bool {
        const FASTEST: i32 = 64;
        (0..200).any(|_| {
            let (flyer, object) = self.of(Kind::Flyer);
            let [at_x, _, at_z] = object.position();
            let [first, second] = [x - at_x.0, z - at_z.0].map(|off| (off / UNIT).clamp(-FASTEST, FASTEST));
            if [first, second] == [0, 0] {
                return true;
            }
            let [first, second] = [first, second].map(|value| i16::try_from(value).expect("a small number"));
            self.world.give(Order {
                player: LOCAL_PLAYER,
                object: flyer.raw(),
                action: Action::MoveCrane { first, second },
            });
            self.world.step(self.tables);
            self.world.step(self.tables);
            false
        })
    }
}

/// The loose part nearest the flyer of the crane that any magnet takes, and where it lies.
fn nearest_loose_part(world: &World) -> (ObjectNumber, [Fixed; 3]) {
    let [x, _, z] = world.flyer(LOCAL_PLAYER).expect("a crane").position();
    let loose = |object: &Object| {
        matches!(object.kind(), Kind::Part(_)) && object.parent().is_none() && object.side() == Side::Anyone
    };
    let off = |at: [Fixed; 3]| {
        let [dx, dz] = [at[0].0 - x.0, at[2].0 - z.0].map(i64::from);
        dx * dx + dz * dz
    };
    world
        .numbered()
        .filter(|(_, object)| loose(object))
        .map(|(number, object)| (number, object.position()))
        .min_by_key(|(_, at)| off(*at))
        .expect("a loose part")
}

/// The magnet lifts the part to just under itself, where the pull and gravity leave it too
/// slow to move. The magnet's material animation then draws the point it pulls to in and
/// out, and the part after it, until the part touches the magnet and is caught.
fn lift(flight: &mut Flight<'_>, start: [Fixed; 3]) {
    flight.step(0, true);
    let caught = (0..20).any(|step| {
        let [_, y, _] = flight.part().position();
        flight.step(0, true);
        if flight.world.held(LOCAL_PLAYER).is_some() {
            return true;
        }
        let lifted = flight.part();
        assert_eq!(flight.world.magnet_target(LOCAL_PLAYER), Some(flight.part));
        assert!(lifted.is_aloft());
        assert!(lifted.position()[1] >= y, "step {step}: it never falls back");
        false
    });
    assert!(caught, "the part is caught under a crane that stands still");
    let [_, y, _] = flight.part().matrix().translation();
    assert!(y - start[1].0 > 4 * Fixed::ONE.0);
}

/// Once caught the part hangs under the carrier and moves with it.
fn carry(flight: &mut Flight<'_>) {
    assert_eq!(flight.world.held(LOCAL_PLAYER), Some(flight.part));
    let (carrier, _) = flight.of(Kind::Carrier);
    assert_eq!(flight.part().parent(), Some(carrier));

    let (_, magnet) = flight.of(Kind::Magnet);
    let hung = magnet.model_bounds().lowest[1].0 - flight.part().model_bounds().highest[1].0;
    let from = flight.part().matrix().translation();
    for step in 0..20 {
        flight.step(if step % 2 == 0 { POINT_A_STEP } else { 0 }, true);
        let (_, carrier) = flight.of(Kind::Carrier);
        let [x, y, z] = carrier.matrix().translation();
        assert_eq!(flight.part().matrix().translation(), [x, y + hung, z]);
        assert_eq!(flight.part().velocity(), [Fixed::ZERO; 3]);
    }
    let to = flight.part().matrix().translation();
    assert!(to[0] - from[0] > 9 * Fixed::ONE.0, "it has flown with the crane");
}

/// Switching off lets the part go, and it falls to rest on the ground under the crane.
fn drop_it(flight: &mut Flight<'_>) {
    let hung = flight.part().matrix().translation();
    flight.step(0, false);
    flight.step(0, true);
    flight.step(0, true);
    assert_eq!(flight.world.held(LOCAL_PLAYER), None);
    assert_eq!(flight.world.magnet_target(LOCAL_PLAYER), None);
    assert_eq!(flight.part().parent(), None);
    let landed = (0..300).any(|_| {
        flight.step(0, true);
        let dropped = flight.part();
        !dropped.is_aloft() && dropped.velocity() == [Fixed::ZERO; 3]
    });
    assert!(landed, "it falls and comes to rest");
    let dropped = flight.part();
    let [x, y, z] = dropped.position();
    let ground = flight.world.map().ground_at(x, z).height;
    assert_eq!(y.0 + dropped.bounds().lowest[1].0, ground.0, "on the ground");
    assert!(hung[1] - y.0 > 4 * Fixed::ONE.0);
    let across = [x.0 - hung[0], z.0 - hung[2]].map(i32::abs);
    assert!(across < [Fixed::ONE.0; 2], "under where it hung: {across:?}");
}

#[test]
#[ignore = "needs OPENTANK_IMAGE"]
fn the_magnet_of_level_0_lifts_a_loose_part_carries_it_and_lets_it_go() {
    with_level_0(|mut world, tables| {
        for _ in 0..3 {
            world.step(tables);
        }
        let (part, start) = nearest_loose_part(&world);
        let mut flight = Flight {
            world,
            tables,
            button: Button::default(),
            part,
            path: Vec::new(),
        };
        assert!(flight.fly_over([start[0].0, start[2].0]));
        assert_eq!(
            flight.part().position(),
            start,
            "untouched while the magnet is off"
        );
        flight.path.clear();
        lift(&mut flight, start);
        carry(&mut flight);
        drop_it(&mut flight);
        assert_eq!(flight.path.stable_hash_hex(), PATH_OF_A_CARRIED_PART);
    });
}

/// The loose wheels of the era of `engine` that lie nearest it.
fn wheels_for(world: &World, tables: &Tables<'_>, engine: ObjectNumber) -> ObjectNumber {
    use tt_formats::objects::Part;

    let era = |object: &Object| match object.kind() {
        Kind::Part(part) => tables.eras.set_of(part),
        _ => None,
    };
    let engine = &world.objects()[engine.index()];
    assert!(
        matches!(engine.kind(), Kind::Part(Part::Engine(_))),
        "the part the crane lifts is an engine"
    );
    let off = |object: &Object| {
        let (a, b) = (engine.position(), object.position());
        let [dx, dz] = [a[0].0 - b[0].0, a[2].0 - b[2].0].map(i64::from);
        dx * dx + dz * dz
    };
    world
        .numbered()
        .filter(|(_, object)| {
            let loose = object.parent().is_none() && object.side() == Side::Anyone;
            loose && matches!(object.kind(), Kind::Part(Part::Wheels(_))) && era(object) == era(engine)
        })
        .min_by_key(|(_, object)| off(object))
        .map(|(number, _)| number)
        .expect("loose wheels of the engine's era")
}

#[test]
#[ignore = "needs OPENTANK_IMAGE"]
fn an_engine_of_level_0_dropped_on_wheels_with_the_crane_makes_a_tank() {
    with_level_0(|mut world, tables| {
        for _ in 0..3 {
            world.step(tables);
        }
        let (engine, start) = nearest_loose_part(&world);
        let wheels = wheels_for(&world, tables, engine);
        let tanks = |world: &World| {
            let objects = world.objects().iter();
            objects
                .filter(|object| object.kind() == Kind::Tank && !object.is_gone())
                .count()
        };
        let made = tanks(&world);
        let mut flight = Flight {
            world,
            tables,
            button: Button::default(),
            part: engine,
            path: Vec::new(),
        };
        assert!(flight.fly_over([start[0].0, start[2].0]));
        lift(&mut flight, start);
        carry(&mut flight);
        let on = flight.world.objects()[wheels.index()].matrix().translation();
        assert!(
            flight.fly_over([on[0], on[2]]),
            "over where the wheels came to rest"
        );
        assert_eq!(flight.world.held(LOCAL_PLAYER), Some(engine));

        flight.path.clear();
        flight.step(0, false);
        flight.step(0, true);
        let mut lay = on;
        let stacked = (0..40).any(|_| {
            lay = flight.world.objects()[wheels.index()].matrix().translation();
            flight.step(0, true);
            tanks(&flight.world) > made
        });
        assert!(stacked, "the engine falls on the wheels");
        assert_eq!(tanks(&flight.world), made + 1);
        let (tank, object) = flight
            .world
            .numbered()
            .find(|(_, object)| object.kind() == Kind::Tank && object.parts() == [wheels, engine])
            .expect("the tank");
        assert_eq!(object.owner(), None);
        let [vx, _, vz] = object.velocity().map(|part| part.0);
        assert_eq!(
            object.matrix().translation(),
            [lay[0] + vx, lay[1], lay[2] + vz],
            "where the wheels lay, moved on the same step by the velocity the tank takes from the \
             engine falling onto them"
        );
        let [under, over] = [wheels, engine].map(|part| &flight.world.objects()[part.index()]);
        assert_eq!([under.parent(), over.parent()], [Some(tank); 2]);
        assert_eq!(under.position(), [Fixed::ZERO; 3]);
        let up = under.model_bounds().highest[1].0 - over.model_bounds().lowest[1].0;
        let [x, y, z] = over.position().map(|part| part.0);
        assert!(
            x == 0 && z == 0 && y > up,
            "the 32,768 a step the engine gains going on lifts it off the wheels in the same step"
        );
        assert_eq!(flight.world.magnet_target(LOCAL_PLAYER), None);

        let rests = (0..300).any(|_| {
            flight.step(0, true);
            let tank = &flight.world.objects()[tank.index()];
            !tank.is_aloft() && tank.velocity() == [Fixed::ZERO; 3]
        });
        assert!(rests, "the tank comes to rest");
        assert_eq!(tanks(&flight.world), made + 1);
        let settled = (0..40).any(|_| {
            flight.step(0, true);
            flight.world.objects()[engine.index()]
                .position()
                .map(|part| part.0)
                == [0, up, 0]
        });
        assert!(settled, "the engine settles back on the wheels");
        assert_eq!(flight.path.stable_hash_hex(), PATH_OF_A_STACKED_ENGINE);
    });
}
