use tt_formats::objects::WheelFlags;

use super::pull::LOOSE;
use super::*;
use crate::animation;
use crate::drive::DriveFlags;
use crate::object::{GateHolder, PartBits};
use crate::sound::Sample;

const WHEELS: u8 = 0;
const ENGINE: u8 = 1;
const WEAPON: u8 = 2;

/// Loose parts over flat ground, each of a kind at a place, with the era `era_of` gives
/// each kind. Weapons are weapon 1 and every other part is number 0. One step has been
/// taken, so a part left above the ground is in the air.
fn loose(parts: &[(u8, [i32; 3])], era_of: fn(u8) -> u8) -> (Pack, World) {
    let pack = Pack {
        eras: Eras::parse(&eras_item(|kind, _| era_of(kind))).unwrap(),
        ..tanks::tank_pack()
    };
    let records: Vec<Vec<u8>> = parts
        .iter()
        .map(|&(kind, place)| loose_part(LOOSE, place, [0; 3], kind, u8::from(kind == WEAPON)))
        .collect();
    let records: Vec<&[u8]> = records.iter().map(Vec::as_slice).collect();
    let mut world = world_of(
        map(|_, _| 2),
        &[(Array::LooseParts, &records)],
        &[player(0)],
        &pack,
    )
    .unwrap();
    world.step(&pack.tables());
    (pack, world)
}

fn part_of(world: &World, index: usize) -> Part {
    let Kind::Part(part) = world.objects()[index].kind() else {
        panic!("object {index} is a part");
    };
    part
}

/// The velocity one step of the part at `index` leaves it, from rest.
fn steered(world: &mut World, pack: &Pack, index: usize) -> [i32; 3] {
    world.sim.objects[index].velocity = [Fixed::ZERO; 3];
    world.step_part(index, part_of(world, index), &pack.tables());
    world.objects()[index].velocity().map(|part| part.0)
}

/// Half the way from the bottom of the part at `index` to the top of the one at `target`.
fn half_way(world: &World, index: usize, target: usize) -> [i32; 3] {
    let (part, target) = (&world.objects()[index], &world.objects()[target]);
    let [x, y, z] = part.matrix().translation();
    let [target_x, target_y, target_z] = target.matrix().translation();
    let top = target_y + target.bounds().highest[1].0;
    let bottom = y + part.bounds().lowest[1].0;
    [(target_x - x) / 2, (top - bottom) / 2, (target_z - z) / 2]
}

const AT: [i32; 3] = [4 * ONE, REST, 4 * ONE];

fn over(x: i32, z: i32) -> [i32; 3] {
    [AT[0] + x, REST + 2 * ONE, AT[2] + z]
}

#[test]
fn a_loose_engine_in_the_air_steers_onto_wheels_of_its_era() {
    let (pack, mut world) = loose(&[(WHEELS, AT), (ENGINE, over(ONE, ONE / 2))], |_| 0);
    assert!(world.objects()[1].is_aloft());
    let half = half_way(&world, 1, 0);
    assert!(half[0] < 0 && half[1] < 0 && half[2] < 0);
    assert_eq!(
        steered(&mut world, &pack, 1),
        half,
        "half the way to the top of the wheels"
    );
    assert_eq!(steered(&mut world, &pack, 0), [0; 3], "wheels steer onto nothing");

    world.sim.objects[1].marks.bits.insert(PartBits::NO_STEER);
    assert_eq!(
        steered(&mut world, &pack, 1),
        [0; 3],
        "bit 3 of byte 62 keeps it from steering"
    );
    world.sim.objects[1].marks.bits.remove(PartBits::NO_STEER);
    world.sim.objects[1].aloft = false;
    assert_eq!(steered(&mut world, &pack, 1), [0; 3], "and so does the ground");

    let (pack, mut world) = loose(&[(WHEELS, AT), (ENGINE, over(ONE, ONE / 2))], |kind| kind);
    assert_eq!(steered(&mut world, &pack, 1), [0; 3], "wheels of another era");

    let below = [AT[0] + ONE, REST + ONE / 8, AT[2] + 2 * ONE];
    let (pack, mut world) = loose(&[(WHEELS, AT), (ENGINE, below)], |_| 0);
    world.sim.objects[1].aloft = true;
    assert_eq!(
        steered(&mut world, &pack, 1),
        [0; 3],
        "the top of the wheels is above its bottom"
    );
}

