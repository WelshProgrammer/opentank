use super::tanks::{tank, tank_part};
use tt_formats::objects::{ProjectileNumber, WeaponNumber};

use super::*;
use crate::animation::{AnimationNumber, Group, shared};
use crate::effect::Sort;
use crate::object::Side;
use crate::shot::Shot;
use crate::weapon::{Target, WeaponBits};

/// The objects of the first tank [`armed`] makes: the tank and its wheels, engine and
/// weapon. Each later tank takes the next four numbers.
pub(super) const TANK: usize = 0;
pub(super) const WEAPON: usize = 3;
pub(super) const PER_TANK: usize = 4;

/// A world of tanks on flat ground, each of wheels 0, engine 0 and the weapon given with
/// its place, on a pack of round trig tables. Tank k belongs to player k.
pub(super) fn armed(pack: &Pack, tanks: &[([i32; 3], u8)]) -> World {
    armed_among(pack, tanks, &[])
}

/// The same among terrain sprites, each given as its map point and its type.
pub(super) fn armed_among(pack: &Pack, tanks: &[([i32; 3], u8)], sprites: &[(u16, u16, u32)]) -> World {
    armed_on(map(|_, _| 0), pack, tanks, sprites)
}

/// The same on `map`.
pub(super) fn armed_on(
    map: Map,
    pack: &Pack,
    tanks: &[([i32; 3], u8)],
    sprites: &[(u16, u16, u32)],
) -> World {
    armed_with(map, pack, tanks, sprites, &[])
}

/// The same with the records of `others`, which are made after the tanks and the sprites.
pub(super) fn armed_with(
    map: Map,
    pack: &Pack,
    tanks: &[([i32; 3], u8)],
    sprites: &[(u16, u16, u32)],
    others: &[(Array, &[&[u8]])],
) -> World {
    built(map, pack, (tanks, false), sprites, others)
}

/// The same with a radar dish on each tank, which takes one number more.
pub(super) fn armed_with_radars(
    map: Map,
    pack: &Pack,
    tanks: &[([i32; 3], u8)],
    others: &[(Array, &[&[u8]])],
) -> World {
    built(map, pack, (tanks, true), &[], others)
}

fn built(
    map: Map,
    pack: &Pack,
    (tanks, radars): (&[([i32; 3], u8)], bool),
    sprites: &[(u16, u16, u32)],
    others: &[(Array, &[&[u8]])],
) -> World {
    use tt_formats::objects::{Engine, Wheel, WheelFlags};

    let sprites: Vec<Vec<u8>> = sprites.iter().map(|&(x, z, kind)| sprite(x, z, kind)).collect();
    let sprites: Vec<&[u8]> = sprites.iter().map(Vec::as_slice).collect();

    let count = if radars { 4 } else { 3 };
    let parts: Vec<Vec<u8>> = tanks
        .iter()
        .flat_map(|(_, weapon)| {
            let parts = [
                tank_part(0, 0),
                tank_part(1, 0),
                tank_part(2, *weapon),
                tank_part(3, 0),
            ];
            parts.into_iter().take(usize::from(count))
        })
        .collect();
    let parts: Vec<&[u8]> = parts.iter().map(Vec::as_slice).collect();
    let records: Vec<Vec<u8>> = tanks
        .iter()
        .map(|(place, _)| tank(*place, [0; 3], count))
        .collect();
    let records: Vec<&[u8]> = records.iter().map(Vec::as_slice).collect();
    let players: Vec<level::Player> = tanks.iter().map(|_| player(0)).collect();
    let mut arrays: Vec<(Array, &[&[u8]])> = vec![
        (Array::Tanks, &records),
        (Array::TankParts, &parts),
        (Array::TerrainSprites, &sprites),
    ];
    arrays.extend_from_slice(others);
    let mut world = world_of(map, &arrays, &players, pack).unwrap();
    let wheels = Wheel {
        flags: WheelFlags::empty(),
        speed: Fixed(ONE / 8),
        band_multipliers: [Fixed(ONE); 5],
        unread: [0; Wheel::UNREAD_BYTES],
    };
    let engine = Engine {
        power: 4,
        exhaust_points: Vec::new(),
    };
    world.open_ground(&[wheels; 25], &[engine]);
    let made = world.objects().iter().enumerate();
    let made: Vec<usize> = made
        .filter(|(_, object)| object.kind() == Kind::Tank)
        .map(|(index, _)| index)
        .collect();
    for (index, owner) in made.into_iter().zip(0..) {
        world.own(ObjectNumber::new(index).unwrap(), Player::new(owner));
    }
    world
}

