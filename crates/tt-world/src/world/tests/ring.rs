use super::machine::{Made, RING_HEIGHT, X, Z, machine_among, record};
use super::*;
use crate::animation::shared;
use crate::machine::{Sheep, SheepState};
use crate::sound::{Impact, ImpactRoutine, Sample};

/// How far the box of a sheep of these tests goes below its middle.
const FOOT: i32 = 64 * 256;

/// How far from the ring's middle the sheep of these tests are put.
const OUT: i32 = 2 * ONE;

/// A part-o-matic and a sheep at each of `places` across the ground from its middle, each
/// standing on the ring. The sheep are the first objects.
pub(super) fn flock(places: &[(i32, i32)]) -> Made {
    let sheep: Vec<Vec<u8>> = places
        .iter()
        .map(|(x, z)| placed(8_192, [X + x, GROUND + RING_HEIGHT + FOOT, Z + z], [0, 4]))
        .collect();
    let sheep: Vec<&[u8]> = sheep.iter().map(Vec::as_slice).collect();
    machine_among(&record(0, 1, &[]), &[(Array::BouldersAndSheep, &sheep)])
}

fn sheep(made: &Made, index: usize) -> Sheep {
    let Kind::Sheep(sheep) = made.world.objects()[index].kind() else {
        panic!("a sheep");
    };
    sheep
}

fn change(made: &mut Made, index: usize, change: impl FnOnce(&mut Sheep)) {
    made.world.change_sheep(index, change);
}

fn speed(made: &Made) -> (u8, u8) {
    let record = made.record();
    (record.sheep, record.speed)
}

/// The speed a machine at `speed` throws a sheep `out` map points from its middle at.
fn thrown_at(speed: i32, out: i32) -> i32 {
    (speed - out + 3) * 3_276 + 19_660
}

fn step_sheep(made: &mut Made, index: usize) {
    let tables = made.pack.tables();
    made.world.step_sheep(index, &tables);
}

#[test]
fn a_sheep_that_touches_the_ring_gets_on_it_and_speeds_the_machine_up() {
    let mut made = flock(&[(OUT, 0), (-OUT, 0)]);
    let ring = ObjectNumber::new(made.ring);
    let chosen = sheep(&made, 0);
    made.touch(0, made.ring);
    let rider = &made.world.objects()[0];
    assert_eq!(rider.parent(), ring);
    assert!(!rider.flags().contains(Flags::TOUCHED));
    assert_eq!(rider.animation.number(), Some(shared::SHEEP_RUNS));
    assert_eq!(
        sheep(&made, 0),
        Sheep {
            state: SheepState::OnRing,
            ring,
            radius: Fixed(OUT),
            angle: 1_024,
            energy: 32_767,
            ..chosen
        },
        "a quarter turn round, 2 points out"
    );
    assert_eq!(
        rider.world.translation(),
        [X + OUT, GROUND + RING_HEIGHT + FOOT, Z]
    );
    assert_eq!(rider.turn().y, 0, "a quarter turn back from its angle");
    assert_eq!(speed(&made), (1, 1));

    made.touch(1, made.ring);
    assert_eq!(sheep(&made, 1).angle, 3_072);
    assert_eq!(made.world.objects()[1].world.translation()[0], X - OUT);
    assert_eq!(speed(&made), (2, 2));

    made.touch(1, made.ring);
    assert_eq!(speed(&made), (2, 2), "a sheep with a parent is left alone");
}

#[test]
fn the_speed_follows_the_sheep_up_to_6_of_them() {
    let mut made = flock(&[(OUT, 0), (-OUT, 0)]);
    made.change(|record| (record.sheep, record.speed) = (6, 6));
    made.touch(0, made.ring);
    assert_eq!(speed(&made), (7, 6), "the seventh adds nothing");
    for (index, expected) in [(0, (6, 6)), (1, (5, 5))] {
        if index == 1 {
            made.touch(1, made.ring);
            assert_eq!(speed(&made), (7, 6));
            made.change(|record| record.sheep = 6);
        }
        change(&mut made, index, |sheep| sheep.energy = 6);
        step_sheep(&mut made, index);
        assert_eq!(speed(&made), expected, "getting off lowers it under 6");
    }
}

