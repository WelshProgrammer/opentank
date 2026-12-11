use super::pull::{switch, tanks_under_a_magnet};
use super::*;
use crate::drive::{DriveFlags, TankNumber};
use crate::effect::{Effect, EffectFlags, Model, Sort};
use crate::local::speech::Message;
use crate::object::Side;

const TANK: usize = 0;
const WHEELS: usize = 1;
const ENGINE: usize = 2;
const WEAPON: usize = 3;
const RADAR: usize = 4;

/// A tank of wheels, an engine, a weapon and player 0's radar, at rest on flat ground.
fn tank_at_rest() -> (Pack, World) {
    let pack = tanks::tank_pack();
    let parts = [(0, 0), (1, 0), (2, 1), (3, 0)].map(|(kind, number)| tanks::tank_part(kind, number));
    let parts: Vec<&[u8]> = parts.iter().map(Vec::as_slice).collect();
    let tank = tanks::tank([3 * ONE, REST, 4 * ONE], [0; 3], 4);
    let mut world = world_of(
        map(|_, _| 2),
        &[(Array::Tanks, &[&tank]), (Array::TankParts, &parts)],
        &[player(0)],
        &pack,
    )
    .unwrap();
    still_stacks(&mut world);
    for _ in 0..3 {
        world.step(&pack.tables());
    }
    assert!(!world.objects()[TANK].is_aloft());
    (pack, world)
}

fn world_place(world: &World, index: usize) -> [i32; 3] {
    world.objects()[index].matrix().translation()
}

#[test]
fn the_top_part_leaves_its_tank_where_it_stood() {
    let (pack, mut world) = tank_at_rest();
    let stood = world_place(&world, RADAR);
    let weight = world.objects()[TANK].weight().0;
    assert_eq!(world.objects()[TANK].side(), Side::Player(Player::new(0)));
    world.sim.objects[RADAR].velocity = [Fixed(5); 3];
    world.take_off(TANK, RADAR, &pack.trig);

    let [tank, _, _, weapon, radar] = world.objects() else {
        panic!("a tank and four parts");
    };
    assert_eq!(tank.parts().len(), 3);
    assert_eq!(tank.parts().last().map(|part| part.index()), Some(WEAPON));
    assert_eq!(tank.weight().0, weight - radar.weight().0);
    assert_eq!(tank.side(), weapon.side(), "the side of the part now last");
    assert_eq!(tank.side(), Side::Anyone);
    assert!(!tank.is_gone() && !tank.is_aloft());

    assert_eq!(radar.parent(), None);
    assert_eq!(radar.position().map(|part| part.0), stood);
    assert_eq!(world_place(&world, RADAR), stood);
    let turn = radar.turn();
    assert_eq!((turn.order, turn.x, turn.y, turn.z), (TurnOrder::Zxy, 0, 0, 0));
    assert_eq!(radar.velocity(), [Fixed::ZERO; 3]);
    assert_eq!(radar.pose, radar.copy);
    assert!(radar.is_aloft());
    assert_eq!(radar.colour(), Some(TeamColour::Entry(0)));
}

#[test]
fn a_radar_taken_off_or_fitted_is_spoken_of_only_while_the_level_is_played() {
    let (pack, mut world) = tank_at_rest();
    let said = |world: &World| -> Vec<Message> {
        world
            .speech()
            .spoken()
            .iter()
            .map(|spoken| spoken.message)
            .collect()
    };
    let tank = ObjectNumber::new(TANK).unwrap();
    assert_eq!(world.sim.tank_lists[0], [tank]);
    world.take_off(TANK, RADAR, &pack.trig);
    assert_eq!(world.sim.tank_lists[0], []);
    world.own(tank, Player::new(0));
    assert_eq!(said(&world), [Message::RadarOff, Message::RadarOn]);
    assert_eq!(world.sim.tank_lists[0], [tank]);

    world.local.speech.forget(usize::MAX);
    world.own(tank, Player::new(1));
    assert_eq!(said(&world), [], "another player's tank");
    world.sim.in_play = false;
    world.own(tank, Player::new(0));
    assert_eq!(said(&world), [], "while the level loads");
}