/// The projectiles in the world, by their object numbers.
pub(super) fn shots(world: &World) -> Vec<(usize, Shot)> {
    let objects = world.objects().iter().enumerate();
    let shot = |(index, object): (usize, &Object)| match object.kind() {
        Kind::Shot(shot) if !object.is_gone() => Some((index, shot)),
        _ => None,
    };
    objects.filter_map(shot).collect()
}

/// Gives the weapon at `weapon` a place to aim at.
pub(super) fn aim_at(world: &mut World, weapon: usize, place: [i32; 3]) {
    let state = &mut world.sim.objects[weapon].weapon;
    state.new_target = Target::Place(place.map(Fixed));
    state.bits.insert(WeaponBits::NEW_TARGET);
}

/// What a weapon is doing: its own y angle, its bits, its envelope step and time left.
fn doing(world: &World, weapon: usize) -> (i16, WeaponBits, u8, u8) {
    let object = &world.objects()[weapon];
    let state = object.weapon();
    (object.turn().y, state.bits, state.step, state.time_left)
}

const EAST: [i32; 3] = [8 * ONE + ONE / 2, 0, 4 * ONE + ONE / 2];
const AIMED: WeaponBits = WeaponBits::HAS_TARGET.union(WeaponBits::AIM_SET);

/// A world of one tank with weapon `weapon`, whose own orders do not run, so that its
/// weapon keeps the target it is given.
fn one_weapon(pack: &Pack, weapon: u8) -> World {
    let mut world = armed(pack, &[(HERE, weapon)]);
    world.hold_still(ObjectNumber::new(TANK).unwrap());
    world
}

#[test]
fn a_weapon_turns_to_its_target_by_its_rate_and_fires_when_it_bears() {
    let pack = Pack::round(&[]);
    let tables = pack.tables();
    let mut world = one_weapon(&pack, 1);
    aim_at(&mut world, WEAPON, EAST);
    world.step(&tables);
    assert_eq!(
        doing(&world, WEAPON),
        (0, WeaponBits::HAS_TARGET, 0, 0),
        "the new target is taken"
    );
    world.step(&tables);
    assert_eq!(
        doing(&world, WEAPON),
        (114, AIMED, 0, 0),
        "a quarter turn to make, 10 degrees a step"
    );
    assert_eq!(world.objects()[WEAPON].weapon().aim, 1_024);
    for _ in 3..=9 {
        world.step(&tables);
    }
    assert_eq!(doing(&world, WEAPON), (912, AIMED, 0, 0));
    assert!(shots(&world).is_empty(), "20 degrees off: outside the arc of 10");

    world.step(&tables);
    let firing = AIMED | WeaponBits::FIRING;
    assert_eq!(
        doing(&world, WEAPON),
        (1_024, firing, 0, 0),
        "9 degrees off: it bears, fires on the tick and turns the rest of the way"
    );
    let [(shot, record)] = shots(&world)[..] else {
        panic!("one projectile");
    };
    assert_eq!(
        record,
        Shot {
            number: ProjectileNumber::new(1).unwrap(),
            multiplier: ONE,
            thrower: ObjectNumber::new(WEAPON),
            steps_left: 10,
            timed: true,
            extra: 0,
            hung: false,
            ..Shot::new(ProjectileNumber::new(1).unwrap())
        },
        "8 steps of flight at half a point a step and 3.5 more, cut to a whole number, less \
         the step it takes in the pass that made it, past the weapon's slot"
    );
    let [x, y, z] = world.objects()[shot].velocity().map(|part| part.0);
    assert!(
        x > 0 && y > 0 && x.abs() > 8 * z.abs(),
        "lobbed up and along, {x} {y} {z}"
    );
    assert!(world.sounds().is_empty(), "the weapon has no sound");

    let mut fired = Vec::new();
    for step in 11..=22 {
        let before = shots(&world).len();
        world.step(&tables);
        if doing(&world, WEAPON).1 == firing && doing(&world, WEAPON).2 == 0 {
            fired.push((step, shots(&world).len() > before.saturating_sub(1)));
        }
    }
    assert_eq!(
        fired,
        [(16, true), (22, true)],
        "a tick to fire, 3 to rest and one to end: every 6"
    );
}