#[test]
fn a_target_is_in_reach_within_3_points_one_way_across_and_2_the_other() {
    let far = 26 * ONE / 16;
    let (pack, mut world) = loose(&[(WHEELS, AT), (ENGINE, over(-far, -far))], |_| 0);
    assert_eq!(
        steered(&mut world, &pack, 1),
        half_way(&world, 1, 0),
        "2.3 map points off, towards +x and +z"
    );
    let (pack, mut world) = loose(&[(WHEELS, AT), (ENGINE, over(far, far))], |_| 0);
    assert_eq!(
        steered(&mut world, &pack, 1),
        half_way(&world, 1, 0),
        "and towards −x and −z"
    );
    let (pack, mut world) = loose(&[(WHEELS, AT), (ENGINE, over(-far, far))], |_| 0);
    assert_eq!(steered(&mut world, &pack, 1), [0; 3], "but not towards +x and −z");

    let nearer = over(ONE / 2, -ONE / 2);
    let places = [
        (WHEELS, AT),
        (ENGINE, nearer),
        (WHEELS, [AT[0] + 2 * ONE, REST, AT[2]]),
    ];
    let (pack, mut world) = loose(&places, |_| 0);
    assert_eq!(
        steered(&mut world, &pack, 1),
        half_way(&world, 1, 0),
        "of two it takes the nearer"
    );
}

#[test]
fn a_part_that_came_off_a_tank_waits_out_its_count_before_it_steers() {
    let (pack, mut world) = loose(&[(WHEELS, AT), (ENGINE, over(ONE, ONE / 2))], |_| 0);
    let marks = |world: &World| {
        let marks = world.objects()[1].part_marks();
        (marks.bits.contains(PartBits::STEER_WAIT), marks.steer_wait)
    };
    world.sim.objects[1].marks.bits.insert(PartBits::STEER_WAIT);
    world.sim.objects[1].marks.steer_wait = 2;
    assert_eq!(steered(&mut world, &pack, 1), [0; 3]);
    assert_eq!(marks(&world), (true, 1));
    assert_eq!(steered(&mut world, &pack, 1), [0; 3]);
    assert_eq!(marks(&world), (false, 0), "the bit goes with the count");
    assert_eq!(steered(&mut world, &pack, 1), half_way(&world, 1, 0));

    world.sim.objects[1].marks.bits.insert(PartBits::STEER_WAIT);
    assert_eq!(
        steered(&mut world, &pack, 1),
        half_way(&world, 1, 0),
        "the bit with a count of 0 does not hold it"
    );
    world.sim.objects[1].marks.steer_wait = 255;
    assert_eq!(steered(&mut world, &pack, 1), [0; 3]);
    assert_eq!(marks(&world), (true, 255), "a count of 255 never drops");
}

#[test]
fn what_a_loose_part_can_stack_on_goes_by_its_kind_and_the_targets() {
    let pack = tanks::tank_pack();
    let parts = [
        tanks::tank_part(0, 0),
        tanks::tank_part(1, 0),
        tanks::tank_part(2, 1),
    ];
    let parts: Vec<&[u8]> = parts.iter().map(Vec::as_slice).collect();
    let tanks = [
        tanks::tank([2 * ONE, REST, 2 * ONE], [0; 3], 2),
        tanks::tank([5 * ONE, REST, 5 * ONE], [0; 3], 1),
    ];
    let tanks: Vec<&[u8]> = tanks.iter().map(Vec::as_slice).collect();
    let loose: Vec<Vec<u8>> = [WHEELS, ENGINE, WEAPON, 3]
        .iter()
        .map(|&kind| {
            loose_part(
                LOOSE,
                [ONE, REST, 6 * ONE],
                [0; 3],
                kind,
                u8::from(kind == WEAPON),
            )
        })
        .collect();
    let loose: Vec<&[u8]> = loose.iter().map(Vec::as_slice).collect();
    let world = world_of(
        map(|_, _| 2),
        &[
            (Array::LooseParts, &loose),
            (Array::Tanks, &tanks),
            (Array::TankParts, &parts),
        ],
        &[player(0)],
        &pack,
    )
    .unwrap();
    let [wheels, engine, weapon, radar] = [0, 1, 2, 3];
    let (engine_tank, engine_top, weapon_tank, weapon_top) = (4, 6, 7, 8);
    assert_eq!(world.objects()[engine_tank].parts().len(), 2);
    assert_eq!(world.objects()[weapon_tank].parts().len(), 1);
    let onto = |part: usize, other: usize| world.stacks_on(part_of(&world, part), other, &pack.tables());

    assert_eq!(
        onto(engine, engine_tank),
        Some(engine_top),
        "an engine on a tank's top engine"
    );
    assert_eq!(onto(weapon, engine_tank), Some(engine_top));
    assert_eq!(onto(radar, engine_tank), Some(engine_top));
    assert_eq!(onto(wheels, engine_tank), None);
    assert_eq!(onto(engine, weapon_tank), None, "the top part is a weapon");
    assert_eq!(onto(weapon, weapon_tank), Some(weapon_top));
    assert_eq!(onto(radar, weapon_tank), Some(weapon_top));

    assert_eq!(
        onto(engine, wheels),
        Some(wheels),
        "a loose engine on loose wheels"
    );
    assert_eq!(onto(weapon, engine), Some(engine));
    assert_eq!(onto(weapon, wheels), None);
    assert_eq!(onto(radar, engine), None, "a dish goes on a tank alone");
    assert_eq!(onto(engine, engine), None);
    assert_eq!(
        onto(engine, engine_top),
        None,
        "a part of a tank is reached through its tank"
    );
}

