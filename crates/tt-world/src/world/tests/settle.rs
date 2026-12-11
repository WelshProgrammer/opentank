use super::pull::tanks_under_a_magnet;
use super::*;
use crate::hit;

const TANK: usize = 4;
const WHEELS: usize = 5;
const ENGINE: usize = 6;
const RADAR: usize = 7;

fn stack() -> (Pack, World) {
    tanks_under_a_magnet(&[[5 * ONE, REST, 3 * ONE]], &[0])
}

fn y(world: &World, index: usize) -> i32 {
    world.objects()[index].position()[1].0
}

fn y_velocity(world: &World, index: usize) -> i32 {
    world.objects()[index].velocity()[1].0
}

/// Where the part at `index` sits flush on the part at `below`.
fn flush(world: &World, index: usize, below: usize) -> i32 {
    y(world, below) + world.sim.objects[below].model_bounds.highest[1].0
        - world.sim.objects[index].model_bounds.lowest[1].0
}

#[test]
fn parts_just_put_on_a_tank_rise_with_the_lift_their_fitting_gave_them() {
    let (pack, mut world) = stack();
    let before = [ENGINE, RADAR].map(|part| y(&world, part));
    assert_eq!([ENGINE, RADAR].map(|part| y_velocity(&world, part)), [ONE / 2; 2]);
    world.settle_parts(TANK, &pack.trig);
    let risen = 31_949;
    assert_eq!(y_velocity(&world, WHEELS), 0, "the bottom part is stilled");
    assert_eq!(
        [ENGINE, RADAR].map(|part| (y_velocity(&world, part), y(&world, part))),
        [(risen, before[0] + risen), (risen, before[1] + risen)],
        "32,768 times 63,898 / 65,536, with no gravity for a part that sits flush"
    );
}

#[test]
fn a_part_that_falls_on_the_bottom_part_comes_back_up_at_a_quarter_of_its_speed() {
    let (pack, mut world) = stack();
    world.sim.objects[RADAR].velocity[1] = Fixed::ZERO;
    world.sim.objects[ENGINE].velocity[1] = Fixed(-40_000);
    let radar = y(&world, RADAR);
    world.settle_parts(TANK, &pack.trig);
    assert_eq!(y(&world, ENGINE), flush(&world, ENGINE, WHEELS));
    assert_eq!(y_velocity(&world, ENGINE), 39_000 >> 2);
    assert_eq!(
        (y(&world, RADAR), y_velocity(&world, RADAR)),
        (radar, 0),
        "a part flush and still is not moved"
    );
}

#[test]
fn a_part_with_a_gap_under_it_falls_and_meets_the_part_it_lands_on() {
    let (pack, mut world) = stack();
    for part in [ENGINE, RADAR] {
        world.sim.objects[part].velocity[1] = Fixed::ZERO;
    }
    let mut pose = world.sim.objects[RADAR].pose;
    pose.position[1].0 += 1_000;
    world.place(RADAR, pose, &pack.trig);
    let weights = [RADAR, ENGINE].map(|part| world.sim.objects[part].weight().0);
    world.settle_parts(TANK, &pack.trig);
    let (radar, engine) = hit::collide((weights[0], -8_192), (weights[1], 0), ONE / 2);
    assert!(radar < 0 && engine < 0);
    assert_eq!(y(&world, RADAR), flush(&world, RADAR, ENGINE));
    assert_eq!(
        y_velocity(&world, RADAR),
        radar,
        "the gravity of one step, and half the speed given back"
    );
    assert_eq!(
        (y(&world, ENGINE), y_velocity(&world, ENGINE)),
        (flush(&world, ENGINE, WHEELS), 0),
        "the engine, pushed into the wheels in the same step, takes back a quarter of its speed, \
         which is too little to keep"
    );
}

/// A tank of four parts of equal weight, each half a map point tall, stacked flush with a y
/// velocity of 32,768 each, as fitting leaves them.
fn tall_stack() -> (Pack, World) {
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
    for (place, part) in (1..=4).enumerate() {
        let object = &mut world.sim.objects[part];
        object.weight = Fixed(ONE);
        object.velocity[1] = Fixed(ONE / 2);
        object.model_bounds.lowest[1] = Fixed(-ONE / 4);
        object.model_bounds.highest[1] = Fixed(ONE / 4);
        let mut pose = object.pose;
        pose.position[1] = Fixed(i32::try_from(place).unwrap() * ONE / 2);
        world.place(part, pose, &pack.trig);
    }
    (pack, world)
}

#[test]
fn a_new_stack_hops_and_comes_to_rest_by_its_thirteenth_step() {
    let (pack, mut world) = tall_stack();
    let flush = |part: usize| i32::try_from(part - 1).unwrap() * ONE / 2;
    let mut peaks = [(0, 0); 3];
    let mut heights = Vec::new();
    let mut speeds = Vec::new();
    for step in 1..=60 {
        world.settle_parts(0, &pack.trig);
        let above = [2, 3, 4].map(|part| y(&world, part) - flush(part));
        for (peak, height) in peaks.iter_mut().zip(above) {
            if height > peak.0 {
                *peak = (height, step);
            }
        }
        heights.push(above);
        speeds.push([3, 4].map(|part| y_velocity(&world, part)));
    }
    let in_thousandths = |height: i32| (i64::from(height) * 1_000 + i64::from(ONE / 2)) / i64::from(ONE);
    assert_eq!(
        peaks.map(|(height, step)| (in_thousandths(height), step)),
        [(1_141, 4), (1_581, 5), (2_011, 6)],
        "the peaks over each part's flush place, and the steps they come at"
    );
    let rest = heights[12];
    assert!(
        heights[12..].iter().all(|above| *above == rest),
        "at rest from step 13"
    );
    assert_ne!(heights[11], rest);
    assert!(heights[7][0] > 0 && heights[8][0] == 0, "part 1 lands on step 9");
    assert_eq!(
        speeds[19],
        [-73, -194],
        "the y velocities of parts 2 and 3 at step 20"
    );
    assert_eq!(
        speeds[20..27].iter().map(|speeds| speeds[0]).collect::<Vec<_>>(),
        [-39, -21, -11, -6, -3, -2, -1],
        "part 2's, down to step 27"
    );
    assert_eq!(rest, [0; 3]);
    for part in [3, 4] {
        assert!(
            [-1, -2].contains(&y_velocity(&world, part)),
            "parts 2 and 3 are left with a y velocity too small to move them"
        );
    }
}