#[test]
fn a_target_out_of_range_is_kept_and_not_aimed_at() {
    let pack = Pack::round(&[]);
    let tables = pack.tables();
    let mut world = one_weapon(&pack, 1);
    aim_at(&mut world, WEAPON, [13 * ONE, 0, 4 * ONE + ONE / 2]);
    for _ in 0..5 {
        world.step(&tables);
    }
    assert_eq!(
        doing(&world, WEAPON),
        (0, WeaponBits::HAS_TARGET, 0, 0),
        "past 8 map points"
    );
    aim_at(&mut world, WEAPON, [5 * ONE, 0, 4 * ONE + ONE / 2]);
    world.sim.objects[WEAPON]
        .weapon
        .bits
        .remove(WeaponBits::HAS_TARGET);
    for _ in 0..5 {
        world.step(&tables);
    }
    assert_eq!(
        doing(&world, WEAPON),
        (0, WeaponBits::HAS_TARGET, 0, 0),
        "nearer than 1"
    );
}

#[test]
fn a_burst_starts_the_weapons_two_animations_and_a_dropped_target_stops_them() {
    const BURST: AnimationNumber = AnimationNumber::new(Group::Medieval, 0);
    const TICK: AnimationNumber = AnimationNumber::new(Group::Medieval, 1);
    let mut item = weapon_item(|_| TestWeapon {
        flags: 0b110,
        ..USUAL_WEAPON
    });
    for weapon in item.as_chunks_mut::<24>().0 {
        weapon[14..16].copy_from_slice(&BURST.get().to_le_bytes());
        weapon[16..18].copy_from_slice(&TICK.get().to_le_bytes());
    }
    let pack = Pack {
        weapons: WeaponTable::parse(&item).unwrap(),
        envelopes: FireEnvelopeTable::parse(&fire_envelope_item(|_| vec![(false, 2), (true, 1)])).unwrap(),
        ..Pack::round(&[])
    };
    let tables = pack.tables();
    let mut world = one_weapon(&pack, 1);
    aim_at(&mut world, WEAPON, EAST);
    let mut seen = Vec::new();
    for _ in 0..40 {
        world.step(&tables);
        let number = world.objects()[WEAPON].animation.number();
        if seen.last() != Some(&number) {
            seen.push(number);
        }
        if !shots(&world).is_empty() {
            break;
        }
    }
    assert_eq!(
        seen,
        [None, Some(BURST), Some(TICK)],
        "the number at 14 as the burst starts, and the one at 16 on the tick that fires"
    );
    world.drop_target(WEAPON);
    let weapon = &world.objects()[WEAPON];
    assert_eq!(weapon.animation.number(), None);
    assert_eq!(weapon.model(), weapon.type_number(), "the model at rest again");
}

#[test]
fn a_weapon_with_no_target_swings_back_to_the_front_and_ends_its_burst() {
    let pack = Pack {
        envelopes: FireEnvelopeTable::parse(&fire_envelope_item(|_| vec![(true, 4), (false, 2)])).unwrap(),
        ..Pack::round(&[])
    };
    let tables = pack.tables();
    let mut world = one_weapon(&pack, 1);
    aim_at(&mut world, WEAPON, EAST);
    let made = |world: &World| shots(world).iter().filter(|(_, shot)| shot.timed).count();
    let steps = (1..40).find(|_| {
        world.step(&tables);
        made(&world) == 2
    });
    assert_eq!(steps, Some(11), "a firing step of 4 ticks fires on each");
    world.sim.objects[WEAPON]
        .weapon
        .bits
        .remove(WeaponBits::HAS_TARGET);
    world.step(&tables);
    assert_eq!(made(&world), 2, "no target: the burst skips to its last step");
    let (y, bits, step, left) = doing(&world, WEAPON);
    assert_eq!(
        (bits, step, left),
        (WeaponBits::FIRING | WeaponBits::AIM_SET, 1, 1)
    );
    assert_eq!(
        y,
        1_024 - 114,
        "and the weapon starts back to the front of the tank"
    );
    for _ in 0..12 {
        world.step(&tables);
    }
    assert_eq!(
        doing(&world, WEAPON),
        (4_096, WeaponBits::AIM_SET, 0, 0),
        "facing front a whole turn on: the last of the turn is added whole, in 12 bits"
    );
}