#[test]
fn a_part_that_runs_out_blinks_under_200_and_is_destroyed_at_0() {
    let (pack, mut world) = loose(&[(WHEELS, AT)], |_| 0);
    let run = |world: &mut World, steps_left: u16| {
        let marks = &mut world.sim.objects[0].marks;
        marks.bits.insert(PartBits::RUNS_OUT);
        marks.steps_left = steps_left;
        world.step_part(0, part_of(world, 0), &pack.tables());
        let object = &world.objects()[0];
        (object.part_marks().steps_left, object.is_hidden())
    };
    assert_eq!(run(&mut world, 201), (200, false));
    assert_eq!(run(&mut world, 200), (199, false), "bit 1 of 199 is set");
    assert_eq!(run(&mut world, 199), (198, false));
    assert_eq!(run(&mut world, 198), (197, true));
    assert_eq!(run(&mut world, 197), (196, true));
    assert_eq!(run(&mut world, 196), (195, false));
    assert_eq!(run(&mut world, 101), (100, true), "100 still goes by bit 1");
    assert_eq!(run(&mut world, 100), (99, false), "and 99 by bit 0");
    assert_eq!(run(&mut world, 99), (98, true));
    assert_eq!(run(&mut world, 1), (0, true));
    assert!(!world.objects()[0].flags().contains(Flags::DESTROYED));
    assert_eq!(run(&mut world, 0).0, 0);
    assert!(world.objects()[0].flags().contains(Flags::DESTROYED));
}

#[test]
fn a_part_on_a_tank_with_an_owner_does_not_run_out() {
    let (pack, mut world) =
        tanks::driving_world_of(WheelFlags::GROUNDED, |_, _| 2, &[[3 * ONE, REST, 3 * ONE]]);
    let marks = &mut world.sim.objects[1].marks;
    marks.bits.insert(PartBits::RUNS_OUT);
    marks.steps_left = 3;
    world.sim.objects[1].hidden = true;
    world.step(&pack.tables());
    let wheels = &world.objects()[1];
    assert_eq!(
        (wheels.part_marks().steps_left, wheels.is_hidden()),
        (3, false),
        "shown, and kept"
    );

    world.sim.objects[0].owner = Some(Player::new(255));
    world.step(&pack.tables());
    assert_eq!(
        world.objects()[1].part_marks().steps_left,
        2,
        "nobody's tank does not keep it"
    );
}

#[test]
fn a_tank_that_waits_does_no_driving() {
    use crate::order::{Action, Order};

    let (pack, mut world) = tanks::driving_world_of(WheelFlags::GROUNDED, |_, _| 0, &[[3 * ONE, 0, 3 * ONE]]);
    world.step(&pack.tables());
    world.stun(0, 6);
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
    world.step(&pack.tables());
    for _ in 0..6 {
        world.step(&pack.tables());
        let flags = world.driver_at(0).unwrap().flags;
        assert!(
            flags.contains(DriveFlags::MOVE_ASKED),
            "the order waits with the tank"
        );
    }
    assert!(
        !world.driver_at(0).unwrap().flags.contains(DriveFlags::WAITING),
        "the step that finds the wait at 0 ends it after the test of whether the tank acts"
    );
    world.step(&pack.tables());
    let flags = world.driver_at(0).unwrap().flags;
    assert!(!flags.contains(DriveFlags::MOVE_ASKED) && flags.contains(DriveFlags::MOVING));

    let order = Order {
        action: Action::MoveToPlace {
            x: 3 * 256,
            z: 6 * 256,
            distance: 0,
        },
        ..order
    };
    assert!(world.give(order));
    world.stun(0, 3);
    world.step(&pack.tables());
    world.step(&pack.tables());
    let driver = world.driver_at(0).unwrap();
    assert!(
        driver
            .flags
            .contains(DriveFlags::MOVE_ASKED | DriveFlags::WAITING)
    );
    driver.wait = 0;
    world.step(&pack.tables());
    let flags = world.driver_at(0).unwrap().flags;
    assert!(
        flags.contains(DriveFlags::MOVE_ASKED) && !flags.contains(DriveFlags::WAITING),
        "a wait of 0 set between steps still costs the tank a step"
    );
    world.step(&pack.tables());
    assert!(!world.driver_at(0).unwrap().flags.contains(DriveFlags::MOVE_ASKED));
}

