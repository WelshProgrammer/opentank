use tt_formats::era::EraNumber;

use super::wreck::drawn;
use super::*;
use crate::animation;
use crate::effect::Sort;
use crate::liquid::record::Hit;
use crate::object::{Reaches, Receiver, ReceiverPiece};
use crate::sound::{Bank, Sample};

const A: usize = 0;
const B: usize = 1;
const C: usize = 2;
const HOLDER: usize = 3;

/// A receiver of `era` on dry ground, each piece a box of half a map point each
/// way and a map point high, with a strength of 100.
fn receiver(pack: &Pack, era: u8) -> World {
    let mut world =
        super::liquids::wheels_in(tt_formats::liquid::Liquid::Water, super::pull::LOOSE, &[], pack);
    let bounds = Bounds {
        lowest: [-ONE / 2, 0, -ONE / 2].map(Fixed),
        highest: [ONE / 2, ONE, ONE / 2].map(Fixed),
    };
    let piece = |which: ReceiverPiece| Object {
        bounds,
        model_bounds: bounds,
        reaches: Reaches::of(&bounds),
        strength: 100,
        flags: Flags::NEW - Flags::INVULNERABLE,
        ..Object::new(Kind::ReceiverPiece(which), Pose::NEW)
    };
    let pose = Pose {
        position: super::liquids::DRY.map(Fixed),
        ..Pose::NEW
    };
    let pieces = [
        piece(ReceiverPiece::Base),
        piece(ReceiverPiece::Petals),
        piece(ReceiverPiece::Core),
    ];
    world
        .make_receiver(EraNumber::from(era), pose, pieces, &pack.trig)
        .unwrap();
    world
}

fn heights(world: &World) -> [i32; 3] {
    let base = world.objects()[HOLDER].world.translation()[1];
    [A, B, C].map(|piece| world.objects()[piece].world.translation()[1] - base)
}

#[test]
fn a_receiver_stacks_b_and_c_on_a_and_cannot_be_harmed_until_open_object() {
    let pack = Pack::round(&[]);
    let mut world = receiver(&pack, 2);
    assert_eq!(
        heights(&world),
        [0, ONE, ONE],
        "B sits on top of A and C at B's height"
    );
    let record = Receiver {
        era: EraNumber::from(2),
        raised: true,
        middle: ObjectNumber::new(B),
    };
    assert_eq!(world.objects()[HOLDER].kind(), Kind::Receiver(record));
    assert_eq!(
        world.objects()[HOLDER].bounds().highest[1].0,
        2 * ONE,
        "the top of B where it sits"
    );
    let sounds: Vec<_> = world.sounds().iter().map(|sound| sound.sample).collect();
    assert_eq!(
        sounds,
        [Sample::new(Bank::MODERN, 9)],
        "the sample of the era, in the bank the era numbers"
    );
    assert!(
        [A, B, C]
            .iter()
            .all(|piece| world.objects()[*piece].flags().contains(Flags::INVULNERABLE))
    );
    world.hurt(B, Hit::of(0, 30), &pack.trig);
    assert_eq!(world.objects()[B].strength(), 100);

    world.open_object(HOLDER, &pack.trig);
    assert_eq!(
        world.objects()[HOLDER].bounds().highest[1].0,
        ONE,
        "the top of C's box, with nothing added"
    );
    assert!(matches!(
        world.objects()[HOLDER].kind(),
        Kind::Receiver(Receiver { raised: false, .. })
    ));
    world.hurt(B, Hit::of(0, 30), &pack.trig);
    let strengths = [A, B, C].map(|piece| world.objects()[piece].strength());
    assert!(strengths[1] < 100);
    assert_eq!(strengths, [strengths[1]; 3], "the three share the least strength");

    world.close_object(HOLDER, &pack.tables());
    assert_eq!(world.objects()[HOLDER].bounds().highest[1].0, 2 * ONE);
    assert!(world.objects()[A].flags().contains(Flags::INVULNERABLE));
}