#[test]
fn the_flamethrower_and_the_lightning_rod_take_random_numbers_of_their_own() {
    let pack = Pack::round(&[]);
    let tables = pack.tables();
    let draws = |weapon: u8, firing: bool| {
        let mut world = armed(&pack, &[(HERE, weapon)]);
        world.sim.objects[TANK].owner = None;
        if firing {
            world.sim.objects[WEAPON].weapon.bits.insert(WeaponBits::FIRING);
        }
        let random = world.sim.random.clone();
        world.step(&tables);
        (1..20).find(|draws| super::wreck::drawn(random.clone(), *draws) == world.sim.random)
    };
    assert_eq!(draws(1, true), None);
    assert_eq!(draws(4, false), Some(1), "on a tank nobody owns too");
    assert_eq!(draws(27, false), None);
    assert_eq!(draws(27, true), Some(7), "a spark for each step of a burst");
}

/// What one firing of weapon `number` leaves: the projectiles as (number, steps left), and
/// the random numbers taken.
fn fired(number: u8) -> (Vec<(u8, u16)>, Option<usize>, World) {
    let pack = Pack::round(&[]);
    let tables = pack.tables();
    let mut world = one_weapon(&pack, number);
    world.step(&tables);
    let state = &mut world.sim.objects[WEAPON].weapon;
    state.target = Target::Place(EAST.map(Fixed));
    state.bits = WeaponBits::HAS_TARGET;
    let random = world.sim.random.clone();
    world.fire(TANK, WEAPON, WeaponNumber::new(number).unwrap(), &tables);
    let made = shots(&world)
        .iter()
        .map(|(_, shot)| (shot.number.get(), shot.steps_left))
        .collect();
    let draws = (0..40).find(|draws| super::wreck::drawn(random.clone(), *draws) == world.sim.random);
    (made, draws, world)
}

#[test]
fn each_weapon_fires_the_projectiles_of_its_row() {
    let (made, draws, _) = fired(3);
    assert_eq!(
        (made.len(), made[0].0, draws),
        (1, 3, Some(0)),
        "one, thrown straight at the place itself"
    );

    let (made, draws, _) = fired(22);
    assert_eq!(
        made.iter().map(|shot| shot.0).collect::<Vec<_>>(),
        [17, 17],
        "one from each side"
    );
    assert_eq!(draws, Some(6), "each aimed with three random numbers");

    let (made, draws, world) = fired(36);
    assert_eq!(made.len(), 4);
    assert!(
        made.iter()
            .all(|&(number, steps)| number == 27 && (40..60).contains(&steps)),
        "{made:?}"
    );
    assert_eq!(draws, Some(16), "three to aim each and one for its flight");
    let sides: Vec<Side> = shots(&world)
        .iter()
        .map(|(shot, _)| world.objects()[*shot].side())
        .collect();
    assert_eq!(sides, [Side::Anyone; 4]);

    let (made, draws, world) = fired(66);
    assert_eq!((made.as_slice(), draws), ([(57, 80)].as_slice(), Some(0)));
    let (shot, _) = shots(&world)[0];
    let object = &world.objects()[shot];
    assert_eq!(
        (object.strength(), object.flags().contains(Flags::INVULNERABLE)),
        (20, false)
    );

    let (made, draws, world) = fired(18);
    assert_eq!((made.len(), draws), (1, Some(0)));
    assert_eq!(world.shakes().running().len(), 1, "the tank's own ground shakes");

    assert_eq!(
        fired(20).1,
        Some(4),
        "one for where along the barrel, three to aim"
    );
    let (_, draws, mut world) = fired(4);
    assert_eq!(draws, Some(24), "three for each of a flame's eight hazes");
    let flame = |world: &World| {
        let mut models = world
            .effects()
            .iter()
            .filter(|(_, effect)| matches!(effect.sort, Sort::Model(_)));
        models
            .next()
            .map(|(_, effect)| (effect.model, effect.animation.number()))
    };
    assert_eq!(flame(&world), Some((822, Some(shared::FLAME))));
    world.step_pictures();
    assert_eq!(flame(&world), Some((823, Some(shared::FLAME))), "a model a step");
}

