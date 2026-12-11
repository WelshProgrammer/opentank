use tt_maths::rounded;

use super::machine::{Made, WHEELS, X, Z, machine, machine_among, pack, record, wide_map};
use super::pull::LOOSE;
use super::*;
use crate::effect::{EffectNumber, Sort};
use crate::local::panel::PanelCall;
use crate::object::Side;
use crate::world::Warning;

#[test]
fn the_hopper_recycles_what_it_takes_and_adds_what_that_is_worth_to_the_stock() {
    let at = |x: i32| [x * ONE, GROUND + ONE, 20 * ONE];
    let parts = [
        loose_part(LOOSE, at(2), [0; 3], 0, 0),
        loose_part(LOOSE, at(4), [0; 3], 1, 0),
    ];
    let rocks = [
        placed(8_192, at(6), [0, 0]),
        placed(8_192, at(8), [0, 1]),
        placed(8_192, at(10), [0, 4]),
    ];
    let barrel = placed(1_024, at(12), [1, 0]);
    let wall = placed(1_024, at(14), [1, 0]);
    let mut made = machine_among(
        &record(0, 1, &[WHEELS]),
        &[
            (Array::LooseParts, &[&parts[0], &parts[1]]),
            (Array::BouldersAndSheep, &[&rocks[0], &rocks[1], &rocks[2]]),
            (Array::Walls, &[&wall]),
            (Array::Crates, &[&barrel]),
        ],
    );
    assert!(matches!(made.world.objects()[4].kind(), Kind::Sheep(_)));
    let worth = [(0, 1), (1, 2), (2, 2), (3, 20), (4, 6), (6, 20)];
    let mut stock = 0;
    for (index, value) in worth {
        made.touch(index, made.hopper);
        stock += value;
        assert!(made.world.objects()[index].is_gone(), "freed at once");
        assert_eq!(made.record().stock, stock, "object {index}");
    }

    made.touch(5, made.hopper);
    assert!(!made.world.objects()[5].is_gone(), "a wall is not taken");
    assert_eq!(made.record().stock, 51);

    let length = made.world.objects().len();
    for reused in [6, 4] {
        made.build_next();
        let object = &made.world.objects()[reused];
        assert!(
            !object.is_gone() && matches!(object.kind(), Kind::Part(_)),
            "the number freed last is the next one handed out"
        );
    }
    assert_eq!(made.world.objects().len(), length);
}

#[test]
fn what_the_owners_crane_holds_over_the_hopper_or_the_ring_starts_a_pulse_of_2_steps() {
    let held = placed(8_192, [X, GROUND + 4 * ONE, Z], [0, 0]);
    let crane = crane(X, Z, 0);
    let others: [(Array, &[&[u8]]); 2] = [(Array::BouldersAndSheep, &[&held]), (Array::Cranes, &[&crane])];
    let mut made = machine_among(&record(0, 1, &[]), &others);
    let owner = made.record().owner;
    assert_eq!(owner, Player::new(0));
    let reach = |made: &Made, index: usize| made.world.objects()[index].reaches().sphere.0;
    let (boulder, hopper, ring) = (
        reach(&made, 0),
        reach(&made, made.hopper),
        reach(&made, made.ring),
    );
    assert!(
        hopper + boulder < ring - boulder,
        "the ring reaches past the hopper"
    );
    let pulses = |made: &mut Made, across: i32| {
        let mut pose = made.world.sim.objects[0].pose;
        pose.position[0] = Fixed(X + across);
        made.world.place(0, pose, &made.pack.trig);
        for piece in [made.hopper, made.ring] {
            made.world.sim.objects[piece].glow.pulse = 0;
        }
        made.world.step_machine(made.machine, &made.pack.tables());
        [made.hopper, made.ring].map(|piece| made.world.objects()[piece].glow().pulse)
    };
    assert_eq!(pulses(&mut made, 0), [0, 0], "the crane holds nothing");
    made.world.sim.cranes[0].held = ObjectNumber::new(0);
    assert_eq!(pulses(&mut made, 0), [2, 0]);
    assert_eq!(pulses(&mut made, hopper + boulder - 256), [2, 0]);
    assert_eq!(
        pulses(&mut made, hopper + boulder),
        [0, 2],
        "not below the two reaches together"
    );
    assert_eq!(pulses(&mut made, ring - boulder - 256), [0, 2]);
    assert_eq!(
        pulses(&mut made, ring - boulder),
        [0, 0],
        "not below the ring's less the other's"
    );
    assert!(
        made.world.objects()[made.hopper]
            .flags()
            .contains(Flags::HIGHLIGHTED)
    );
}

