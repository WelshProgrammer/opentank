use tt_formats::objects::{Eras, WeaponNumber};
use tt_formats::testutil::eras_item;

use super::pull::LOOSE;
use super::*;
use crate::object::{PartBits, Side};
use crate::sound::ImpactRoutine;
use crate::sound::Sample;

/// How far above its wheels an engine sits and above its engine a weapon.
const ENGINE_UP: i32 = 70 * 256;
const WEAPON_UP: i32 = 35 * 256;

const WHEELS: u8 = 0;
const ENGINE: u8 = 1;
const WEAPON: u8 = 2;
const RADAR: u8 = 3;

/// The middle of the map, where every stack of these tests stands.
const AT: (i32, i32) = (3 * ONE, 3 * ONE);

fn pack() -> Pack {
    Pack::round(&[
        (0, [-100, -20, -90], [100, 60, 90]),
        (8, [-50, -10, -50], [50, 40, 50]),
        (11, [-30, 5, -30], [30, 25, 30]),
        (60, [-10, -8, -10], [10, 12, 10]),
    ])
}

/// Loose parts of `kinds` over the middle of flat ground, each at the height given with
/// it. Weapons are weapon 1, and every other part is number 0.
fn loose(pack: &Pack, kinds: &[(u8, i32)]) -> World {
    let parts: Vec<Vec<u8>> = kinds
        .iter()
        .map(|&(kind, y)| loose_part(LOOSE, [AT.0, y, AT.1], [0; 3], kind, u8::from(kind == WEAPON)))
        .collect();
    let parts: Vec<&[u8]> = parts.iter().map(Vec::as_slice).collect();
    world_of(map(|_, _| 2), &[(Array::LooseParts, &parts)], &[player(0)], pack).unwrap()
}

/// A tank of `kinds` at rest in the middle of flat ground, as objects 0 and up, and then a
/// loose part of kind `over` at `y`.
fn tank_and(pack: &Pack, kinds: &[u8], over: (u8, i32)) -> World {
    tank_of_power_and(pack, kinds, over, None)
}

/// [`tank_and`], with engine 0 of `power` when it is given, before the first step.
fn tank_of_power_and(pack: &Pack, kinds: &[u8], over: (u8, i32), power: Option<u8>) -> World {
    let parts: Vec<Vec<u8>> = kinds
        .iter()
        .map(|&kind| tanks::tank_part(kind, u8::from(kind == WEAPON)))
        .collect();
    let parts: Vec<&[u8]> = parts.iter().map(Vec::as_slice).collect();
    let count = u8::try_from(kinds.len()).unwrap();
    let record = tanks::tank([AT.0, REST, AT.1], [0; 3], count);
    let part = loose_part(
        LOOSE,
        [AT.0, over.1, AT.1],
        [0; 3],
        over.0,
        u8::from(over.0 == WEAPON),
    );
    let mut world = world_of(
        map(|_, _| 2),
        &[
            (Array::LooseParts, &[&part]),
            (Array::Tanks, &[&record]),
            (Array::TankParts, &parts),
        ],
        &[player(0)],
        pack,
    )
    .unwrap();
    if let Some(power) = power {
        world.sim.driving.engine_powers = vec![power];
    }
    still_stacks(&mut world);
    world.step(&pack.tables());
    world
}

pub(super) fn numbers<const N: usize>(indices: [usize; N]) -> [ObjectNumber; N] {
    indices.map(|index| ObjectNumber::new(index).unwrap())
}

#[test]
fn a_matrix_is_seen_through_the_objects_between_the_two() {
    let pack = pack();
    let world = tank_and(&pack, &[WHEELS, ENGINE], (WEAPON, REST + 3 * ONE));
    let trig = &pack.trig;
    let (weapon, tank, wheels, engine) = (0, 1, 2, 3);
    assert_eq!(
        world.seen(engine, None, trig),
        *world.objects()[engine].matrix(),
        "up through the tank to the world"
    );
    assert_eq!(
        world.seen(weapon, Some(engine), trig).translation(),
        [0, 3 * ONE - ENGINE_UP - 256, 0],
        "up to the top and down through the tank, less the low 8 bits a product drops"
    );
    assert_eq!(
        world.seen(engine, Some(weapon), trig).translation(),
        [0, ENGINE_UP - 3 * ONE - 256, 0]
    );
    assert_eq!(
        world.seen(engine, Some(tank), trig).translation(),
        [AT.0, REST + ENGINE_UP, AT.1],
        "the way up takes in the matrix of the tank it ends at"
    );
    assert_eq!(
        world.seen(engine, Some(wheels), trig).translation(),
        [AT.0, (REST + ENGINE_UP) / 256 * 256, AT.1],
        "and that of a parent the two share, with the low 8 bits dropped"
    );
    assert_eq!(
        world.seen(tank, Some(engine), trig).translation(),
        [0, -ENGINE_UP, 0],
        "down from an object above starts from nothing"
    );
}