#[test]
fn a_receiver_blows_up_into_the_models_of_its_era_and_goes_whole() {
    let pack = Pack::round(&[]);
    let tables = pack.tables();
    let mut world = receiver(&pack, 1);
    world.open_object(HOLDER, &pack.trig);
    let random = world.sim.random.clone();
    let turned = [B, C].map(|piece| world.objects()[piece].turn().y);
    world.hurt(C, Hit::of(0, 5_000), &pack.trig);
    assert!(world.objects()[C].flags().contains(Flags::DESTROYED));
    assert_eq!(
        world.sim.random,
        drawn(random, 16 * 4 + 2 + 6 * 3 + 6 * 4),
        "four for each explosion, two to turn C, three for each piece of B and four for each of C"
    );
    let of_model = |model: u16| {
        world
            .effects()
            .iter()
            .filter(|(_, effect)| effect.model == model)
            .count()
    };
    assert_eq!([271, 267, 275].map(of_model), [1, 6, 6], "the models of era 1");
    let animated = |model: u16| {
        let mut numbers = since_set_up(&world)
            .into_iter()
            .filter(|(_, effect)| effect.model == model);
        numbers.next().and_then(|(_, effect)| effect.animation.number())
    };
    assert_eq!(
        [271, 267, 275].map(animated),
        [
            animation::receiver_wreck(EraNumber::from(1)),
            animation::receiver_pieces(EraNumber::from(1)),
            None
        ],
        "what stands on A and the pieces of B are animated"
    );
    let explosions = world
        .effects()
        .iter()
        .filter(|(_, effect)| matches!(effect.sort, Sort::Explosion(_)));
    assert_eq!(explosions.count(), 16);
    assert_eq!(world.objects()[B].turn().y, turned[0].wrapping_add(6 * 682));
    let c_turned = world.objects()[C]
        .turn()
        .y
        .wrapping_sub(turned[1])
        .wrapping_sub(6 * 682);
    assert!(
        (227..=455).contains(&c_turned),
        "C turns by 20 to 40 degrees first: {c_turned}"
    );
    assert_eq!(
        world.sounds().last().map(|sound| sound.sample),
        Some(Sample::EXPLODE_LOUD_2)
    );
    assert_eq!(world.shakes().running().len(), 1);

    world.sweep(&tables);
    assert!(
        [HOLDER, A, B, C]
            .iter()
            .all(|piece| world.objects()[*piece].is_gone())
    );
    let numbers = [A, B, C, HOLDER].map(|piece| ObjectNumber::new(piece).unwrap());
    assert_eq!(
        world.sim.free_numbers[world.sim.free_numbers.len() - 4..],
        numbers,
        "the piece made a child first gives its number back first, and the holder last"
    );

    let mut world = receiver(&pack, 0);
    world.open_object(HOLDER, &pack.trig);
    let random = world.sim.random.clone();
    world.hurt(A, Hit::of(0, 5_000), &pack.trig);
    assert_eq!(
        world.sim.random,
        drawn(random, 16 * 4 + 2),
        "era 0 has no models to throw"
    );
}

#[test]
fn a_lowered_receiver_takes_the_box_round_its_pieces_and_a_raised_one_keeps_its_own() {
    let pack = Pack::round(&[]);
    let mut world = receiver(&pack, 2);
    world.sim.objects[C].bounds.highest = [ONE, 3 * ONE, ONE / 4].map(Fixed);
    world.sim.objects[A].bounds.lowest[1] = Fixed(-ONE / 8);
    world.fit_receiver(HOLDER);
    assert_eq!(
        world.objects()[HOLDER].bounds().highest[1].0,
        2 * ONE,
        "raised: kept"
    );
    world.open_object(HOLDER, &pack.trig);
    world.fit_receiver(HOLDER);
    let fitted = Bounds {
        lowest: [-ONE / 2, -ONE / 8, -ONE / 2].map(Fixed),
        highest: [ONE, 3 * ONE, ONE / 2].map(Fixed),
    };
    let holder = &world.objects()[HOLDER];
    assert_eq!(holder.bounds(), fitted);
    assert_eq!(holder.reaches, Reaches::of(&fitted));
}

#[test]
fn the_window_shows_a_receiver_in_tall_boxes_a_below_and_c_over_b_once_raised() {
    let pack = Pack::round(&[]);
    let mut world = receiver(&pack, 2);
    world.point_panel_at(ObjectNumber::new(HOLDER));
    let [a, b, c] = [500, 501, 502].map(|number| TypeNumber::new(number).unwrap());
    for (piece, model) in [(A, a), (B, b), (C, c)] {
        world.sim.objects[piece].model = Some(model);
    }
    let shown = |world: &World| {
        let boxes = world.window_models().unwrap();
        assert!(boxes.tall);
        boxes
            .models
            .iter()
            .map(|shown| (shown.top, shown.model))
            .collect::<Vec<_>>()
    };
    assert_eq!(shown(&world), [(120, a), (100, c), (100, b)], "raised");
    let Kind::Receiver(record) = world.objects()[HOLDER].kind() else {
        panic!("a receiver");
    };
    world.sim.objects[HOLDER].kind = Kind::Receiver(Receiver {
        raised: false,
        ..record
    });
    assert_eq!(shown(&world), [(120, a), (100, b), (100, c)]);
}

#[test]
fn piece_b_gains_125_and_piece_c_loses_56_of_4096_about_its_y_axis_every_step() {
    let pack = Pack::round(&[]);
    let mut world = receiver(&pack, 2);
    let turns = |world: &World| [A, B, C].map(|piece| world.objects()[piece].pose.turn.y);
    assert_eq!(turns(&world), [0; 3]);
    world.step(&pack.tables());
    assert_eq!(turns(&world), [0, 125, -56]);
    for _ in 0..73 {
        world.step(&pack.tables());
    }
    assert_eq!(
        turns(&world),
        [0, 125_i16.wrapping_mul(74), -56 * 74],
        "the angles run on past a whole turn"
    );
    assert!(
        [B, C]
            .iter()
            .all(|piece| world.objects()[*piece].flags().contains(Flags::PLACED))
    );
}

#[test]
fn piece_b_turns_while_its_petals_spread_and_shut() {
    let pack = Pack::round(&[]);
    let mut world = receiver(&pack, 2);
    let b = |world: &World| world.objects()[B].pose.turn.y;
    world.open_object(HOLDER, &pack.trig);
    let spreading = world.objects()[B].animation.number();
    assert!(spreading.is_some(), "action 52 spreads the petals");
    let mut was = b(&world);
    for step in 0..30 {
        if step == 15 {
            world.close_object(HOLDER, &pack.tables());
            assert_ne!(
                world.objects()[B].animation.number(),
                spreading,
                "action 51 shuts them"
            );
        }
        world.step(&pack.tables());
        assert_eq!(b(&world), was.wrapping_add(125), "step {step}");
        was = b(&world);
    }
}
