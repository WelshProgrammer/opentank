use tt_formats::objects::ProjectileNumber;
use tt_maths::length;

use super::shots::{pack_of, record, shot_at, step, two_tanks};
use super::weapons::WEAPON;
use super::wreck::drawn;
use super::*;
use crate::shot::Stretch;
use crate::sound::Sample;
use crate::weapon::Target;

const SPEED: i32 = ONE / 4;
const SHOT_SPEED: i32 = ONE / 2;

fn pack() -> Pack {
    pack_of(|n| (if n == 56 { SHOT_SPEED } else { SPEED }, 0, [0; 7]))
}

/// A Hunter Killer (projectile 55) in the air over the first tank with 160 steps to fly and
/// a target 4 map points to the east.
fn hunter_killer(world: &mut World, pack: &Pack) -> usize {
    let shot = shot_at(world, pack, 55, UP);
    let target = [UP[0] + 4 * ONE, UP[1], UP[2]].map(Fixed);
    world.change_shot(shot, |shot| {
        shot.timed = false;
        shot.hunter_killer.flight = 160;
        shot.target = Target::Place(target);
    });
    shot
}

fn fifty_sixes(world: &World) -> Vec<usize> {
    let all = world.objects().iter().enumerate();
    all.filter(|(_, object)| matches!(object.kind(), Kind::Shot(shot) if shot.number.get() == 56))
        .map(|(index, _)| index)
        .collect()
}

#[test]
fn a_hunter_killer_circles_its_target_and_shoots_every_eleventh_step() {
    let pack = pack();
    let mut world = two_tanks(&pack, 3);
    let shot = hunter_killer(&mut world, &pack);
    assert_eq!(
        record(&world, shot).hunter_killer.shots_left,
        10,
        "from its maker"
    );
    let before = world.sim.random.clone();
    step(&mut world, &pack, shot);

    let flown = velocity(&world, shot);
    assert!((SPEED - 64..=SPEED + 64).contains(&length(flown)), "{flown:?}");
    assert!(
        flown[1] == 0 && (flown[0] + 11_985).abs() < 100 && (flown[2] - 11_171).abs() < 100,
        "at the point 5 map points this side of the target, turned on by 113: {flown:?}"
    );
    let kept = record(&world, shot).hunter_killer;
    assert_eq!((kept.flight, kept.shots_left, kept.pause), (159, 9, 10));
    let [thrown] = fifty_sixes(&world)[..] else {
        panic!("one projectile 56");
    };
    let object = &world.objects()[thrown];
    assert_eq!(object.position().map(|part| part.0), UP);
    assert_eq!(
        velocity(&world, thrown),
        [SHOT_SPEED, 0, 0],
        "straight at the target"
    );
    assert_eq!(object.shade_row(), Some(5));
    assert_eq!(object.added_flags().bits(), 24_585);
    assert_eq!(object.picture().map(|picture| picture.number), Some(54));
    let made = record(&world, thrown);
    assert_eq!((made.thrower, made.timed, made.steps_left), (None, true, 11));
    let sound = world.sounds().last().unwrap();
    assert_eq!(sound.sample, Sample::HUNTER_KILLER_SHOOTS);
    assert_eq!(
        world.objects()[shot].turn().x,
        0,
        "level flight: a quarter turn from up, less 1,024"
    );
    assert_eq!(
        world.sim.random, before,
        "a turn of under 90 degrees takes no number"
    );

    for _ in 0..10 {
        step(&mut world, &pack, shot);
    }
    assert_eq!(fifty_sixes(&world).len(), 1, "ten steps of waiting");
    assert_eq!(record(&world, shot).hunter_killer.pause, 0);
    step(&mut world, &pack, shot);
    assert_eq!(fifty_sixes(&world).len(), 2);
    assert_eq!(record(&world, shot).hunter_killer.shots_left, 8);
}

