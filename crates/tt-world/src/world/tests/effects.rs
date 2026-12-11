use tt_formats::liquid::Liquid;

use super::liquids::{DRY, wheels_in};
use super::pull::LOOSE;
use super::wreck::drawn;
use super::*;
use crate::effect::{EffectFlags, EffectNumber, RECORDS, Routine, Smoke, Sort};
use crate::local::speech::Message;
use crate::object::PartBits;
use crate::sound::Sample;

fn dry(pack: &Pack) -> World {
    wheels_in(Liquid::Water, LOOSE, &[DRY], pack)
}

/// The two routines of a world's step that the effects have.
fn step(world: &mut World, tables: &Tables<'_>) {
    world.step_pictures();
    world.step_effects(tables);
}

fn count(world: &World, wanted: fn(&Sort) -> bool) -> usize {
    let wanted = |(_, effect): &(EffectNumber, &crate::effect::Effect)| wanted(&effect.sort);
    since_set_up(world).into_iter().filter(wanted).count()
}

#[test]
fn a_drop_falls_to_the_ground_and_leaves_a_splash_of_its_liquid() {
    let pack = Pack::new(&[]);
    let (mut world, tables) = (dry(&pack), pack.tables());
    let ground = world.sim.map.ground_at(Fixed(DRY[0]), Fixed(DRY[2])).height.0;
    let drop = world.make_drop_effect(Some(Liquid::Mud)).unwrap();
    world.send_effect(drop, [DRY[0], ground + ONE, DRY[2]], [0; 3]);
    let mut falls = Vec::new();
    while count(&world, |sort| matches!(sort, Sort::Drop(2))) == 1 {
        falls.push(world.effects().get(drop).unwrap().velocity[1]);
        step(&mut world, &tables);
    }
    assert_eq!(
        falls[..3],
        [0, -8_192, -16_179],
        "gravity of 8,192 a step after the drag"
    );
    assert_eq!(count(&world, |sort| matches!(sort, Sort::Splash(2))), 1);
    let splash = since_set_up(&world).into_iter().next().unwrap().1;
    assert_eq!(
        splash.position(),
        [DRY[0], ground, DRY[2]],
        "where the drop came down"
    );
    assert_eq!(splash.model, 641);
    for _ in 0..9 {
        step(&mut world, &tables);
    }
    assert!(
        since_set_up(&world).is_empty(),
        "the splash goes with its eight pictures"
    );
}

#[test]
fn water_s_splash_and_drop_show_a_frame_from_their_making_until_they_are_freed() {
    let pack = Pack::new(&[]);
    let (mut world, tables) = (dry(&pack), pack.tables());
    let splash = world.make_splash(Some(Liquid::Water)).unwrap();
    let drop = world.make_drop_effect(Some(Liquid::Water)).unwrap();
    world.send_effect(drop, [DRY[0], 1_000 * ONE, DRY[2]], [0; 3]);
    let shown = |world: &World, number: EffectNumber| {
        let effect = world.effects().get(number).unwrap();
        (effect.model, effect.frame())
    };
    assert_eq!(
        shown(&world, splash),
        (640, Some(22)),
        "animation 31's first frame"
    );
    assert_eq!(shown(&world, drop), (647, Some(78)), "animation 24's first frame");
    let mut steps = 0;
    while !since_set_up(&world).is_empty() {
        for (number, effect) in since_set_up(&world) {
            assert!(effect.frame().is_some(), "effect {number:?} after {steps} steps");
            assert_eq!(effect.drawing, 0, "no drawing flags of its own");
        }
        step(&mut world, &tables);
        steps += 1;
    }
    assert_eq!(steps, 16, "the drop goes with its last frame, still in the air");
}

#[test]
fn smoke_halves_its_drift_each_step_and_keeps_rising() {
    let pack = Pack::new(&[]);
    let (mut world, tables) = (dry(&pack), pack.tables());
    let smoke = world.make_smoke(Smoke::Quick).unwrap();
    world.send_effect(smoke, [DRY[0], 4 * ONE, DRY[2]], [4_000, 60_000, -4_000]);
    step(&mut world, &tables);
    let effect = *world.effects().get(smoke).unwrap();
    assert_eq!(
        effect.velocity,
        [1_950, 52_650, -1_950],
        "x and z halved and y at 0.9, then the drag of 0.975 on all three and no gravity"
    );
    assert_eq!(
        effect.position(),
        [DRY[0] + 1_950, 4 * ONE + 52_650, DRY[2] - 1_950]
    );
    for _ in 0..40 {
        step(&mut world, &tables);
    }
    assert!(
        since_set_up(&world).is_empty(),
        "it is freed when its picture animation is over"
    );
}

