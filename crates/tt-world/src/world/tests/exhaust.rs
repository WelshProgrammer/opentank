use tt_formats::era::EraNumber;
use tt_formats::objects::{EngineNumber, Part, TypeNumber, WheelFlags, WheelNumber};

use super::*;
use crate::animation;
use crate::drive::{Outcome, TankNumber};
use crate::effect::{EffectFlags, Sort};
use crate::object::Drawn;

/// A point 1 map point out along x and back along z, leaving 4 out and 4 back.
const POINT: [i32; 6] = [ONE, 0, -ONE, 4 * ONE, 0, -4 * ONE];

/// A tank whose engine, numbered `number`, has `points` exhaust points, runs and was
/// drawn. Gives the world and the engine's index.
fn running(number: u8, points: usize) -> (Pack, World, usize) {
    let (pack, mut world) =
        super::tanks::driving_world_of(WheelFlags::GROUNDED, |_, _| 0, &[[3 * ONE, 0, 3 * ONE]]);
    let engine = world
        .objects()
        .iter()
        .position(|object| matches!(object.kind(), Kind::Part(Part::Engine(_))))
        .unwrap();
    let number = EngineNumber::new(number).unwrap();
    world.sim.objects[engine].kind = Kind::Part(Part::Engine(number));
    world.sim.objects[engine].drawn = Drawn::OnPicture;
    world.sim.driving.exhausts = vec![vec![POINT.map(Fixed); points]; 13];
    for (_, driver) in &mut world.sim.driving.tanks {
        driver.start_engines();
    }
    (pack, world, engine)
}

fn step(world: &mut World, engine: usize, pack: &Pack) {
    let Kind::Part(Part::Engine(number)) = world.sim.objects[engine].kind else {
        panic!("an engine");
    };
    world.step_engine(engine, number, &pack.trig);
}

/// The effects made since the instance count was `since`, oldest first.
fn effects(world: &World, since: u64) -> Vec<crate::effect::Effect> {
    let mut made: Vec<_> = world
        .effects()
        .iter()
        .map(|(_, effect)| *effect)
        .filter(|effect| effect.made >= since)
        .collect();
    made.sort_by_key(|effect| effect.made);
    made
}

/// Steps until the engine makes something, at most 100 times.
fn until_made(world: &mut World, engine: usize, pack: &Pack) -> crate::effect::Effect {
    let since = world.sim.instances_made;
    for _ in 0..100 {
        let random = world.sim.random.clone();
        step(world, engine, pack);
        if let Some(made) = effects(world, since).pop() {
            return made;
        }
        assert_eq!(
            world.sim.random,
            super::wreck::drawn(random, 1),
            "one number when nothing is made"
        );
    }
    panic!("nothing made in 100 steps");
}

#[test]
fn a_point_is_placed_by_the_engines_box_and_world_matrix() {
    let (_, world, engine) = running(0, 1);
    let object = &world.objects()[engine];
    let across = object.model_bounds().highest[0].0;
    let back = object.model_bounds().lowest[2].0.abs();
    let [x, y, z] = object.world.translation();
    let (position, way) = world.exhaust_at(engine, &POINT.map(Fixed));
    assert_eq!(position, [x + across, y, z - back]);
    assert_eq!(way, [across, 0, -back]);
}

#[test]
fn a_stone_age_engine_puffs_two_steps_in_ten() {
    let (pack, mut world, engine) = running(0, 1);
    let mut expected = world.sim.random.clone();
    let puff = until_made(&mut world, engine, &pack);
    let r1 = loop {
        let r1 = expected.draw();
        if r1 % 10 > 7 {
            break r1;
        }
    };
    let life = (expected.draw() % 20 + 20) >> 2;
    let size = i32::from(expected.draw() & 16_383) + 16_384;
    assert!(r1 % 10 > 7);
    assert_eq!(world.sim.random, expected, "one point, so no number for it");
    let Sort::Model(model) = puff.sort else {
        panic!("a model");
    };
    assert_eq!((puff.model, model.life, model.size), (59, life, [size; 2]));
    assert_eq!(
        puff.flags,
        EffectFlags::UNUSED_0 | EffectFlags::GROUND_TEST,
        "bits 2, 4 and 5 gone, 0 and 1 set"
    );
    assert!(puff.no_shadow);
    let (position, way) = world.exhaust_at(engine, &POINT.map(Fixed));
    assert_eq!((puff.position(), puff.velocity), (position, way));
}