#[test]
fn an_engine_that_falls_on_wheels_makes_a_tank_of_the_two() {
    let pack = pack();
    let tables = pack.tables();
    let mut world = loose(&pack, &[(WHEELS, REST), (ENGINE, REST + ENGINE_UP + ONE / 2)]);
    world.step(&tables);
    world.sim.objects[1].lift();
    let made = (0..20).find(|_| {
        world.step(&tables);
        world.objects().len() == 3
    });
    assert!(made.is_some(), "the engine comes down on the wheels");

    let [wheels, engine, tank] = world.objects() else {
        panic!("two parts and a tank");
    };
    assert_eq!(tank.kind(), Kind::Tank);
    assert_eq!(tank.parts(), numbers([0, 1]), "the lower part first");
    assert_eq!(tank.flags() & Flags::TANK, Flags::TANK);
    assert_eq!(tank.owner(), None);
    assert_eq!(tank.side(), Side::Anyone, "the side of the last part put on");
    assert_eq!(tank.weight(), Fixed(3 * ONE), "its own and that of both parts");
    assert_eq!(wheels.position(), [Fixed::ZERO; 3]);
    let [x, y, z] = engine.position().map(|part| part.0);
    assert!(
        x == 0 && z == 0 && y > ENGINE_UP,
        "the 32,768 a step the engine gains going on lifts it off the wheels in the same step"
    );
    assert_eq!(
        (tank.bounds().lowest[1].0, tank.bounds().highest[1].0),
        (-20 * 256, ENGINE_UP + 40 * 256),
        "the box is filled when the upper part goes on"
    );
    assert!(world.driver(ObjectNumber::new(2).unwrap()).is_some());

    for _ in 0..20 {
        world.step(&tables);
    }
    let tank = &world.objects()[2];
    assert!(!tank.is_aloft());
    assert_eq!(tank.position().map(|part| part.0), [AT.0, REST, AT.1]);
    let engine = &world.objects()[1];
    assert_eq!(
        (engine.position().map(|part| part.0), engine.velocity()[1]),
        ([0, ENGINE_UP, 0], Fixed::ZERO),
        "and it settles back on them"
    );
}

/// Whether the part at `upper`, set `up` above the part at `lower`, stacks on it.
fn stacks(world: &mut World, pack: &Pack, (upper, lower): (usize, usize), up: i32) -> bool {
    let [x, y, z] = world.objects()[lower].matrix().translation();
    let mut pose = world.sim.objects[upper].pose;
    pose.position = [x, y + up, z].map(Fixed);
    world.place(upper, pose, &pack.trig);
    world.stack(upper, lower, &pack.tables())
}

#[test]
fn two_loose_parts_start_a_tank_only_in_the_order_a_tank_is_built() {
    let pack = pack();
    let pair = |upper: u8, lower: u8| loose(&pack, &[(lower, REST), (upper, REST)]);

    let mut world = pair(ENGINE, WHEELS);
    assert!(!stacks(&mut world, &pack, (1, 0), 50 * 256), "not wholly above");
    assert!(stacks(&mut world, &pack, (1, 0), 52 * 256));
    let mut world = pair(ENGINE, WHEELS);
    let mut pose = world.sim.objects[1].pose;
    pose.position[1].0 += ENGINE_UP;
    world.place(1, pose, &pack.trig);
    assert!(world.stack(0, 1, &pack.tables()), "whichever of the two moved");
    assert_eq!(world.objects()[2].parts(), numbers([0, 1]));

    let mut world = pair(WEAPON, ENGINE);
    assert!(
        stacks(&mut world, &pack, (1, 0), ENGINE_UP),
        "a tank with no wheels"
    );
    for marked in [0, 1] {
        let mut world = pair(WEAPON, ENGINE);
        world.sim.objects[marked].marks.bits.insert(PartBits::STEER_WAIT);
        assert!(!stacks(&mut world, &pack, (1, 0), ENGINE_UP), "bit 0 of byte 62");
    }
    let mut world = pair(ENGINE, WHEELS);
    world.sim.objects[1].marks.bits.insert(PartBits::STEER_WAIT);
    assert!(
        stacks(&mut world, &pack, (1, 0), ENGINE_UP),
        "which an engine on wheels is not asked"
    );

    for (upper, lower) in [
        (WHEELS, ENGINE),
        (WEAPON, WHEELS),
        (ENGINE, ENGINE),
        (RADAR, ENGINE),
        (ENGINE, WEAPON),
    ] {
        let mut world = pair(upper, lower);
        assert!(!stacks(&mut world, &pack, (1, 0), ONE), "{upper} on {lower}");
        assert_eq!(world.objects().len(), 2);
    }
}

