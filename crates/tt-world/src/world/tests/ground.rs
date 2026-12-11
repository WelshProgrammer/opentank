use tt_formats::level::{Bounds as PoolBounds, GridPosition, Pool};
use tt_formats::liquid::Liquid;

use super::*;
use crate::shake::Shake;
use crate::sound::{Impact, ImpactRoutine, Sample};

/// The flags of a loose thing the mover looks at when it has changed and tests against the
/// ground.
const LOOSE: Flags = Flags::MOVED_ON_CHANGE.union(Flags::GROUND_TESTED);

/// How far the bottom of [`USUAL_BOX`] is below its middle.
const LEAST: i32 = ONE / 4;

/// What gravity takes from a y velocity each step.
const FALL: i32 = 8_192;

/// One level of height.
const LEVEL: i32 = 12_612;

/// The place, velocity and footing of object 0 after each of `steps` steps.
fn trace(world: &mut World, pack: &Pack, steps: usize) -> Vec<([i32; 3], [i32; 3], bool)> {
    (0..steps)
        .map(|_| {
            world.step(&pack.tables());
            let object = &world.objects()[0];
            (
                object.position().map(|part| part.0),
                object.velocity().map(|part| part.0),
                object.is_aloft(),
            )
        })
        .collect()
}

fn one_part(map: Map, flags: Flags, position: [i32; 3], pack: &Pack) -> World {
    let part = loose_part(flags, position, [0; 3], 0, 0);
    world_of(map, &[(Array::LooseParts, &[&part])], &[], pack).unwrap()
}

#[test]
fn a_thing_left_in_the_air_falls_bounces_by_the_surfaces_share_and_settles() {
    let pack = Pack::new(&[]);
    let mut world = one_part(map(|_, _| 0), LOOSE, [3 * ONE, LEAST + ONE, 3 * ONE], &pack);
    let heights: Vec<(i32, i32, bool)> = trace(&mut world, &pack, 11)
        .into_iter()
        .map(|(place, velocity, aloft)| (place[1] - LEAST, velocity[1], aloft))
        .collect();
    assert_eq!(
        heights,
        [
            (ONE, 0, true),
            (ONE - FALL, -FALL, true),
            (ONE - 3 * FALL, -2 * FALL, true),
            (ONE - 6 * FALL, -3 * FALL, true),
            (0, 2 * FALL, true),
            (FALL, FALL, true),
            (FALL, 0, true),
            (0, -FALL, true),
            (0, FALL, true),
            (0, 0, false),
            (0, 0, false),
        ],
        "put in the air on the first step, landed with half its speed twice, then at rest"
    );
    world.step(&pack.tables());
    assert_eq!(world.objects()[0].flags(), LOOSE, "and no longer moved");
}

#[test]
fn a_landing_lists_the_sample_of_its_surface_with_the_speed_it_came_down_at() {
    let pack = Pack::new(&[]);
    let mut world = one_part(map(|_, _| 0), LOOSE, [3 * ONE, LEAST + ONE, 3 * ONE], &pack);
    let surface = world.map().ground_at(Fixed(3 * ONE), Fixed(3 * ONE)).surface;
    let sample = [
        Sample::DROP_ON_SAND,
        Sample::DROP_ON_GRASS,
        Sample::DROP_ON_DIRT,
        Sample::DROP_ON_STONE,
        Sample::DROP_ON_SNOW,
    ][usize::from(surface.unwrap().get())];
    let mut heard = Vec::new();
    for _ in 0..9 {
        world.step(&pack.tables());
        heard.extend(world.sounds().iter().map(|sound| (sound.sample, sound.impact)));
    }
    let landing = |falling: i32| {
        let impact = Impact {
            routine: ImpactRoutine::Surface,
            strength: Fixed(falling),
        };
        (sample, Some(impact))
    };
    assert_eq!(heard, [landing(4 * FALL), landing(2 * FALL)]);
}

#[test]
fn the_ground_test_runs_whichever_searches_bits_0_and_2_choose() {
    let pack = Pack::new(&[]);
    for bits in [
        HitBits::SEARCHES_ALL,
        HitBits::empty(),
        HitBits::FILED | HitBits::SEARCHES_ALL,
    ] {
        let mut world = one_part(map(|_, _| 2), LOOSE, [3 * ONE, 0, 3 * ONE], &pack);
        world.sim.objects[0].hit_bits = bits;
        let first = trace(&mut world, &pack, 1)[0];
        assert_eq!(first.0[1], 2 * LEVEL + LEAST, "{bits:?}");
    }
}