#[test]
fn a_tank_with_no_owner_and_one_that_is_beaming_in_do_no_driving() {
    use crate::order::{Action, Order};

    for unowned in [true, false] {
        let (pack, mut world) =
            tanks::driving_world_of(WheelFlags::GROUNDED, |_, _| 0, &[[3 * ONE, 0, 3 * ONE]]);
        world.step(&pack.tables());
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
        if unowned {
            world.sim.objects[0].owner = None;
        } else {
            world.beam_in(ObjectNumber::new(0).unwrap());
        }
        for _ in 0..6 {
            world.step(&pack.tables());
        }
        let flags = world.driver_at(0).unwrap().flags;
        assert!(flags.contains(DriveFlags::MOVE_ASKED) && !flags.contains(DriveFlags::MOVING));
    }
}

#[test]
fn a_gates_holder_moves_what_touches_it_along_when_bit_3_of_its_record_is_set() {
    let (pack, mut world) = loose(&[(WHEELS, AT)], |_| 0);
    let tables = pack.tables();
    let pose = Pose {
        position: [AT[0], REST, AT[2] + ONE].map(Fixed),
        turn: world.objects()[0].pose.turn,
    };
    let holder = |pushes: bool, angle: i16| {
        let mut gate = GateHolder::new(0, angle);
        gate.bits.set(crate::object::GateBits::CLOSING, pushes);
        Kind::GateHolder(gate)
    };
    world
        .add(Object::new(holder(false, 0), pose), tables.trig)
        .unwrap();
    let place = |world: &World| world.objects()[0].position().map(|part| part.0);
    let stood = place(&world);

    world.hand_on([(0, 0), (1, 1)], &tables);
    assert_eq!(place(&world), stood, "the bounce alone");
    assert!(world.objects()[0].is_aloft());

    world.sim.objects[1].kind = holder(true, 0);
    world.hand_on([(0, 0), (1, 1)], &tables);
    assert_eq!(place(&world), [stood[0], stood[1], stood[2] - 19_660]);

    world.sim.objects[1].kind = holder(true, 1_024);
    world.hand_on([(1, 1), (0, 0)], &tables);
    let moved = place(&world);
    assert_eq!(
        [moved[0] - stood[0], moved[2] - stood[2]],
        [-19_660, -19_660],
        "turned a quarter about y, whichever of the two moved"
    );
}

#[test]
fn wheels_turn_only_while_their_tank_moves() {
    use crate::order::{Action, Order};

    let (pack, mut world) = tanks::driving_world_of(WheelFlags::GROUNDED, |_, _| 0, &[[3 * ONE, 0, 3 * ONE]]);
    let wheels = world.objects()[0].parts()[0].index();
    let shown = |world: &World| world.objects()[wheels].model().map(TypeNumber::get);
    assert_eq!(
        world.objects()[wheels].animation.number(),
        animation::wheels(0),
        "wheels 0 start animation 5"
    );
    for _ in 0..4 {
        world.step(&pack.tables());
        assert_eq!(shown(&world), Some(0), "a tank at rest holds the first frame");
    }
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
    let mut seen = Vec::new();
    for _ in 0..40 {
        world.step(&pack.tables());
        seen.push(shown(&world));
    }
    assert!(seen.contains(&Some(1)), "the two frames take turns once it moves");
    assert!(seen.windows(2).any(|pair| pair == [Some(1), Some(0)]));
}