#[test]
fn a_sheep_on_the_ring_falls_back_54_a_step_and_is_thrown_off_when_its_energy_runs_out() {
    let mut made = flock(&[(OUT, 0)]);
    made.touch(0, made.ring);
    step_sheep(&mut made, 0);
    let running = sheep(&made, 0);
    assert_eq!((running.angle, running.energy), (970, 32_761));
    let (x, z) = super::super::turned_about_y((0, OUT), 970, &made.pack.trig);
    let rider = &made.world.objects()[0];
    assert_eq!(
        rider.position().map(|part| part.0),
        [x, RING_HEIGHT + FOOT, z],
        "within the ring"
    );
    assert_eq!(rider.turn().y, -54);

    change(&mut made, 0, |sheep| sheep.energy = 6);
    step_sheep(&mut made, 0);
    let thrown = sheep(&made, 0);
    assert_eq!(
        (thrown.state, thrown.energy, thrown.ring, thrown.radius),
        (SheepState::Thrown, 0, None, Fixed::ZERO)
    );
    let object = &made.world.objects()[0];
    assert!(object.parent().is_none() && object.is_aloft());
    assert_eq!(speed(&made), (0, 0));
    let [x, y, z] = velocity(&made.world, 0);
    let by = thrown_at(0, 2);
    assert_eq!(y, by, "the speed, less its 2 points out, plus 3");
    let along = f64::from(x).hypot(f64::from(z));
    assert!(
        (along - f64::from(by)).abs() < 300.0 && x > 0 && z > 0,
        "straight out: {x}, {z}"
    );

    made.touch(0, made.ring);
    assert_eq!(
        made.world.objects()[0].parent(),
        None,
        "a sheep with no energy cannot get on"
    );
    assert_eq!(
        sheep(&made, 0).radius,
        Fixed(245_760),
        "it is thrown as from the ring's edge"
    );
    assert_eq!(velocity(&made.world, 0)[1], 19_660);
}

#[test]
fn a_sheep_in_state_16_and_one_that_touches_a_rider_are_thrown_off() {
    let mut made = flock(&[(OUT, 0), (OUT, 0), (0, OUT)]);
    made.touch(0, made.ring);
    made.world.sim.objects[1].world = made.world.sim.objects[1].world.with_translation([X + OUT, 0, Z]);
    made.touch(1, made.ring);
    let other = &made.world.objects()[1];
    assert_eq!(other.parent(), None);
    assert_eq!(
        other.world.translation()[1],
        GROUND + RING_HEIGHT + FOOT,
        "it is tried at the height of the first rider"
    );
    assert_eq!(sheep(&made, 1).state, SheepState::Thrown);
    assert_eq!(
        velocity(&made.world, 1),
        [thrown_at(1, 0), thrown_at(1, 0), 0],
        "by the speed of 1, with no radius"
    );

    change(&mut made, 2, |sheep| sheep.state = SheepState::Infected);
    made.touch(2, made.ring);
    assert_eq!(made.world.objects()[2].parent(), None);
    assert_eq!(speed(&made), (1, 1));
}