#[test]
fn lifting_a_thing_with_bit_20_puts_it_down_unless_bit_19_holds_it_up() {
    let lifted = |flags: Flags, aloft: bool| {
        let mut object = Object {
            flags,
            aloft,
            ..Object::new(Kind::Crate, Pose::NEW)
        };
        object.lift();
        object.aloft
    };
    assert!(lifted(Flags::empty(), false));
    assert!(!lifted(Flags::STAYS_DOWN, false));
    assert!(
        !lifted(Flags::STAYS_DOWN, true),
        "the off path of putting an object in the air"
    );
    assert!(lifted(Flags::STAYS_DOWN | Flags::STAYS_ALOFT, true));
}

#[test]
fn a_thing_with_bit_21_hangs_where_it_is_left() {
    let pack = Pack::new(&[]);
    let high = [3 * ONE, LEAST + ONE, 3 * ONE];
    let mut world = one_part(map(|_, _| 0), LOOSE | Flags::NO_GRAVITY, high, &pack);
    let last = trace(&mut world, &pack, 5).pop().unwrap();
    assert_eq!(last, (high, [0; 3], true));
}

#[test]
fn a_thing_sunk_into_the_ground_is_landed_on_it() {
    let pack = Pack::new(&[]);
    let mut world = one_part(map(|_, _| 2), LOOSE, [3 * ONE, 0, 3 * ONE], &pack);
    let first = trace(&mut world, &pack, 1)[0];
    assert_eq!(first, ([3 * ONE, 2 * LEVEL + LEAST, 3 * ONE], [0; 3], false));
    let unseen = LOOSE.difference(Flags::GROUND_TESTED);
    let mut world = one_part(map(|_, _| 2), unseen, [3 * ONE, 0, 3 * ONE], &pack);
    let first = trace(&mut world, &pack, 1)[0];
    assert_eq!(first.0, [3 * ONE, 0, 3 * ONE], "without bit 1 nothing tests it");
}

/// A map that rises a level for each point along x, with a part half way along the square
/// from x 3, where the ground is 3.5 levels up.
#[test]
fn a_thing_on_a_slope_slides_down_it_unless_the_surface_holds_it() {
    let flags = LOOSE | Flags::DRAGGED | Flags::STOPS_WHEN_SLOW;
    let at = [3 * ONE + ONE / 2, LEAST + LEVEL * 7 / 2, 3 * ONE];
    let mut pack = Pack::new(&[]);
    let mut world = one_part(map(|x, _| x), flags, at, &pack);
    let slid = trace(&mut world, &pack, 2);
    assert_eq!(
        slid[0].1,
        [-7_218, -1_989, 0],
        "the push of 7,914 and 2,181, less the drag of a quarter by the root of an eighth"
    );
    let (place, velocity, aloft) = slid[1];
    assert_eq!(velocity, [-13_300, -3_665, 0], "faster on the next step");
    assert_eq!(place[0], at[0] - 7_218 - 13_300);
    let ground = world.map().ground_at(Fixed(place[0]), Fixed(place[2])).height.0;
    assert_eq!(place[1], ground + LEAST, "kept on the ground as it goes");
    assert!(!aloft);

    pack.surfaces = SurfaceTable::parse(&surface_item(3 * ONE / 4, ONE / 2)).unwrap();
    let mut world = one_part(map(|x, _| x), flags, at, &pack);
    assert_eq!(
        trace(&mut world, &pack, 3),
        [(at, [0; 3], false); 3],
        "a drag of three quarters leaves it under 6,553, and bit 30 stops it"
    );
    let mut world = one_part(map(|x, _| x), flags | Flags::NO_SLOPE_PUSH, at, &pack);
    assert_eq!(trace(&mut world, &pack, 3), [(at, [0; 3], false); 3]);
}

#[test]
fn a_tank_with_no_parts_that_is_beaming_in_gets_bit_30_only_once_it_has_landed() {
    let pack = Pack::new(&[]);
    let none: &[&[u8]] = &[];
    let empty = tanks::tank([3 * ONE + ONE / 2, 0, 3 * ONE], [0; 3], 0);
    let mut world = world_of(
        map(|_, _| 0),
        &[(Array::Tanks, &[&empty]), (Array::TankParts, none)],
        &[player(0)],
        &pack,
    )
    .unwrap();
    let tank = ObjectNumber::new(0).unwrap();
    world.beam_in(tank);
    let slows = |world: &World| world.objects()[0].flags().contains(Flags::STOPS_WHEN_SLOW);
    trace(&mut world, &pack, 1);
    assert!(!slows(&world), "the mover leaves the bit alone");
    assert!(!world.is_beaming_in(0), "the landing ends the beaming in");
    trace(&mut world, &pack, 1);
    assert!(slows(&world));
}