#[test]
fn a_waiting_tank_has_an_effect_on_its_dish_until_the_wait_ends() {
    let (pack, mut world) = tank_at_rest();
    let tables = pack.tables();
    world.driver_at(TANK).unwrap().wait_for(2);
    let on_dish = |world: &World| -> Vec<Effect> {
        world
            .effects()
            .iter()
            .filter(|(_, effect)| effect.model == 892)
            .map(|(_, effect)| *effect)
            .collect()
    };
    world.step(&tables);
    let [effect] = on_dish(&world)[..] else {
        panic!("one effect");
    };
    let Sort::Model(model) = effect.sort else {
        panic!("a model");
    };
    assert_eq!((model.follows, model.life), (ObjectNumber::new(4), Model::LASTS));
    assert!(effect.flags.contains(EffectFlags::KEPT_OUT_OF_VIEW));
    assert_eq!(effect.drawing, 24_585);
    let tilt = Turn {
        order: TurnOrder::Zyx,
        x: 56,
        y: 307,
        z: 0,
    };
    assert_eq!(
        effect.matrix,
        world.objects()[RADAR].world.product(&tilt.matrix(&pack.trig)),
        "the dish's matrix times the tilt"
    );
    assert_eq!(world.driver_at(TANK).unwrap().wait, 1);
    world.step(&tables);
    assert_eq!(on_dish(&world).len(), 1);
    world.step(&tables);
    assert!(!world.driver_at(TANK).unwrap().flags.contains(DriveFlags::WAITING));
    assert_eq!(world.driver_at(TANK).unwrap().wait_effect, None);
    world.step(&tables);
    assert_eq!(on_dish(&world), [], "freed once the wait has ended");
}

#[test]
fn taking_the_first_part_puts_the_tank_in_the_air_where_the_second_part_is() {
    let (pack, mut world) = tank_at_rest();
    let stood = [WHEELS, ENGINE, WEAPON, RADAR].map(|part| world_place(&world, part));
    let [x, y, z] = world.objects()[TANK].position().map(|part| part.0);
    let rise = stood[1][1] - stood[0][1];
    assert!(rise > 0);
    world.take_off(TANK, WHEELS, &pack.trig);

    let tank = &world.objects()[TANK];
    assert!(
        tank.is_aloft() && !tank.is_gone(),
        "an engine under a weapon is still a tank"
    );
    assert!(tank.flags().contains(Flags::PLACE_AGAIN));
    assert_eq!(tank.position().map(|part| part.0), [x, y + rise, z]);
    let listed: Vec<usize> = tank.parts().iter().map(|part| part.index()).collect();
    assert_eq!(listed, [ENGINE, WEAPON, RADAR]);
    assert_eq!(
        [WHEELS, ENGINE, WEAPON, RADAR].map(|part| world_place(&world, part)),
        stood,
        "every part is where it was"
    );
    assert_eq!(world.objects()[ENGINE].position()[1], Fixed::ZERO);
    assert_eq!(world.objects()[WHEELS].parent(), None);
}

#[test]
fn a_tank_left_with_too_little_sheds_its_parts_and_is_destroyed() {
    let rest = REST;
    let (pack, mut world) = tanks_under_a_magnet(&[[5 * ONE, rest, 3 * ONE]], &[1]);
    still_stacks(&mut world);
    let tables = pack.tables();
    world.step(&tables);
    world.step(&tables);
    let (tank, wheels, engine, radar) = (4, 5, 6, 7);
    world.take_off(tank, radar, &pack.trig);
    assert!(!world.objects()[tank].is_gone(), "wheels under an engine");
    assert_eq!(world.objects()[tank].parts().len(), 2);

    let stood = world_place(&world, wheels);
    world.take_off(tank, engine, &pack.trig);
    let left = &world.objects()[tank];
    assert!(!left.is_gone(), "it is freed when the step ends");
    assert!(left.flags().contains(Flags::DESTROYED));
    assert!(!left.flags().contains(Flags::HITS));
    assert_eq!(left.parts(), []);
    assert_eq!(left.weight().0, 65_536, "the weight a tank starts with");
    let shed = &world.objects()[wheels];
    assert_eq!(shed.parent(), None);
    assert!(shed.is_aloft());
    assert_eq!(world_place(&world, wheels), stood);

    switch(&mut world);
    let number = ObjectNumber::new(tank).unwrap();
    assert!(!world.was_freed(number));
    world.step(&tables);
    assert!(world.objects()[tank].is_gone());
    assert!(world.was_freed(number), "the sweep that ends the step frees it");
    let place = world.objects()[tank].position();
    for _ in 0..2 {
        world.step(&tables);
    }
    assert!(!world.was_freed(number), "the table is made afresh each step");
    assert_eq!(
        world.objects()[tank].position(),
        place,
        "what is gone is not moved"
    );
    let [.., rebuilt] = world.objects() else {
        panic!("a new tank");
    };
    assert_eq!(rebuilt.kind(), Kind::Tank);
    assert_eq!(
        rebuilt.parts(),
        [wheels, engine, radar].map(|part| ObjectNumber::new(part).unwrap()),
        "the parts that fell on one another are a tank again"
    );
    assert_eq!(rebuilt.owner(), Some(Player::new(1)), "the radar's player");
    assert_eq!(
        world.magnet_target(Player::new(0)),
        None,
        "which the magnet of player 0 leaves alone"
    );
}