/// The samples of bank 4 started since the sounds were last cleared, with their x and z.
#[test]
fn what_is_built_plays_sample_29_at_the_part_o_matic() {
    let mut made = machine(0, 0, &[WHEELS, WHEELS]);
    let [x, _, z] = made.world.objects()[made.machine].position();
    made.world.local.sounds.clear();
    made.build_next();
    assert_eq!(samples_at(&made.world), [(29, (x, z))]);
}

#[test]
fn a_sheep_in_the_hopper_bleats_and_what_goes_in_shrinks_towards_the_machine_and_plays_28() {
    let sheep = placed(8_192, [4 * ONE, GROUND + ONE, 20 * ONE], [0, 4]);
    let mut made = machine_among(&record(0, 1, &[WHEELS]), &[(Array::BouldersAndSheep, &[&sheep])]);
    assert!(matches!(made.world.objects()[0].kind(), Kind::Sheep(_)));
    let model = made.world.objects()[0].type_number().unwrap().get();
    let world_matrix = made.world.objects()[0].world;
    let [x, _, z] = made.world.objects()[made.machine].position();
    made.world.local.sounds.clear();
    let before: Vec<EffectNumber> = made.world.effects().iter().map(|(number, _)| number).collect();
    made.touch(0, made.hopper);
    assert_eq!(samples_at(&made.world), [(38, (x, z))]);

    let (number, effect) = made
        .world
        .effects()
        .iter()
        .find(|(number, _)| !before.contains(number))
        .expect("the effect of the sheep going in");
    assert_eq!((effect.model, effect.matrix), (model, world_matrix));
    let to = made.world.objects()[made.machine].world.translation();
    let from = world_matrix.translation();
    let tenth = |axis: usize| rounded(f64::from(to[axis] - from[axis]) * 0.1);
    assert_eq!(effect.velocity, [tenth(0), tenth(1), tenth(2)]);
    let Sort::Model(sort) = effect.sort else {
        panic!("a model, and it is {:?}", effect.sort);
    };
    assert_eq!((sort.life, sort.fade), (10, 0));
    assert_eq!(sort.growth.map(|growth| growth.rate), Some(52_428));

    let tables = made.pack.tables();
    made.world.local.sounds.clear();
    for _ in 0..10 {
        made.world.step_effects(&tables);
    }
    assert!(made.world.effects().get(number).is_some());
    assert_eq!(samples_at(&made.world), []);
    let mut last = *made.world.effects().get(number).unwrap();
    last.fly();
    let [x, _, z] = last.position();
    made.world.step_effects(&tables);
    assert!(
        made.world.effects().get(number).is_none(),
        "freed on the eleventh step"
    );
    assert_eq!(samples_at(&made.world), [(28, (Fixed(x), Fixed(z)))]);
}