#[test]
fn a_tank_beaming_in_high_up_spins_by_34_and_falls_less() {
    let pack = Pack::new(&[]);
    let none: &[&[u8]] = &[];
    let tank_at = |height: i32| tanks::tank([3 * ONE + ONE / 2, height * ONE, 3 * ONE], [0; 3], 0);
    let step = |height: i32, beaming: bool| {
        let tank = tank_at(height);
        let mut world = world_of(
            map(|_, _| 0),
            &[(Array::Tanks, &[&tank]), (Array::TankParts, none)],
            &[player(0)],
            &pack,
        )
        .unwrap();
        if beaming {
            world.beam_in(ObjectNumber::new(0).unwrap());
        }
        let [(_, velocity, _)] = trace(&mut world, &pack, 1).try_into().unwrap();
        (world.objects()[0].turn().y, velocity[1])
    };
    let (still, falling) = step(20, false);
    let (spun, slowed) = step(20, true);
    assert_eq!((still, spun), (0, 34));
    assert!(slowed > falling, "{slowed} against {falling}");
    assert_eq!(step(3, true), step(3, false), "within 4 map points of the ground");
}

#[test]
fn a_tank_with_no_parts_gets_bit_30_and_the_slopes_push() {
    let pack = Pack::new(&[]);
    let none: &[&[u8]] = &[];
    let empty = tanks::tank([3 * ONE + ONE / 2, 0, 3 * ONE], [0; 3], 0);
    let mut world = world_of(
        map(|x, _| x),
        &[(Array::Tanks, &[&empty]), (Array::TankParts, none)],
        &[player(0)],
        &pack,
    )
    .unwrap();
    assert!(!world.objects()[0].flags().contains(Flags::STOPS_WHEN_SLOW));
    let steps = trace(&mut world, &pack, 2);
    let (_, landed, aloft) = steps[0];
    assert_eq!(
        landed,
        [-1_092, 3_962, 0],
        "a new tank falls 8,192, and the slope gives back half of that along its normal"
    );
    assert!(!aloft);
    assert!(world.objects()[0].flags().contains(Flags::STOPS_WHEN_SLOW));
    let (_, pushed, _) = steps[1];
    assert_eq!(
        pushed,
        [-819 - 7_914, 2_972 - 2_181, 0],
        "the surface takes a quarter, then the push"
    );
}

#[test]
fn what_lies_under_a_place_is_a_liquid_at_its_level_the_ground_or_nothing() {
    let pack = Pack::new(&[]);
    let point = |x: u16, y: u16| GridPosition { x, y };
    let pool = Pool {
        link: -1,
        level: 5,
        beside: 0,
        bounds: PoolBounds {
            min_x: 1,
            max_x: 2,
            min_y: 1,
            max_y: 1,
        },
        liquid: Liquid::Acid,
        edges: vec![point(1, 1)],
        cells: vec![point(2, 1)],
    };
    let water = Water {
        piece_count: 0,
        systems: vec![vec![pool]],
    };
    let section = object_section(&[]);
    let objects = Objects::parse(&section).unwrap();
    let world = World::new(
        map(|x, _| x),
        &water,
        &objects,
        &[],
        &pack.tables(),
        Setting::Tough,
    )
    .unwrap();
    let height = |x: i32, z: i32| world.surface_height(Fixed(x), Fixed(z)).0;
    let half = ONE / 2;
    assert_eq!(height(ONE + half, ONE + half), 5 * LEVEL, "on the pool's edge");
    assert_eq!(height(2 * ONE, 2 * ONE - 1), 5 * LEVEL, "and in it, acid or not");
    assert_eq!(height(3 * ONE + half, ONE), LEVEL * 7 / 2, "the ground");
    assert_eq!(height(8 * ONE, 8 * ONE), 0, "the far edge reads an empty record");
    assert_eq!(height(-1, ONE), 0, "off the map");
    assert_eq!(height(ONE, 8 * ONE + 1), 0);

    let low_x_side = (3 * ONE + ONE * 10 / 32, 3 * ONE + ONE * 21 / 32);
    assert_eq!(
        world
            .map()
            .ground_at(Fixed(low_x_side.0), Fixed(low_x_side.1))
            .height
            .0,
        (3 * 32 + 11) * LEVEL / 32,
        "the ground routine takes the quadrant along the far z edge"
    );
    assert_eq!(
        height(low_x_side.0, low_x_side.1),
        (3 * 32 + 10) * LEVEL / 32,
        "and this one the quadrant along the low x edge"
    );
}