#[test]
fn medieval_and_modern_engines_smoke_and_the_medieval_blends_it() {
    for (number, drawing) in [(3, 24_584), (8, 0)] {
        let (pack, mut world, engine) = running(number, 2);
        let smoke = until_made(&mut world, engine, &pack);
        assert_eq!(smoke.sort, Sort::Smoke(0));
        assert!(smoke.flags.contains(EffectFlags::NO_DRAG));
        assert_eq!(smoke.drawing, drawing, "engine {number}");
    }
}

#[test]
fn a_future_engine_glows_at_every_point_on_every_step() {
    let (pack, mut world, engine) = running(9, 4);
    let (random, since) = (world.sim.random.clone(), world.sim.instances_made);
    step(&mut world, engine, &pack);
    assert_eq!(world.sim.random, random, "no number drawn");
    let made = effects(&world, since);
    assert_eq!(made.len(), 4);
    assert!(made.iter().all(|glow| glow.shade_row == 1 && glow.ambient <= 0));
}

#[test]
fn an_engine_shows_nothing_undrawn_stopped_or_past_11() {
    let (pack, mut world, engine) = running(9, 1);
    world.sim.objects[engine].drawn = Drawn::OffPicture;
    let since = world.sim.instances_made;
    step(&mut world, engine, &pack);
    assert!(effects(&world, since).is_empty(), "off the picture");

    let (pack, mut world, engine) = running(12, 1);
    let since = world.sim.instances_made;
    step(&mut world, engine, &pack);
    assert!(
        effects(&world, since).is_empty(),
        "the Omnigen engine (engine 12)"
    );

    let (pack, mut world, engine) = running(0, 0);
    let (random, since) = (world.sim.random.clone(), world.sim.instances_made);
    step(&mut world, engine, &pack);
    assert_eq!(
        (effects(&world, since).len(), world.sim.random),
        (0, random),
        "no points"
    );
}

/// Ends the drive of the tank of `engine`, and makes the changes to its engines.
fn end_drive(world: &mut World, engine: usize, pack: &Pack) {
    let tank = world.sim.objects[engine].parent.unwrap().index();
    let acting = super::super::attack::Acting {
        number: TankNumber::new(0),
        index: tank,
        full_speed: 0,
        trig: &pack.trig,
    };
    let (driver, mut ground) = world.sim.driving.ground(acting, (0, 0)).unwrap();
    driver.end_drive(Outcome::Arrived, &mut ground);
    world.change_engines(tank);
}

#[test]
fn a_drive_that_ends_stops_the_engines_unless_the_wheels_are_of_class_5() {
    for (wheels, stops) in [(0, true), (13, true), (14, false), (20, false), (24, false)] {
        let (pack, mut world, engine) = running(4, 1);
        let tank = world.sim.objects[engine].parent.unwrap().index();
        let first = world.sim.objects[tank].parts()[0].index();
        world.sim.objects[first].kind = Kind::Part(Part::Wheels(WheelNumber::new(wheels).unwrap()));
        world.start_engines(tank);
        world.sim.objects[engine].model = TypeNumber::new(1);
        world.sim.objects[engine]
            .animation
            .start(animation::transmitter_rests(EraNumber::from(0)).unwrap());
        end_drive(&mut world, engine, &pack);
        let object = &world.objects()[engine];
        let started = world
            .driver(ObjectNumber::new(tank).unwrap())
            .unwrap()
            .engines_started();
        assert_eq!(
            (
                object.material.runs(),
                object.animation.number().is_some(),
                object.model == object.type_number,
                started,
            ),
            if stops {
                (false, false, true, false)
            } else {
                (true, true, false, true)
            },
            "wheels {wheels}"
        );
    }
}