#[test]
fn two_parts_of_eras_that_differ_do_not_start_a_tank() {
    let mut pack = pack();
    pack.eras = Eras::parse(&eras_item(|kind, _| kind)).unwrap();
    let mut world = loose(&pack, &[(WHEELS, REST), (ENGINE, REST)]);
    assert!(!stacks(&mut world, &pack, (1, 0), ENGINE_UP));

    pack.eras = Eras::parse(&eras_item(|kind, _| if kind == ENGINE { 4 } else { 2 })).unwrap();
    let mut world = loose(&pack, &[(WHEELS, REST), (ENGINE, REST)]);
    assert!(
        !stacks(&mut world, &pack, (1, 0), ENGINE_UP),
        "the shared set is an era like any other"
    );
}

#[test]
fn a_loose_part_goes_on_top_of_a_tank_nobody_owns() {
    let pack = pack();
    let (loose, tank, engine) = (0, 1, 3);
    let on_top = |kinds: &[u8], over: u8, change: fn(&mut World)| {
        let mut world = tank_and(&pack, kinds, (over, REST + 3 * ONE));
        change(&mut world);
        let top = *world.objects()[tank].parts().last().unwrap();
        let stacked = stacks(&mut world, &pack, (loose, top.index()), ONE / 2);
        (stacked, world)
    };

    let (stacked, world) = on_top(&[WHEELS, ENGINE], WEAPON, |_| {});
    assert!(stacked);
    let (weapon, onto) = (&world.objects()[loose], &world.objects()[tank]);
    assert_eq!(onto.parts(), numbers([2, 3, 0]));
    assert_eq!(weapon.parent(), ObjectNumber::new(tank));
    assert_eq!(
        weapon.position().map(|part| part.0),
        [0, ENGINE_UP + WEAPON_UP, 0],
        "its model's lowest y on the engine's highest"
    );
    assert_eq!(onto.weight(), Fixed(4 * ONE));
    assert_eq!(onto.bounds().highest[1].0, ENGINE_UP + WEAPON_UP + 25 * 256);

    let (stacked, world) = on_top(&[WHEELS, ENGINE], RADAR, |_| {});
    assert!(stacked);
    assert_eq!(
        world.objects()[tank].owner(),
        Some(Player::new(0)),
        "the radar's player"
    );
    assert_eq!(world.objects()[tank].side(), Side::Player(Player::new(0)));
    assert_eq!(world.objects()[loose].colour(), Some(TeamColour::Entry(0)));

    let refused = |kinds: &[u8], over: u8, change: fn(&mut World)| !on_top(kinds, over, change).0;
    assert!(refused(&[WHEELS, ENGINE], WHEELS, |_| {}), "wheels go on nothing");
    assert!(
        refused(&[WHEELS, ENGINE, WEAPON], ENGINE, |_| {}),
        "an engine on a weapon"
    );
    assert!(
        refused(&[WHEELS, ENGINE, RADAR], WEAPON, |_| {}),
        "a tank with an owner"
    );
    let marked = |world: &mut World| world.sim.objects[0].marks.bits.insert(PartBits::STEER_WAIT);
    assert!(refused(&[WHEELS, ENGINE], WEAPON, marked), "bit 0 of byte 62");
    let marked = |world: &mut World| world.sim.objects[3].marks.bits.insert(PartBits::STEER_WAIT);
    assert!(refused(&[WHEELS, ENGINE], WEAPON, marked));

    let mut world = tank_and(&pack, &[WHEELS, ENGINE, WEAPON], (RADAR, REST + 3 * ONE));
    assert!(
        !stacks(&mut world, &pack, (loose, engine), ONE),
        "only the top part takes another"
    );
}

#[test]
fn a_tank_nobody_owns_takes_a_loose_part_of_the_era_of_the_part_put_on_it_last() {
    let (loose, tank) = (0, 1);
    let stacked = |era_of: fn(u8) -> u8| {
        let mut pack = pack();
        pack.eras = Eras::parse(&eras_item(|kind, _| era_of(kind))).unwrap();
        let mut world = tank_and(&pack, &[WHEELS, ENGINE], (WEAPON, REST + 3 * ONE));
        let top = *world.objects()[tank].parts().last().unwrap();
        let before = world.driver(ObjectNumber::new(tank).unwrap()).unwrap().era;
        (stacks(&mut world, &pack, (loose, top.index()), ONE / 2), before)
    };
    assert_eq!(
        stacked(|kind| if kind == WHEELS { 1 } else { 2 }),
        (true, Some(EraSet::Modern)),
        "the tank has the era of its engine, which went on after its wheels"
    );
    assert_eq!(
        stacked(|kind| if kind == ENGINE { 2 } else { 1 }),
        (false, Some(EraSet::Modern)),
        "a weapon of the wheels' era is not of the tank's"
    );
}