#[test]
fn a_hunter_killer_out_of_range_holds_its_fire_and_one_with_no_target_gives_up_its_shots() {
    let pack = pack();
    let mut world = two_tanks(&pack, 3);
    let shot = hunter_killer(&mut world, &pack);
    let far = [UP[0] + 7 * ONE, UP[1], UP[2]].map(Fixed);
    world.change_shot(shot, |shot| shot.target = Target::Place(far));
    step(&mut world, &pack, shot);
    assert_eq!(fifty_sixes(&world), [], "6 map points is its range");
    assert_eq!(record(&world, shot).hunter_killer.shots_left, 10);

    let nothing = ObjectNumber::new(400).unwrap();
    world.change_shot(shot, |shot| shot.target = Target::Object(nothing));
    step(&mut world, &pack, shot);
    assert_eq!(record(&world, shot).hunter_killer.shots_left, 0);
}

#[test]
fn a_hunter_killer_with_no_shots_flies_home_and_ends_there_with_nothing_to_show() {
    let pack = pack();
    let tables = pack.tables();
    let mut world = two_tanks(&pack, 3);
    let shot = hunter_killer(&mut world, &pack);
    world.change_shot(shot, |shot| shot.hunter_killer.shots_left = 0);
    step(&mut world, &pack, shot);
    let flown = velocity(&world, shot);
    assert!(
        flown[1] < 0 && (SPEED - 64..=SPEED + 64).contains(&length(flown)),
        "down at its thrower: {flown:?}"
    );
    assert!(!world.objects()[shot].flags().contains(Flags::DESTROYED));

    let home = world.objects()[WEAPON].world.translation();
    let pose = Pose {
        position: [home[0] + ONE / 2, home[1], home[2]].map(Fixed),
        ..world.objects()[shot].pose
    };
    world.place(shot, pose, &pack.trig);
    step(&mut world, &pack, shot);
    assert!(world.objects()[shot].flags().contains(Flags::DESTROYED));
    assert!(record(&world, shot).hunter_killer.came_home);
    let (effects, sounds) = (since_set_up(&world).len(), world.sounds().len());
    world.end_by_number(shot, record(&world, shot), &tables);
    assert_eq!(
        (since_set_up(&world).len(), world.sounds().len()),
        (effects, sounds)
    );

    let mut world = two_tanks(&pack, 3);
    let shot = hunter_killer(&mut world, &pack);
    world.change_shot(shot, |shot| {
        shot.hunter_killer.shots_left = 0;
        shot.thrower = None;
    });
    step(&mut world, &pack, shot);
    assert!(
        world.objects()[shot].flags().contains(Flags::DESTROYED),
        "with no thrower to fly to"
    );
    assert!(!record(&world, shot).hunter_killer.came_home);
}

#[test]
fn a_hunter_killer_whose_flight_is_over_falls_and_smokes_on_odd_numbers() {
    let pack = pack();
    let mut world = two_tanks(&pack, 3);
    let shot = hunter_killer(&mut world, &pack);
    world.change_shot(shot, |shot| shot.hunter_killer.flight = 0);
    world.sim.objects[shot].flags.insert(Flags::NO_GRAVITY);
    let before = world.sim.random.clone();
    step(&mut world, &pack, shot);
    assert!(!world.objects()[shot].flags().contains(Flags::NO_GRAVITY));
    assert_eq!(world.sim.random, drawn(before.clone(), 1));
    let odd = before.clone().draw() & 1 == 1;
    assert_eq!(since_set_up(&world).len(), usize::from(odd));
    assert_eq!(velocity(&world, shot), [0; 3], "nothing steers it");
}

#[test]
fn a_bolt_of_one_stretch_ends_near_its_end_and_takes_four_numbers_or_seven() {
    let pack = Pack::round(&[]);
    let mut world = two_tanks(&pack, 3);
    let (from, to) = (UP, [UP[0] + 3 * ONE, 0, UP[2] - ONE]);
    let mut random = world.sim.random.clone();
    let off = [(); 3].map(|()| i32::from(random.draw() & 32_767) * 2 - 32_768);
    let branches = random.draw() & 3 == 3;
    world.bolt(from, to, 1);
    let joint = [0, 1, 2].map(|axis| to[axis] + off[axis]);
    assert_eq!(world.bolts(), [Stretch([from, from, joint])]);
    assert_eq!(world.sim.random, drawn(random, if branches { 3 } else { 0 }));
}