/// A tank of wheels, engine 0 of `power`, `weapons` weapons of a load of 2 and a radar
/// dish of player 0, with the engines' powers given. Gives the world and the dish's index.
fn tank_with_dish(power: u8, weapons: usize) -> (Pack, World, usize) {
    use tt_formats::objects::Engine;
    const LOAD: u8 = 2;
    let mut item = weapon_item(|_| USUAL_WEAPON);
    for record in item.chunks_mut(24) {
        record[20] = LOAD;
    }
    let pack = Pack {
        weapons: WeaponTable::parse(&item).unwrap(),
        ..tanks::tank_pack()
    };
    let mut records = vec![tanks::tank_part(WHEELS, 0), tanks::tank_part(ENGINE, 0)];
    records.extend((0..weapons).map(|_| tanks::tank_part(WEAPON, 1)));
    records.push(tanks::tank_part(3, 0));
    let count = u8::try_from(records.len()).unwrap();
    let records: Vec<&[u8]> = records.iter().map(Vec::as_slice).collect();
    let tank = tanks::tank([3 * ONE, REST, 3 * ONE], [0; 3], count);
    let mut world = world_of(
        map(|_, _| 2),
        &[(Array::Tanks, &[&tank]), (Array::TankParts, &records)],
        &[player(0)],
        &pack,
    )
    .unwrap();
    let engine = Engine {
        power,
        exhaust_points: Vec::new(),
    };
    world.open_ground(&[tanks::wheels(WheelFlags::empty(), ONE); 25], &[engine]);
    let dish = world.objects()[0].parts().last().unwrap().index();
    (pack, world, dish)
}

#[test]
fn a_dish_spins_by_the_power_its_tank_has_to_spare() {
    for (power, weapons, speed) in [
        (1, 1, 0),
        (2, 1, 56),
        (5, 1, 56),
        (6, 1, 375),
        (4, 0, 375),
        (3, 2, 0),
    ] {
        let (pack, mut world, dish) = tank_with_dish(power, weapons);
        assert_eq!(world.objects()[dish].part_marks().dish_speed, speed);
        let before = world.objects()[dish].turn().y;
        for _ in 0..3 {
            world.step(&pack.tables());
        }
        assert_eq!(
            world.objects()[dish].turn().y,
            before.wrapping_add(3 * speed),
            "power {power} and {weapons} weapons of load 2"
        );
    }
}

#[test]
fn a_tank_loaded_past_its_power_throws_off_its_top_part_each_step_until_it_is_not() {
    let (pack, mut world, dish) = tank_with_dish(1, 1);
    let tank = 0;
    let weapon = world.objects()[tank].parts()[2].index();
    let before = world.sim.random.clone();
    let place = world.objects()[dish].matrix().translation();
    world.local.sounds.clear();
    world.throw_off_overload(tank, &pack.trig);
    assert_eq!(world.objects()[dish].parent(), None, "the top part comes off");
    assert_eq!(world.objects()[tank].parts().len(), 3);
    let mut random = before;
    let angle = (random.draw() & 4_095).cast_signed();
    let (x, z) = turned_about_y((0, 26_214), angle, &pack.trig);
    assert_eq!(
        world.objects()[dish].velocity().map(|part| part.0),
        [x, 26_214, z]
    );
    let marks = world.objects()[dish].part_marks();
    assert!(marks.bits.contains(PartBits::STEER_WAIT));
    assert_eq!(marks.steer_wait, 12);
    let thrown = world.objects()[dish].matrix().translation();
    assert_eq!(thrown[1], place[1] + 13_107, "raised from where it stood");
    let boing: Vec<_> = world
        .sounds()
        .iter()
        .filter(|sound| sound.sample == Sample::BOINGS)
        .map(|sound| sound.at)
        .collect();
    assert_eq!(boing, [(Fixed(thrown[0]), Fixed(thrown[2]))]);

    world.throw_off_overload(tank, &pack.trig);
    assert_eq!(world.objects()[weapon].parent(), None, "then the weapon");
    world.throw_off_overload(tank, &pack.trig);
    assert_eq!(
        world.objects()[tank].parts().len(),
        2,
        "with power to spare it keeps the rest"
    );
}

#[test]
fn a_tank_loaded_past_its_power_does_not_act() {
    let (pack, mut world, _) = tank_with_dish(4, 1);
    let tank = ObjectNumber::new(0).unwrap();
    assert!(world.tank_acts(tank));
    world.sim.driving.engine_powers = vec![1];
    assert!(!world.tank_acts(tank), "a load of 2 on a power of 1");
    let _ = pack;
}