#[test]
fn a_mover_with_bit_2_finds_the_newest_live_object_it_touches() {
    let pack = Pack::new(&[]);
    let at = [3 * ONE, LEAST, 3 * ONE];
    let part = loose_part(Flags::HITS, at, [0; 3], 0, 0);
    let parts: [&[u8]; 3] = [&part, &part, &part];
    let mut world = world_of(map(|_, _| 0), &[(Array::LooseParts, &parts)], &[], &pack).unwrap();
    world.sim.objects[0].hit_bits = HitBits::SEARCHES_ALL;
    assert_eq!(
        world.look_through_all(0, &pack.trig).map(|(other, _)| other),
        Some(2)
    );
    world.sim.objects[2].flags.remove(Flags::HITS);
    assert_eq!(
        world.look_through_all(0, &pack.trig).map(|(other, _)| other),
        Some(1),
        "the touch wants bit 2 of the flags on both"
    );
    world.sim.objects[0].flags.remove(Flags::HITS);
    assert_eq!(world.look_through_all(0, &pack.trig), None);
}

#[test]
fn a_thing_with_bit_7_tumbles_only_once_a_frame_has_drawn_it_on_the_screen() {
    let pack = Pack::new(&[]);
    let high = [3 * ONE, LEAST + 4 * ONE, 3 * ONE];
    let mut world = one_part(map(|_, _| 0), LOOSE | Flags::TUMBLES, high, &pack);
    world.step(&pack.tables());
    assert!(
        !world.objects()[0].tumbles(),
        "a new object starts with the bit clear"
    );
    let made = world.objects()[0].made();
    world.note_drawn(&[(made, true)]);
    assert!(world.objects()[0].tumbles());
    world.sim.objects[0].aloft = false;
    world.sim.objects[0].flags.insert(Flags::TILTS);
    assert!(
        !world.objects()[0].tumbles(),
        "not on the ground when tilted to its slope"
    );
    world.sim.objects[0].flags.remove(Flags::TILTS);
    world.sim.objects[0].flags.insert(Flags::TOUCHED);
    assert!(!world.objects()[0].tumbles());
    world.sim.objects[0].flags.remove(Flags::TOUCHED);
    world.note_drawn(&[(made, false)]);
    assert!(
        !world.objects()[0].tumbles(),
        "nor once its model is off the picture"
    );
    world.note_drawn(&[]);
    assert!(
        !world.objects()[0].tumbles(),
        "a frame that leaves it out leaves the bit"
    );
}

#[test]
fn a_flyer_below_the_ground_lands_with_a_sound_and_shakes_it_in_the_future() {
    let pack = Pack::new(&[]);
    let record = crane(5 * ONE + ONE / 2, 3 * ONE, 0);
    let cranes: [(Array, &[&[u8]]); 1] = [(Array::Cranes, &[&record])];
    let landed = |era: u8| {
        let mut world = world_of(map(|_, _| 0), &cranes, &[player(era)], &pack).unwrap();
        let flyer = world.sim.cranes[0].flyer.index();
        let mut pose = world.sim.objects[flyer].pose;
        pose.position[1] = Fixed(-ONE);
        world.place(flyer, pose, pack.tables().trig);
        world.sim.objects[flyer].flags.insert(Flags::GROUND_TESTED);
        world.sim.objects[flyer].velocity[1] = Fixed(-FALL);
        world.ground_test(flyer, &pack.tables());
        let object = &world.objects()[flyer];
        assert!(object.flags.contains(Flags::TOUCHED));
        let bottom = object.position()[1].0 + object.bounds.lowest[1].0;
        assert_eq!(bottom, 0, "on the ground");
        (world.shakes().running().to_vec(), world.sounds().len())
    };
    assert_eq!(landed(2), (Vec::new(), 1), "landed with a sound and no shake");
    let shake = Shake {
        strength: 32,
        x: 5,
        z: 3,
    };
    assert_eq!(
        landed(3),
        (vec![shake], 1),
        "a shake of 32 at its own map point in the future"
    );
}