#[test]
fn of_a_tanks_parts_only_the_wheels_cast_a_shadow_and_a_part_taken_off_casts_one_again() {
    let (pack, mut world) = tank_at_rest();
    let shadowless =
        |world: &World| [WHEELS, ENGINE, WEAPON, RADAR].map(|part| world.objects()[part].has_no_shadow());
    assert_eq!(shadowless(&world), [false, true, true, true]);
    for part in [ENGINE, WEAPON] {
        world.sim.objects[part].glow.light = 40;
    }
    world.take_off(TANK, RADAR, &pack.trig);
    world.take_off(TANK, WEAPON, &pack.trig);
    assert_eq!(
        shadowless(&world),
        [false, true, false, false],
        "the radar casts one again as it comes off"
    );
    let weapon = &world.objects()[WEAPON];
    assert_eq!((weapon.glow().light, weapon.shade_row()), (0, Some(0)));
    let engine = &world.objects()[ENGINE];
    assert_eq!((engine.glow().light, engine.shade_row()), (40, None));
}

#[test]
fn a_tank_that_loses_its_radar_is_halted_and_left_with_no_owner() {
    let (pack, mut world) = tank_at_rest();
    let tank = ObjectNumber::new(TANK).unwrap();
    world.take_off(TANK, RADAR, &pack.trig);
    assert_eq!(world.objects()[TANK].owner(), None);
    let driver = world.driver(tank).unwrap();
    assert!(driver.flags.contains(DriveFlags::HALTED | DriveFlags::HOLD_ASKED));
    assert!(
        !driver
            .flags
            .intersects(DriveFlags::MOVING | DriveFlags::SEARCHING)
    );
    assert_eq!(driver.rank.count, 100);
    assert_eq!(world.objects()[RADAR].marks.dish_speed, 0);
}

#[test]
fn the_cargo_is_stacked_again_from_the_first_part_left_when_the_first_is_lost() {
    let (pack, mut world) = tank_at_rest();
    let at = world.sim.objects[TANK].pose.position;
    let load = |world: &mut World| {
        let crate_ = Object {
            flags: Flags::NEW | Flags::LOADED_BY_TANKS,
            model: TypeNumber::new(0),
            ..Object::new(
                Kind::Crate,
                Pose {
                    position: at,
                    ..Pose::NEW
                },
            )
        };
        let made = world.add(crate_, &pack.trig).unwrap().index();
        assert!(world.load_cargo(made, TANK, &pack.trig));
        made
    };
    let (lower, upper) = (load(&mut world), load(&mut world));
    world.take_off(TANK, WHEELS, &pack.trig);
    let objects = world.objects();
    let first = &objects[ENGINE];
    let y = |index: usize| objects[index].pose.position[1].0;
    let floor = y(ENGINE) + first.bounds().lowest[1].0;
    assert_eq!(
        y(upper),
        floor - objects[upper].bounds().lowest[1].0,
        "the newest first"
    );
    let top = objects[upper].bounds().highest[1].0 + y(upper);
    assert_eq!(y(lower), top - objects[lower].bounds().lowest[1].0);
}

#[test]
fn a_freed_tanks_route_record_goes_to_the_next_tank_with_its_flags_and_squared_distances() {
    use crate::drive::RouteFlags;
    let (_pack, mut world) = tank_at_rest();
    let first = ObjectNumber::new(TANK).unwrap();
    let route = world.sim.driving.routes.record_mut(TankNumber::new(0)).unwrap();
    route.flags = RouteFlags::OWED;
    route.place = (5, 6);
    route.shut_also((3, 4));
    let ring = route.ring;
    let other = ObjectNumber::new(WHEELS).unwrap();
    world.add_tank(other);
    assert_eq!(world.sim.driving.tanks[1].0, Some(other), "the next record, 1");
    world.forget_tank(first);
    let third = ObjectNumber::new(ENGINE).unwrap();
    world.add_tank(third);
    assert_eq!(
        world.sim.driving.tanks[0].0,
        Some(third),
        "the freed record is the next one out"
    );
    let route = world.sim.driving.routes.record(TankNumber::new(0)).unwrap();
    assert_eq!(
        (route.flags, route.place, route.also_shut.len(), route.ring),
        (RouteFlags::OWED, (0, 0), 0, ring)
    );
    assert!(world.sim.driving.tanks[0].1.flags.contains(DriveFlags::NEW));
}