#[test]
fn a_part_that_does_not_stack_bounces_and_is_pushed_apart() {
    let pack = pack();
    let mut world = tank_and(&pack, &[WHEELS, ENGINE, RADAR], (WEAPON, REST + 3 * ONE));
    let (weapon, tank, radar) = (0, 1, 4);
    world.sim.objects[weapon].velocity = [0, -ONE / 4, 0].map(Fixed);
    world.hand_on([(weapon, weapon), (tank, radar)], &pack.tables());
    let [x, y, z] = world.objects()[weapon].velocity().map(|part| part.0);
    assert!(y > 6_553, "back up off the tank, and the push apart's lift: {y}");
    assert!((-6_553..=6_553).contains(&x) && (-6_553..=6_553).contains(&z));
    assert!(
        (x, z) != (0, 0),
        "pushed a random way from the spot the two share"
    );
    assert!(world.objects()[weapon].is_aloft());
    assert_eq!(world.objects()[weapon].parent(), None);
}

#[test]
fn a_bounce_harder_than_a_point_a_step_plays_the_sample_of_the_kind_of_the_part_it_hit() {
    let pack = pack();
    let at = |world: &World| {
        let [x, _, z] = world.objects()[0].world.translation();
        (Fixed(x), Fixed(z))
    };
    for (falling, heard) in [(ONE / 4, None), (2 * ONE, Some(Sample::DROP_ON_STONE))] {
        let mut world = tank_and(&pack, &[WHEELS, ENGINE, RADAR], (WEAPON, REST + 3 * ONE));
        world.sim.objects[0].velocity = [0, -falling, 0].map(Fixed);
        world.hand_on([(0, 0), (1, 4)], &pack.tables());
        let sounds: Vec<(Sample, Option<ImpactRoutine>, (Fixed, Fixed))> = world
            .sounds()
            .iter()
            .map(|sound| (sound.sample, sound.impact.map(|impact| impact.routine), sound.at))
            .collect();
        let expected: Vec<_> = heard
            .map(|sample| (sample, Some(ImpactRoutine::Bounce), at(&world)))
            .into_iter()
            .collect();
        assert_eq!(sounds, expected, "falling at {falling}");
    }
}

#[test]
fn a_part_put_on_plays_sample_27_where_it_is_but_a_radar_over_the_power_does_not() {
    const LOAD: u8 = 2;
    let pack = pack();
    let (loose, tank) = (0, 1);
    let heard = |world: &World| {
        let [x, _, z] = world.objects()[loose].matrix().translation();
        let at = (Fixed(x), Fixed(z));
        world
            .sounds()
            .iter()
            .filter(|sound| sound.sample == Sample::PART_FITTED)
            .map(|sound| sound.at == at)
            .collect::<Vec<_>>()
    };
    let mut world = tank_and(&pack, &[WHEELS, ENGINE], (WEAPON, REST + 3 * ONE));
    world.local.sounds.clear();
    let top = *world.objects()[tank].parts().last().unwrap();
    assert!(stacks(&mut world, &pack, (loose, top.index()), ONE / 2));
    assert_eq!(heard(&world), [true], "at the weapon's world position");

    let mut item = weapon_item(|_| USUAL_WEAPON);
    item[24 + 20] = LOAD;
    let pack = Pack {
        weapons: WeaponTable::parse(&item).unwrap(),
        ..pack
    };
    assert_eq!(
        pack.tables().weapons.get(WeaponNumber::new(1).unwrap()).load,
        LOAD
    );
    for (power, sample) in [(LOAD - 1, false), (LOAD, true)] {
        let mut world = tank_of_power_and(
            &pack,
            &[WHEELS, ENGINE, WEAPON],
            (RADAR, REST + 3 * ONE),
            Some(LOAD),
        );
        world.sim.driving.engine_powers = vec![power];
        assert_eq!(world.objects()[tank].parts().len(), 3);
        world.local.sounds.clear();
        let top = *world.objects()[tank].parts().last().unwrap();
        assert!(stacks(&mut world, &pack, (loose, top.index()), ONE / 2));
        assert_eq!(
            heard(&world) == [true],
            sample,
            "a power of {power} for a load of {LOAD}"
        );
    }
}