#[test]
fn a_vortex_cannon_shot_strikes_the_tanks_in_reach_that_are_not_owner_0s_and_its_bolts_last_a_step() {
    let pack = Pack::round(&[]);
    let mut world = two_tanks(&pack, 3);
    let shot = shot_at(&mut world, &pack, 58, UP);
    assert_eq!(
        world.objects()[shot].picture().map(|picture| picture.number),
        Some(71)
    );
    step(&mut world, &pack, shot);
    let bolts = world.bolts().to_vec();
    assert!(bolts.len() >= 6, "{} stretches", bolts.len());
    let Stretch([before, from, joint]) = bolts[0];
    assert_eq!(
        (before, from),
        (UP, UP),
        "the first strip has no length at its start"
    );
    let other = world.objects()[super::weapons::PER_TANK].world.translation();
    for axis in 0..3 {
        let sixth = UP[axis] + (other[axis] - UP[axis]) / 6;
        assert!((joint[axis] - sixth).abs() <= 32_768 + 1, "axis {axis}");
    }
    for (place, Stretch([before, from, _])) in bolts.iter().enumerate().skip(1) {
        let joined = bolts[..place]
            .iter()
            .any(|Stretch([_, earlier, joint])| (earlier, joint) == (before, from));
        assert!(joined, "stretch {place} carries on from an earlier one");
    }

    world.sim.objects[super::weapons::PER_TANK].owner = Some(Player::new(4));
    let before = world.sim.random.clone();
    world.local.bolts.clear();
    step(&mut world, &pack, shot);
    assert_eq!(world.bolts(), [], "owner 4's is spared as owner 0's is");
    assert_eq!(world.sim.random, before);

    world.sim.objects[super::weapons::PER_TANK].owner = Some(Player::new(1));
    step(&mut world, &pack, shot);
    assert_ne!(world.bolts(), []);
    world.step(&pack.tables());
    let made_again = world.bolts().len();
    world.sim.objects[shot].gone = true;
    world.step(&pack.tables());
    assert!(made_again >= 6 && world.bolts().is_empty());
}

#[test]
fn the_makers_start_the_picture_animations_of_their_projectiles() {
    let pack = Pack::round(&[]);
    let mut world = two_tanks(&pack, 3);
    for (n, picture) in [
        (3, Some(18)),
        (27, Some(21)),
        (37, Some(17)),
        (47, Some(70)),
        (1, None),
    ] {
        let number = ProjectileNumber::new(n).unwrap();
        let shot = world.make_shot(WEAPON, number, &pack.tables()).unwrap();
        let started = world.objects()[shot].picture();
        assert_eq!(started.map(|picture| picture.number), picture, "projectile {n}");
    }
}

#[test]
fn a_hunter_killer_that_lands_starts_its_count_of_60_and_tumbles_and_each_landing_makes_explosion_0() {
    let pack = pack();
    let mut world = two_tanks(&pack, 3);
    let shot = hunter_killer(&mut world, &pack);
    world.sim.objects[shot].flags.insert(Flags::STAYS_ALOFT);
    let explosions = |world: &World| world.effects().len();
    let before = explosions(&world);
    assert_eq!(
        world.land_shot(shot, record(&world, shot), &pack.trig),
        Some(true)
    );
    let landed = record(&world, shot);
    assert!(landed.timed);
    assert_eq!((landed.steps_left, landed.hunter_killer.flight), (60, 0));
    let flags = world.objects()[shot].flags();
    assert!(flags.contains(Flags::TUMBLES | Flags::DRAGGED) && !flags.contains(Flags::STAYS_ALOFT));
    assert_eq!(world.objects()[shot].turn().order, TurnOrder::Zxy);
    assert_eq!(explosions(&world), before + 1);
    let at = world.objects()[shot].matrix().translation();
    assert!(world.effects().iter().any(|(_, effect)| effect.position() == at));

    world.change_shot(shot, |shot| shot.steps_left = 20);
    assert_eq!(
        world.land_shot(shot, record(&world, shot), &pack.trig),
        Some(true)
    );
    assert_eq!(
        record(&world, shot).steps_left,
        20,
        "only the first landing starts the count"
    );
    assert_eq!(explosions(&world), before + 2);
}