#[test]
fn the_weapons_with_effects_of_their_own_fire_the_projectiles_of_their_rows() {
    let of_sort = |world: &World, wanted: fn(&Sort) -> bool| {
        world
            .effects()
            .iter()
            .filter(|(_, effect)| wanted(&effect.sort))
            .count()
    };
    let (made, draws, world) = fired(7);
    assert_eq!(
        (made.as_slice(), draws),
        ([(7, 80)].as_slice(), Some(0)),
        "thrown with no aimer"
    );
    assert_eq!(of_sort(&world, |sort| matches!(sort, Sort::Smoke(1))), 1);
    let (shot, _) = shots(&world)[0];
    let ahead = world.objects()[shot].velocity();
    assert_eq!(
        ahead.map(|part| part.0),
        [0, 0, 32_768],
        "a tank at rest adds nothing to the push"
    );

    let (made, draws, world) = fired(8);
    assert_eq!((made[0].0, draws), (8, Some(3)));
    assert_eq!(of_sort(&world, |sort| matches!(sort, Sort::Explosion(0))), 1);

    let (made, draws, world) = fired(9);
    assert_eq!((made.len(), draws), (7, Some(0)));
    let looks: Vec<_> = shots(&world)
        .iter()
        .map(|(shot, _)| {
            let object = &world.objects()[*shot];
            (object.model() == object.type_number(), object.colour())
        })
        .collect();
    assert_eq!(
        looks,
        [(true, Some(TeamColour::Entry(126))); 7],
        "its own model in colour 126"
    );
    let across: Vec<i32> = shots(&world)
        .iter()
        .map(|(shot, _)| world.objects()[*shot].velocity()[2].0)
        .collect();
    assert!(
        across.windows(2).all(|pair| pair[0] != pair[1]),
        "fanned out: {across:?}"
    );
    assert_eq!(of_sort(&world, |sort| matches!(sort, Sort::Smoke(0))), 1);

    let (made, draws, world) = fired(39);
    assert_eq!((made[0].0, draws), (31, Some(0)));
    assert_eq!(world.shakes().running().len(), 1);
    assert_eq!(
        of_sort(&world, |sort| matches!(sort, Sort::Explosion(7) | Sort::Smoke(1))),
        2
    );

    let (made, draws, world) = fired(41);
    let cases = world
        .effects()
        .iter()
        .filter(|(_, effect)| effect.model == 330)
        .count();
    assert_eq!(made[0].0, 33);
    assert_eq!(
        draws,
        Some(if cases == 1 { 7 } else { 4 }),
        "three to aim, one to choose, three for a case"
    );

    let (made, draws, world) = fired(51);
    assert_eq!((made[0].0, draws), (37, Some(0)));
    assert_eq!(
        world
            .effects()
            .iter()
            .filter(|(_, effect)| effect.model == 470)
            .count(),
        1
    );

    let (made, draws, world) = fired(52);
    assert_eq!((made[0].0, draws), (38, Some(3)));
    let (shot, _) = shots(&world)[0];
    let turn = world.objects()[shot].turn();
    assert_eq!(turn.z, turn.y.wrapping_sub(512));
    assert_eq!(
        of_sort(&world, |sort| matches!(sort, Sort::Fading { change: 0, life: 1 })),
        1
    );

    let (made, draws, world) = fired(54);
    assert_eq!(
        (made[0].0, draws),
        (40, Some(0)),
        "aimed above the place with no random numbers"
    );
    assert_eq!(of_sort(&world, |sort| matches!(sort, Sort::Haze)), 1);

    let (made, draws, world) = fired(55);
    assert_eq!((made[0].0, draws), (41, Some(3)));
    assert_eq!(world.objects()[WEAPON].weapon.barrel, 1, "the next barrel");
    assert_eq!(of_sort(&world, |sort| matches!(sort, Sort::Explosion(2))), 1);

    let (made, draws, _) = fired(69);
    assert_eq!(made, [(47, 60); 5]);
    assert_eq!(draws, Some(15), "three to aim each");
}

#[test]
fn some_weapons_give_their_projectiles_a_drawing_value() {
    for (number, value) in [(9, 24_585), (34, 24_584), (41, 24_584), (52, 4), (54, 4), (3, 0)] {
        let (made, _, world) = fired(number);
        assert!(!made.is_empty(), "weapon {number} fires");
        for (shot, _) in shots(&world) {
            assert_eq!(
                world.objects()[shot].added_flags().bits(),
                value,
                "weapon {number}"
            );
        }
    }
}