/// A turning tank whose wheels, numbered `wheels`, were drawn and which goes forward at
/// `speed`. Gives the world, the tank and its wheels.
fn turning(wheels: u8, speed: i32) -> (Pack, World, usize, usize) {
    let (pack, mut world, engine) = running(0, 1);
    let tank = world.sim.objects[engine].parent.unwrap().index();
    let first = world.sim.objects[tank].parts()[0].index();
    world.sim.objects[first].kind = Kind::Part(Part::Wheels(WheelNumber::new(wheels).unwrap()));
    world.sim.objects[first].drawn = Drawn::OnPicture;
    let forward = world.sim.objects[tank].world.rows().map(|row| row[2]);
    world.sim.objects[tank].velocity = [0, 1, 2]
        .map(|axis| Fixed(i32::try_from(i64::from(forward[axis]) * i64::from(speed) / 65_536).unwrap()));
    (pack, world, tank, first)
}

#[test]
fn a_turning_tank_throws_up_dust_under_its_middle_three_times_in_four() {
    let (pack, mut world, tank, wheels) = turning(0, 20_000);
    let since = world.sim.instances_made;
    let mut made = None;
    for _ in 0..20 {
        let mut random = world.sim.random.clone();
        let first = random.draw();
        world.throw_dust(tank, wheels, &pack.trig);
        if first.is_multiple_of(4) {
            assert_eq!(world.sim.random, random, "one number, and nothing made");
            assert_eq!(effects(&world, since).len(), 0);
            continue;
        }
        let life = random.draw() % 40 + 40;
        assert_eq!(world.sim.random, random);
        made = Some(life);
        break;
    }
    let life = made.expect("dust within 20 tries");
    let [dust] = effects(&world, since)[..] else {
        panic!("one effect");
    };
    let object = &world.objects()[tank];
    let [x, y, z] = object.world.translation();
    let lowered = object
        .world
        .with_translation([x, y + object.bounds().lowest[1].0, z]);
    let box_width =
        world.objects()[wheels].bounds().highest[0].0 - world.objects()[wheels].bounds().lowest[0].0;
    assert_eq!(dust.model, 894, "wheels of class 0");
    assert_eq!(dust.matrix, lowered, "the tank's own matrix, unscaled");
    assert_eq!(dust.drawing, 32_777);
    let Sort::Model(model) = dust.sort else {
        panic!("a model");
    };
    assert_eq!(
        (model.life, model.fade, model.size, model.growth),
        (life, -1, [box_width; 2], None)
    );
}

#[test]
fn no_dust_for_wheels_undrawn_too_slow_of_class_5_or_of_class_4_in_a_liquid() {
    let since = |world: &World| world.sim.instances_made;
    let (pack, mut world, tank, wheels) = turning(0, 20_000);
    world.sim.objects[wheels].drawn = Drawn::OffPicture;
    let random = world.sim.random.clone();
    world.throw_dust(tank, wheels, &pack.trig);
    assert_eq!(world.sim.random, random, "no number drawn");

    for (number, speed, in_liquid) in [(0, 6_000, false), (14, 20_000, false), (3, 20_000, true)] {
        let (pack, mut world, tank, wheels) = turning(number, speed);
        world.sim.objects[wheels].soak.in_liquid = in_liquid;
        let start = since(&world);
        for _ in 0..8 {
            world.throw_dust(tank, wheels, &pack.trig);
        }
        assert!(effects(&world, start).is_empty(), "wheels {number}");
    }

    let (pack, mut world, tank, wheels) = turning(3, 20_000);
    let start = since(&world);
    for _ in 0..8 {
        world.throw_dust(tank, wheels, &pack.trig);
    }
    assert!(
        effects(&world, start).iter().all(|dust| dust.model == 893) && !effects(&world, start).is_empty(),
        "class 4 out of a liquid"
    );
}