#[test]
fn a_scorch_mark_lives_its_life_and_then_fades_for_16_steps() {
    let pack = Pack::new(&[]);
    let (mut world, tables) = (dry(&pack), pack.tables());
    let random = world.sim.random.clone();
    let mark = world.scorch_under(0, (3, 0), &pack.trig).unwrap();
    assert_eq!(world.sim.random, drawn(random, 1), "one number picks the model");
    let mut ambient = Vec::new();
    while let Some(effect) = world.effects().get(mark) {
        ambient.push(effect.ambient);
        step(&mut world, &tables);
    }
    let fades: Vec<i8> = (1..=16).map(|step| -step).collect();
    assert_eq!(ambient[..4], [0; 4], "3 steps of life");
    assert_eq!(ambient[4..20], fades[..]);
    assert_eq!(ambient.len(), 20, "freed on the step the level would go below 0");
}

#[test]
fn a_scorch_mark_is_laid_to_the_slope_under_it() {
    let pack = Pack::round(&[]);
    let mut world = world_of(map(|x, _| x), &[], &[], &pack).unwrap();
    let ground = |world: &World, x: i32| world.sim.map.ground_at(Fixed(x), Fixed(4 * ONE)).height;
    let (low, middle, high) = (
        ground(&world, 3 * ONE),
        ground(&world, 4 * ONE),
        ground(&world, 5 * ONE),
    );
    assert!(low < middle && middle < high, "the ground rises along x");
    let bounds = Bounds {
        lowest: [Fixed::ZERO; 3],
        highest: [Fixed::ZERO; 3],
    };
    let mark = world
        .make_scorch([4 * ONE, 0, 4 * ONE], bounds, (3, ONE), &pack.trig)
        .unwrap();
    let turn = Turn {
        order: TurnOrder::Zxy,
        x: 0,
        y: 0,
        z: tt_map::slope_angle(&pack.trig, Fixed(high.0 - low.0), Fixed(2 * ONE)),
    };
    assert!(turn.z > 0, "it turns about z for a rise along x");
    let scale = Matrix::new([[ONE, 0, 0, 0], [0, ONE, 0, 0], [0, 0, ONE, 0]]);
    let height = middle.0.max((low.0 + high.0) >> 1);
    assert_eq!(
        world.effects().get(mark).unwrap().matrix,
        scale
            .product(&turn.matrix(&pack.trig))
            .with_translation([4 * ONE, height, 4 * ONE])
    );

    let steep = super::super::effects::scorch_angle(&pack.trig, 3 * ONE, ONE);
    assert_eq!(
        steep.cast_unsigned(),
        pack.trig.high_arctangents()[3 * 127 - 256],
        "a rise of three times the run reads on into the third table"
    );
    assert_eq!(super::super::effects::scorch_angle(&pack.trig, ONE, 0), 0);
}

#[test]
fn a_fire_stands_on_what_burns_and_goes_when_the_fire_is_out() {
    let pack = Pack::new(&[]);
    let (mut world, tables) = (dry(&pack), pack.tables());
    world.set_burning(0, (10, 1, 0));
    assert_eq!(
        count(&world, |sort| matches!(sort, Sort::Fire { object: 0, .. })),
        1
    );
    step(&mut world, &tables);
    let object = &world.objects()[0];
    let corner = [0, 1, 2].map(|axis| object.world.translation()[axis] + object.model_bounds.highest[axis].0);
    let (_, fire) = world
        .effects()
        .iter()
        .find(|(_, effect)| matches!(effect.sort, Sort::Fire { .. }))
        .unwrap();
    assert_eq!(fire.position(), corner, "the far top corner of the object's box");
    world.sim.objects[0].flags.remove(Flags::BURNING);
    step(&mut world, &tables);
    assert_eq!(count(&world, |sort| matches!(sort, Sort::Fire { .. })), 0);
}

#[test]
fn a_maker_gives_nothing_once_the_912_records_are_taken() {
    let pack = Pack::new(&[]);
    let mut world = dry(&pack);
    for _ in POINTER_RECORDS..RECORDS {
        assert!(world.make_haze().is_some());
    }
    assert_eq!(world.effects().len(), RECORDS);
    assert!(world.make_smoke(Smoke::Quick).is_none());
    let random = world.sim.random.clone();
    world.pickup_ring(0, &pack.tables());
    assert_eq!(
        world.sim.random, random,
        "and what would place an effect draws nothing"
    );
}