#[test]
fn a_turrets_top_piece_in_the_hopper_goes_in_and_frees_its_holder() {
    use crate::object::{Bounds, TurretTop};
    let mut made = machine(0, 0, &[WHEELS]);
    let bounds = Bounds {
        lowest: [-ONE, 0, -ONE].map(Fixed),
        highest: [ONE, ONE, ONE].map(Fixed),
    };
    let piece = |kind: Kind| Object {
        bounds,
        model_bounds: bounds,
        type_number: TypeNumber::new(8),
        side: Side::Nobody,
        ..Object::new(kind, Pose::NEW)
    };
    let pose = Pose {
        position: [4 * ONE, GROUND, 4 * ONE].map(Fixed),
        ..Pose::NEW
    };
    let pieces = [
        piece(Kind::TurretBase),
        piece(Kind::TurretMiddle),
        piece(Kind::TurretTop(TurretTop::default())),
    ];
    let holder = made
        .world
        .make_turret(pose, pieces, &made.pack.trig)
        .unwrap()
        .index();
    let top = made.world.turret_top().unwrap();
    let place = made.world.objects()[top].matrix().translation();
    let world_matrix = made.world.objects()[top].world;
    let stock = made.record().stock;
    let before = made.world.effects().len();
    made.world.local.sounds.clear();
    made.touch(top, made.hopper);
    assert_eq!(
        samples_at(&made.world),
        [(38, (Fixed(place[0]), Fixed(place[2])))]
    );
    assert!(made.world.objects()[top].is_gone(), "swallowed");
    assert!(
        made.world.objects()[holder].is_gone(),
        "and its holder freed with the other pieces"
    );
    assert_eq!(made.record().stock, stock, "worth nothing");
    assert_eq!(made.world.effects().len(), before + 1);
    assert!(
        made.world
            .effects()
            .iter()
            .any(|(_, effect)| effect.matrix == world_matrix)
    );
}

#[test]
fn every_machines_strength_follows_the_keyboard_players_hopper_down_and_a_fall_warns_once_in_200() {
    let first = record(0, 1, &[WHEELS]);
    let mut second = record(0, 1, &[WHEELS]);
    put_place(&mut second, 8, [X, 0, Z + 12 * ONE], 2, [0, 2_048, 0]);
    second[0] = 1;
    let pack = pack();
    let records: [&[u8]; 2] = [&first, &second];
    let mut world = world_of(
        wide_map(),
        &[(Array::PartOMatics, &records)],
        &[player(0), player(0)],
        &pack,
    )
    .unwrap();
    let machines: Vec<usize> = (0..world.objects().len())
        .filter(|index| matches!(world.objects()[*index].kind(), Kind::Machine(_)))
        .collect();
    let hopper = world.machine_at(machines[0]).unwrap().hopper.unwrap().index();
    world.sim.objects[hopper].strength = 1_000;
    assert_eq!(world.hopper(LOCAL_PLAYER), 1_000);
    for machine in &machines {
        world.sim.objects[*machine].strength = 3_000;
    }
    world.watch_machines();
    let strengths = machines.iter().map(|machine| world.objects()[*machine].strength);
    assert_eq!(
        strengths.collect::<Vec<_>>(),
        [1_000, 1_000],
        "the second is player 1's"
    );
    assert_eq!(
        world.take_warnings(),
        [Warning {
            sample: Sample::MACHINE_WARNING,
            rate: Some(14_500)
        }],
        "one warning: the channel is then playing"
    );
    assert_eq!(world.take_panel_calls(), [PanelCall::Hopper(1_000); 2]);

    world.set_speaking(false);
    world.sim.objects[hopper].strength = 200;
    world.watch_machines();
    assert_eq!(
        world.take_warnings(),
        [Warning {
            sample: Sample::MACHINE_WARNING,
            rate: Some(15_300)
        }],
        "the second machine's own count was 0"
    );
    world.set_speaking(false);
    world.sim.objects[hopper].strength = 150;
    world.watch_machines();
    assert_eq!(world.take_warnings(), [], "each waits its 200 calls");
    for _ in 0..197 {
        world.watch_machines();
    }
    world.sim.objects[hopper].strength = 100;
    world.watch_machines();
    assert_eq!(
        world.take_warnings(),
        [Warning {
            sample: Sample::MACHINE_WARNING,
            rate: Some(15_400)
        }]
    );
    world.sim.objects[hopper].strength = -5_000;
    for machine in &machines {
        world.change_machine(*machine, |record| record.warned = 0);
    }
    world.set_speaking(false);
    world.watch_machines();
    assert_eq!(world.take_warnings()[0].rate, Some(20_500), "worked in 16 bits");
}