#[test]
fn a_frenzy_throws_every_sheep_off_before_the_speed_becomes_8_and_any_that_gets_on_after() {
    let mut made = flock(&[(OUT, 0), (-OUT, 0), (0, OUT)]);
    made.touch(0, made.ring);
    made.touch(1, made.ring);
    let trig = made.pack.trig.clone();
    made.world.start_frenzy(made.machine, &trig);
    assert_eq!(speed(&made), (0, 8));
    assert_eq!(made.world.objects()[made.ring].parts(), []);
    assert_eq!(velocity(&made.world, 0), [78_643, 78_643, 0]);
    assert_eq!(velocity(&made.world, 1), [-78_643, 78_643, 0]);
    for index in [0, 1] {
        let thrown = sheep(&made, index);
        assert_eq!(
            (thrown.state, thrown.ring, thrown.radius),
            (SheepState::Thrown, None, Fixed::ZERO)
        );
        assert!(made.world.objects()[index].is_aloft());
    }

    made.touch(2, made.ring);
    assert_eq!(made.world.objects()[2].parent(), ObjectNumber::new(made.ring));
    assert_eq!(speed(&made), (1, 9), "a sheep can still get on, and adds its 1");
    step_sheep(&mut made, 2);
    assert_eq!(
        made.world.objects()[2].parent(),
        None,
        "and its own step throws it off"
    );
    let [x, y, z] = velocity(&made.world, 2);
    assert!(
        (-7_000..0).contains(&x) && y == 78_643 && z > 78_000,
        "straight out from where it had fallen back to: {x}, {z}"
    );
    assert_eq!(speed(&made), (0, 8));

    change(&mut made, 2, |sheep| sheep.energy = 0);
    made.touch(2, made.ring);
    assert_eq!(
        made.world.objects()[2].parent(),
        None,
        "one that cannot get on is thrown"
    );
    assert_eq!(velocity(&made.world, 2)[1], 78_643);
}

#[test]
fn a_rider_is_thrown_off_on_its_own_step_in_a_frenzy_and_in_state_4096() {
    let mut made = flock(&[(OUT, 0), (-OUT, 0)]);
    made.touch(0, made.ring);
    made.touch(1, made.ring);
    made.change(|record| record.bits.insert(crate::machine::MachineBits::FRENZY));
    step_sheep(&mut made, 0);
    assert_eq!(made.world.objects()[0].parent(), None);
    assert_eq!(velocity(&made.world, 0)[1], 78_643);
    assert_eq!(speed(&made), (1, 1));

    made.change(|record| record.bits = crate::machine::MachineBits::empty());
    change(&mut made, 1, |sheep| sheep.state = SheepState::Hit);
    step_sheep(&mut made, 1);
    assert_eq!(made.world.objects()[1].parent(), None);
    assert_eq!(velocity(&made.world, 1)[1], thrown_at(0, 2));
    assert_eq!(speed(&made), (0, 0));
}

#[test]
fn the_magnet_takes_a_sheep_off_the_ring() {
    let rider = placed(8_192, [X + OUT, GROUND + RING_HEIGHT + FOOT, Z], [0, 4]);
    let over = crane(X + OUT, Z, 0);
    let mut made = machine_among(
        &record(0, 1, &[]),
        &[(Array::BouldersAndSheep, &[&rider]), (Array::Cranes, &[&over])],
    );
    made.touch(0, made.ring);
    assert_eq!(speed(&made), (1, 1));
    pull::switch(&mut made.world);
    let tables = made.pack.tables();
    let mut steps = 0;
    while made.world.sim.cranes[0].target.is_none() {
        made.world.step(&tables);
        steps += 1;
        assert!(steps < 20, "the magnet finds the sheep");
    }
    assert_eq!(made.world.sim.cranes[0].target, ObjectNumber::new(0));
    assert_eq!(made.world.objects()[0].parent(), None);
    assert_eq!(sheep(&made, 0).state, SheepState::Thrown);
    assert_eq!(made.record().sheep, 0);
}

#[test]
fn a_sheep_on_the_ring_cries_on_frame_8_at_the_place_the_sound_stored() {
    let mut made = flock(&[(OUT, 0)]);
    made.touch(0, made.ring);
    made.world.local.sounds.clear();
    step_sheep(&mut made, 0);
    assert_eq!(made.world.sounds(), []);
    made.world.sim.objects[0].animation.set_frame(8);
    step_sheep(&mut made, 0);
    let [x, _, z] = made.world.objects()[0].matrix().translation();
    let cry = Sound {
        sample: Sample::SHEEP_BOING,
        at: (Fixed(x), Fixed(z)),
        impact: Some(Impact {
            routine: ImpactRoutine::Cry,
            strength: Fixed::ZERO,
        }),
    };
    assert_eq!(made.world.sounds(), [cry]);
}