#[test]
fn a_pickup_that_is_used_throws_a_ring_of_five_copies_of_itself() {
    let pack = Pack::new(&[]);
    let (mut world, tables) = (dry(&pack), pack.tables());
    world.sim.objects[0].type_number = tt_formats::objects::TypeNumber::new(700);
    let random = world.sim.random.clone();
    world.pickup_ring(0, &tables);
    assert_eq!(world.sim.random, random, "no random numbers");
    let copies: Vec<_> = since_set_up(&world).into_iter().map(|(_, copy)| *copy).collect();
    assert_eq!(copies.len(), 5);
    for copy in &copies {
        assert_eq!((copy.model, copy.velocity[1]), (700, ONE));
        assert!(!copy.flags.contains(EffectFlags::NO_GRAVITY), "they fall");
        assert_eq!(copy.matrix, world.objects()[0].world);
    }
    assert_eq!(copies[4].velocity[0], 0, "the first made goes straight along z");
    assert_eq!(copies[4].velocity[2], 8_192);
    for _ in 0..12 {
        step(&mut world, &tables);
    }
    assert_eq!(since_set_up(&world).len(), 5);
    step(&mut world, &tables);
    assert!(since_set_up(&world).is_empty(), "12 steps of life");
}

#[test]
fn a_freed_tank_loses_its_wheels_and_gun_and_leaves_its_engine() {
    use super::weapons::{PER_TANK, TANK, armed};

    let pack = Pack::round(&[]);
    let tables = pack.tables();
    let mut world = armed(&pack, &[([3 * ONE, 0, 3 * ONE], 1)]);
    world.sim.objects[TANK].owner = Some(LOCAL_PLAYER);
    world.wreck(TANK + 1, &pack.trig);
    assert!(
        world
            .speech()
            .spoken()
            .iter()
            .any(|spoken| spoken.message == Message::PartLost)
    );
    let thrown = world
        .effects()
        .iter()
        .filter(|(_, effect)| {
            (effect.each_step, effect.when_freed) == (Some(Routine::Burn), Some(Routine::BlowUp(31)))
        })
        .count();
    assert_eq!(
        thrown, 1,
        "the piece the wheels throw off smokes and then blows up"
    );
    world.sweep(&tables);
    let gone = |world: &World| [0, 1, 2, 3].map(|part| world.objects()[TANK + part].is_gone());
    assert_eq!(
        gone(&world),
        [false, true, false, false],
        "the wheels are freed, and an engine with a gun is still a tank"
    );
    assert!(!world.objects()[TANK].flags().contains(Flags::DESTROYED));
    assert_eq!(world.objects()[TANK].parts().len(), PER_TANK - 2);

    let mut world = armed(&pack, &[([3 * ONE, 0, 3 * ONE], 1)]);
    world.sim.objects[TANK].owner = Some(LOCAL_PLAYER);
    world.driver_at(TANK).unwrap().part_lost = true;
    world.destroy(TANK);
    world.sweep(&tables);
    assert_eq!(
        gone(&world),
        [true, true, false, true],
        "the wheels and the gun are destroyed and freed on the same sweep, and the engine is left loose"
    );
    assert_eq!(world.objects()[TANK + 2].parent(), None);
    assert!(!world.objects()[TANK + 2].flags().contains(Flags::DESTROYED));
    let spoken: Vec<Message> = world
        .speech()
        .spoken()
        .iter()
        .map(|spoken| spoken.message)
        .collect();
    assert_eq!(
        spoken,
        [Message::TankLost],
        "a tank of the keyboard player that had lost a part"
    );
}

#[test]
fn a_part_that_runs_out_leaves_its_model_stretching_for_five_steps() {
    let pack = Pack::round(&[]);
    let tables = pack.tables();
    let mut world = dry(&pack);
    world.sim.objects[0].marks.bits.insert(PartBits::RUNS_OUT);
    world.sim.objects[0].marks.steps_left = 0;
    let model = world.objects()[0].type_number().unwrap().get();
    world.step(&tables);
    assert!(world.objects()[0].is_gone());
    let left: Vec<_> = world
        .effects()
        .iter()
        .filter(|(_, effect)| effect.model == model)
        .collect();
    let [(_, effect)] = left[..] else {
        panic!("one effect of the part's model");
    };
    let Sort::Model(record) = effect.sort else {
        panic!("a model");
    };
    assert_eq!(
        record.growth.map(|growth| growth.matrix.rows()[1]),
        Some([0, 98_304, 0, 75_366])
    );
    assert!(
        world
            .sounds()
            .iter()
            .any(|sound| sound.sample == Sample::WARP_OUT)
    );
    for _ in 0..5 {
        step(&mut world, &tables);
    }
    assert_eq!(
        world
            .effects()
            .iter()
            .filter(|(_, effect)| effect.model == model)
            .count(),
        0
    );
}
