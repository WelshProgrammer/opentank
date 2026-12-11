use tt_formats::objects::ObjectClass;

use super::pull::switch;
use super::*;
use crate::drive::power::{PowerUps, Rank, Timed};
use crate::effect::Sort;
use crate::object::{PartBits, PartMarks, Pickup};
use tt_formats::pickup::PickupType;

/// The tank, its four parts and the first pickup, by object.
const TANK: usize = 0;
const WHEELS: usize = 1;
const PARTS: [usize; 4] = [1, 2, 3, 4];
const PICKUP: usize = 5;

/// A tank of player `owner` at rest at (3, 3) as objects 0 to 4, wheels, an engine, a weapon
/// and a radar dish, and a pickup of each of `kinds` in the air, the first as object 5.
fn tank_and_pickups(owner: u8, kinds: &[(u8, [i32; 3])]) -> (Pack, World) {
    let pack = tanks::tank_pack();
    let parts = [
        tanks::tank_part(0, 0),
        tanks::tank_part(1, 0),
        tanks::tank_part(2, 1),
        tanks::tank_part(3, owner),
    ];
    let parts: Vec<&[u8]> = parts.iter().map(Vec::as_slice).collect();
    let record = tanks::tank([3 * ONE, REST, 3 * ONE], [0; 3], 4);
    let pickups: Vec<Vec<u8>> = kinds
        .iter()
        .map(|(kind, place)| tanks::placed_pickup(*kind, *place))
        .collect();
    let pickups: Vec<&[u8]> = pickups.iter().map(Vec::as_slice).collect();
    let mut world = world_of(
        map(|_, _| 2),
        &[
            (Array::Tanks, &[&record]),
            (Array::TankParts, &parts),
            (Array::Pickups, &pickups),
        ],
        &[player(0), player(0)],
        &pack,
    )
    .unwrap();
    world.step(&pack.tables());
    world.step(&pack.tables());
    (pack, world)
}

/// A tank of the keyboard player and one armed pickup of `kind` far from it.
fn armed(kind: u8) -> (Pack, World) {
    let (pack, mut world) = tank_and_pickups(0, &[(kind, [6 * ONE, 4 * ONE, 6 * ONE])]);
    world.arm(PICKUP);
    (pack, world)
}

fn touch(world: &mut World, pack: &Pack) {
    world.hand_on([(PICKUP, PICKUP), (TANK, WHEELS)], &pack.tables());
}

fn used_up(world: &World) -> bool {
    world.objects()[PICKUP].flags().contains(Flags::DESTROYED)
}

fn factors(world: &World) -> [i32; 4] {
    PARTS.map(|part| world.objects()[part].part_marks().factor.0)
}

fn rows(world: &World) -> [Option<u8>; 5] {
    [0, 1, 2, 3, 4].map(|index| world.objects()[index].shade_row())
}

#[test]
fn a_pickup_bounces_off_a_tank_until_it_has_been_armed() {
    let (pack, mut world) = tank_and_pickups(0, &[(4, [3 * ONE, REST + ONE, 3 * ONE + ONE / 2])]);
    assert_eq!(world.objects()[PICKUP].kind().class(), ObjectClass::Pickup);
    touch(&mut world, &pack);
    assert!(!used_up(&world));
    let bounced = &world.objects()[PICKUP];
    assert!(
        bounced.is_aloft() && bounced.velocity()[1].0 >= 6_553,
        "bounced and pushed apart"
    );
    assert_eq!(world.driver_at(TANK).unwrap().power.bits, PowerUps::empty());

    world.arm(PICKUP);
    touch(&mut world, &pack);
    assert!(used_up(&world));
    let power = world.driver_at(TANK).unwrap().power;
    assert_eq!(
        (power.bits, power.steps_left(Timed::PowerUp)),
        (PowerUps::POWER_UP, 400)
    );
    assert_eq!(rows(&world), [Some(3); 5], "shade row 3 on the whole tank");
    let number = ObjectNumber::new(TANK).unwrap();
    assert_eq!(world.shot_strength(number), Some(3 * ONE));
}

#[test]
fn the_types_that_do_nothing_to_a_tank_bounce_armed_or_not() {
    for kind in [3, 5, 6, 9] {
        let (pack, mut world) = armed(kind);
        touch(&mut world, &pack);
        assert!(!used_up(&world), "type {kind}");
        assert_eq!(world.driver_at(TANK).unwrap().power.bits, PowerUps::empty());
    }
}

#[test]
fn a_parto_shield_on_a_tank_is_logged_at_debug_and_a_type_past_11_is_warned_of() {
    use tt_formats::testutil::logged;

    let expected = [
        (
            PickupType::PartoShield,
            tracing::Level::DEBUG,
            "The pickup type ID: 6 (PartoShield) was called and does nothing",
        ),
        (
            PickupType::Other(12),
            tracing::Level::WARN,
            "An unknown pickup type ID: 12 was called but is not implemented",
        ),
    ];
    for (kind, level, message) in expected {
        let (pack, mut world) = armed(0);
        world.sim.objects[PICKUP].kind = Kind::Pickup(Pickup {
            kind,
            steps_left: None,
            armed: true,
        });
        let ((), logs) = logged(|| touch(&mut world, &pack));
        assert!(!used_up(&world), "{kind:?} bounces");
        let lines: Vec<_> = logs.iter().map(|log| (log.level, log.field("message"))).collect();
        assert_eq!(lines, [(level, Some(message))], "{kind:?}");
    }
}

#[test]
fn a_slowing_pickup_halves_the_wheels_and_weapons_for_400_steps() {
    let (pack, mut world) = armed(0);
    touch(&mut world, &pack);
    assert!(used_up(&world));
    assert_eq!(factors(&world), [ONE / 2, ONE, ONE / 2, ONE]);
    assert_eq!(rows(&world), [Some(4); 5]);
    let power = world.driver_at(TANK).unwrap().power;
    assert_eq!(
        (power.bits, power.steps_left(Timed::Slowed)),
        (PowerUps::SLOWED, 400)
    );

    steps(&mut world, &pack, 400);
    let power = world.driver_at(TANK).unwrap().power;
    assert_eq!(
        (power.bits, power.steps_left(Timed::Slowed)),
        (PowerUps::SLOWED, 0)
    );
    assert_eq!(factors(&world), [ONE / 2, ONE, ONE / 2, ONE]);
    steps(&mut world, &pack, 1);
    assert_eq!(world.driver_at(TANK).unwrap().power.bits, PowerUps::empty());
    assert_eq!(
        factors(&world),
        [ONE; 4],
        "the step that finds the count at 0 ends it"
    );
    assert_eq!(rows(&world), [Some(0); 5]);
}

#[test]
fn a_repair_gives_every_part_its_types_strength_and_type_11_ends_what_slows_the_tank() {
    let (pack, mut world) = armed(1);
    for part in PARTS {
        world.sim.objects[part].strength = 7;
    }
    touch(&mut world, &pack);
    assert!(used_up(&world));
    assert_eq!(
        PARTS.map(|part| world.objects()[part].strength()),
        [FULL_STRENGTH; 4]
    );
    assert_eq!(world.driver_at(TANK).unwrap().power.bits, PowerUps::empty());

    let (pack, mut world) = armed(11);
    world.sim.objects[WHEELS].strength = 7;
    let driver = world.driver_at(TANK).unwrap();
    driver.power.start(Timed::Slowed);
    driver.power.start(Timed::Ceasefire);
    driver.power.start(Timed::PowerUp);
    driver.power.bits.insert(PowerUps::MUDDY);
    world.sim.objects[WHEELS].marks.factor = Fixed(ONE / 2);
    touch(&mut world, &pack);
    assert_eq!(world.objects()[WHEELS].strength(), FULL_STRENGTH);
    assert!(world.driver_at(TANK).unwrap().power.bits.contains(PowerUps::CURE));

    steps(&mut world, &pack, 1);
    let power = world.driver_at(TANK).unwrap().power;
    assert_eq!(
        power.bits,
        PowerUps::SLOWED | PowerUps::CEASEFIRE | PowerUps::POWER_UP,
        "bits 3 and 4 go at once"
    );
    assert_eq!(
        Timed::ALL.map(|timed| power.steps_left(timed)),
        [0, 399, 0],
        "and the counts of bits 1 and 2, with bit 0's left alone"
    );
    steps(&mut world, &pack, 1);
    assert_eq!(world.driver_at(TANK).unwrap().power.bits, PowerUps::POWER_UP);
    assert_eq!(
        factors(&world)[0],
        ONE,
        "the wheels get their speed back as bit 1 ends"
    );
}

#[test]
fn a_shield_pickup_shields_every_part_and_a_ceasefire_runs_400_steps() {
    let (pack, mut world) = armed(7);
    touch(&mut world, &pack);
    for part in PARTS {
        let marks = world.objects()[part].part_marks();
        assert!(marks.bits.contains(PartBits::SHIELDED));
        assert_eq!(marks.shield, 1_024);
    }
    steps(&mut world, &pack, 3);
    assert!(
        world.objects()[WHEELS]
            .part_marks()
            .bits
            .contains(PartBits::SHIELDED),
        "nothing but hits ends a shield"
    );

    let (pack, mut world) = armed(8);
    touch(&mut world, &pack);
    let power = world.driver_at(TANK).unwrap().power;
    assert_eq!(
        (power.bits, power.steps_left(Timed::Ceasefire)),
        (PowerUps::CEASEFIRE, 400)
    );
    assert_eq!(rows(&world), [None; 5], "no shade until the timer runs");
    steps(&mut world, &pack, 1);
    assert_eq!(rows(&world), [Some(3); 5]);
}

#[test]
fn a_rank_goes_up_and_down_by_pickup_and_a_tank_nobody_owns_loses_its_rank() {
    let (pack, mut world) = armed(2);
    touch(&mut world, &pack);
    assert_eq!(world.driver_at(TANK).unwrap().rank.rank, 1);
    let number = ObjectNumber::new(TANK).unwrap();
    assert_eq!(world.shot_strength(number), Some(68_812));

    let (pack, mut world) = armed(10);
    world.driver_at(TANK).unwrap().rank.set(1);
    touch(&mut world, &pack);
    assert_eq!(world.driver_at(TANK).unwrap().rank.rank, 0);
    touch(&mut world, &pack);
    assert_eq!(world.driver_at(TANK).unwrap().rank.rank, 0, "no lower than 0");

    world.driver_at(TANK).unwrap().rank = Rank {
        rank: 4,
        kills: 1,
        count: 2,
    };
    steps(&mut world, &pack, 5);
    assert_eq!(
        world.driver_at(TANK).unwrap().rank.rank,
        4,
        "a tank with an owner keeps it"
    );
    world.sim.objects[TANK].owner = Some(Player::new(255));
    steps(&mut world, &pack, 2);
    assert_eq!(
        world.driver_at(TANK).unwrap().rank.rank,
        4,
        "while the count runs down"
    );
    steps(&mut world, &pack, 1);
    assert_eq!(world.driver_at(TANK).unwrap().rank, Rank::default());
}

#[test]
fn a_timed_pickup_blinks_under_100_and_is_destroyed_at_0() {
    let (_pack, mut world) = tank_and_pickups(0, &[(4, [6 * ONE, 4 * ONE, 6 * ONE])]);
    let timed = |world: &mut World, steps_left: u16| {
        world.sim.objects[PICKUP].kind = Kind::Pickup(Pickup {
            kind: PickupType::TripleDamage,
            steps_left: Some(steps_left),
            armed: false,
        });
        world.step_pickup(PICKUP);
        let object = &world.objects()[PICKUP];
        (object.is_hidden(), object.flags().contains(Flags::DESTROYED))
    };
    assert_eq!(timed(&mut world, 101), (false, false), "100 is not under 100");
    assert_eq!(timed(&mut world, 100), (false, false), "99 is odd");
    assert_eq!(timed(&mut world, 99), (true, false), "98 is even");
    assert_eq!(timed(&mut world, 1), (true, false));
    assert_eq!(timed(&mut world, 0), (false, true));

    let mut record = tanks::placed_pickup(4, [6 * ONE, 4 * ONE, 6 * ONE]);
    record[4] = 1;
    let pack = Pack::new(&[]);
    let mut world = world_of(map(|_, _| 2), &[(Array::Pickups, &[&record])], &[], &pack).unwrap();
    let Kind::Pickup(made) = world.objects()[0].kind() else {
        panic!("a pickup");
    };
    assert_eq!(
        made.steps_left,
        Some(0),
        "bit 0 of byte 4 of the record makes it timed"
    );
    world.step(&pack.tables());
    assert!(world.objects()[0].is_gone());
}

/// The velocity one step of drifting gives a pickup of `kind` that starts at rest over
/// (`x`, `z`) from the tank, with half the way from it to the tank across the ground.
fn drift(kind: u8, (x, z): (i32, i32), change: impl Fn(&mut World)) -> ([i32; 3], [i32; 3]) {
    let over = [3 * ONE + x, REST + 3 * ONE, 3 * ONE + z];
    let (_pack, mut world) = tank_and_pickups(0, &[(kind, over)]);
    change(&mut world);
    world.sim.objects[PICKUP].velocity = [Fixed::ZERO; 3];
    let tank = world.objects()[TANK].matrix().translation();
    let [at_x, _, at_z] = world.objects()[PICKUP].matrix().translation();
    world.step_pickup(PICKUP);
    let velocity = world.objects()[PICKUP].velocity().map(|part| part.0);
    (velocity, [(tank[0] - at_x) / 2, 0, (tank[2] - at_z) / 2])
}

#[test]
fn a_falling_pickup_drifts_onto_the_keyboard_players_nearest_tank() {
    let (velocity, half) = drift(4, (ONE, -ONE / 2), |_| {});
    assert_eq!(
        velocity, half,
        "half the way across the ground, added to its velocity"
    );
    assert!(half[0] != 0 && half[2] != 0);
    for kind in [3, 5, 6, 9] {
        assert_eq!(
            drift(kind, (ONE, -ONE / 2), |_| {}).0,
            [0; 3],
            "type {kind} does not drift"
        );
    }
    assert_eq!(
        drift(4, (0, 0), |_| {}).0,
        [0; 3],
        "a tank straight under it draws nothing"
    );
    assert_eq!(drift(4, (4 * ONE, 0), |_| {}).0, [0; 3], "too far");
    let landed = |world: &mut World| world.sim.objects[PICKUP].aloft = false;
    assert_eq!(drift(4, (ONE, -ONE / 2), landed).0, [0; 3], "only in the air");
    let theirs = |world: &mut World| world.sim.objects[TANK].owner = Some(Player::new(1));
    assert_eq!(
        drift(4, (ONE, -ONE / 2), theirs).0,
        [0; 3],
        "another player's tank"
    );
}

#[test]
fn a_pickup_is_armed_by_the_magnets_first_pull_and_on_the_carrier() {
    let pack = Pack::new(&[
        (349, [-300, -100, -300], [300, 150, 300]),
        (348, [-50, -220, -60], [50, 30, 60]),
    ]);
    let pickup = tanks::placed_pickup(4, [5 * ONE, GROUND + ONE, 3 * ONE]);
    let record = crane(5 * ONE, 3 * ONE, 0);
    let arrays: [(Array, &[&[u8]]); 2] = [(Array::Cranes, &[&record]), (Array::Pickups, &[&pickup])];
    let mut world = world_of(map(|_, _| 2), &arrays, &[player(0)], &pack).unwrap();
    let is_armed = |world: &World| {
        matches!(
            world.objects()[4].kind(),
            Kind::Pickup(Pickup { armed: true, .. })
        )
    };
    steps(&mut world, &pack, 3);
    assert!(!is_armed(&world));
    switch(&mut world);
    steps(&mut world, &pack, 2);
    assert_eq!(world.magnet_target(Player::new(0)), ObjectNumber::new(4));
    assert!(is_armed(&world), "after the pull");

    let mut world = world_of(map(|_, _| 2), &arrays, &[player(0)], &pack).unwrap();
    let (carrier, pickup) = (ObjectNumber::new(0).unwrap(), ObjectNumber::new(4).unwrap());
    assert_eq!(world.objects()[0].kind(), Kind::Carrier);
    world.attach(pickup, carrier);
    world.step_pickup(pickup.index());
    assert!(is_armed(&world), "hanging from the carrier");
}

#[test]
fn a_pickup_bounces_off_what_is_no_tank_and_is_pushed_apart_from_kinds_30_to_33() {
    use crate::hit::rules::{Handler, PickupHit};

    assert_eq!(
        Handler::of(ObjectClass::Pickup, ObjectClass::Wall),
        Handler::Pickup
    );
    assert_eq!(
        Handler::of(ObjectClass::Pickup, ObjectClass::Pickup),
        Handler::Pickup
    );
    assert_eq!(PickupHit::of(ObjectClass::Receiver), PickupHit::PushApart);
    assert_eq!(PickupHit::of(ObjectClass::ReceiverCore), PickupHit::PushApart);
    assert_eq!(PickupHit::of(ObjectClass::TurretHolder), PickupHit::Bounce);
    assert_eq!(PickupHit::of(ObjectClass::Crate), PickupHit::Bounce);

    let over = [6 * ONE, REST + ONE, 6 * ONE];
    let beside = [6 * ONE + ONE / 2, REST + ONE, 6 * ONE];
    let (pack, mut world) = tank_and_pickups(0, &[(4, over), (4, beside)]);
    world.arm(PICKUP);
    world.hand_on([(PICKUP, PICKUP), (PICKUP + 1, PICKUP + 1)], &pack.tables());
    assert!(!used_up(&world), "two pickups bounce");
    let [x, ..] = world.objects()[PICKUP].velocity().map(|part| part.0);
    let [other_x, ..] = world.objects()[PICKUP + 1].velocity().map(|part| part.0);
    assert!(x < 0 || other_x > 0, "apart along x: {x}, {other_x}");
}

#[test]
fn the_makers_mark_a_part_of_another_era_to_run_out() {
    let pack = tanks::tank_pack();
    let parts = [tanks::tank_part(0, 0), tanks::tank_part(1, 0)];
    let parts: Vec<&[u8]> = parts.iter().map(Vec::as_slice).collect();
    let record = tanks::tank([3 * ONE, REST, 3 * ONE], [0; 3], 2);
    let mut loose = loose_part(Flags::empty(), [6 * ONE, REST, 6 * ONE], [0; 3], 0, 0);
    loose[4] = 0b1001;
    let arrays: [(Array, &[&[u8]]); 3] = [
        (Array::LooseParts, &[&loose]),
        (Array::Tanks, &[&record]),
        (Array::TankParts, &parts),
    ];
    let marks = |players: &[level::Player]| {
        let world = world_of(map(|_, _| 2), &arrays, players, &pack).unwrap();
        [0, 2, 3].map(|index| world.objects()[index].part_marks())
    };
    let byte_4 = PartBits::STEER_WAIT | PartBits::NO_STEER;
    assert_eq!(
        marks(&[player(0)]),
        [
            PartMarks {
                bits: byte_4,
                ..PartMarks::NEW
            },
            PartMarks {
                steps_left: 600,
                ..PartMarks::NEW
            },
            PartMarks {
                steps_left: 600,
                ..PartMarks::NEW
            }
        ],
        "the keyboard player's era, and a loose part takes byte 4 of its record as byte 62; \
         a part put on a tank has its count set to 600 whatever its bits"
    );
    let other_era = [
        PartMarks {
            bits: byte_4,
            ..PartMarks::RUNNING_OUT
        },
        PartMarks::RUNNING_OUT,
        PartMarks::RUNNING_OUT,
    ];
    assert_eq!(
        marks(&[player(2)]),
        other_era,
        "the count is left even where the bit is not"
    );
    assert_eq!(marks(&[]), other_era, "and with no player at the keyboard");
    assert_eq!(PartMarks::RUNNING_OUT.steps_left, 600);
    assert!(PartMarks::RUNNING_OUT.bits.contains(PartBits::RUNS_OUT));
}

fn world_in(setting: Setting, arrays: &[(Array, &[&[u8]])], players: &[level::Player], pack: &Pack) -> World {
    let section = object_section(arrays);
    let objects = Objects::parse(&section).unwrap();
    World::new(
        map(|_, _| 2),
        &Water::default(),
        &objects,
        players,
        &pack.tables(),
        setting,
    )
    .unwrap()
}

#[test]
fn a_standard_game_makes_each_part_of_another_era_at_half_strength() {
    let pack = tanks::tank_pack();
    let parts = [tanks::tank_part(0, 0), tanks::tank_part(1, 0)];
    let parts: Vec<&[u8]> = parts.iter().map(Vec::as_slice).collect();
    let record = tanks::tank([3 * ONE, REST, 3 * ONE], [0; 3], 2);
    let loose = loose_part(Flags::empty(), [6 * ONE, REST, 6 * ONE], [0; 3], 0, 0);
    let arrays: [(Array, &[&[u8]]); 3] = [
        (Array::LooseParts, &[&loose]),
        (Array::Tanks, &[&record]),
        (Array::TankParts, &parts),
    ];
    let strengths = |setting: Setting, era: u8| {
        let world = world_in(setting, &arrays, &[player(era)], &pack);
        let built = create::loose_part(&world, Part::new(0, 0).unwrap(), &pack.tables()).unwrap();
        let made = [0, 2, 3].map(|index| world.objects()[index].strength);
        [made[0], made[1], made[2], built.strength]
    };
    let full = [FULL_STRENGTH; 4];
    assert_eq!(strengths(Setting::Tough, 2), full, "a tough game halves nothing");
    assert_eq!(
        strengths(Setting::Standard, 0),
        full,
        "nor does a standard one for the keyboard player's era"
    );
    assert_eq!(
        strengths(Setting::Standard, 2),
        [FULL_STRENGTH >> 1; 4],
        "a loose part, a tank's parts and a part built later are all halved"
    );
}

#[test]
fn a_power_up_puts_a_mark_over_the_tank_that_lasts_as_long_as_it_does() {
    let (pack, mut world) = armed(4);
    touch(&mut world, &pack);
    let mark = world
        .driver_at(TANK)
        .unwrap()
        .power
        .mark(Timed::PowerUp)
        .expect("a mark");
    let effect = world.sim.effects.get(mark).unwrap();
    assert_eq!(effect.model, 884);
    assert!(effect.no_shadow && effect.picture.is_some());
    let Sort::Model(model) = effect.sort else {
        panic!("a model");
    };
    let last = *world.objects()[TANK].parts().last().unwrap();
    assert_eq!((model.life, model.follows), (400, Some(last)));
    let growth = model.growth.unwrap();
    assert_eq!(growth.matrix.translation(), [0, 131_072, 65_536]);

    world.sim.objects[TANK].owner = Some(Player::new(255));
    steps(&mut world, &pack, 1);
    assert_eq!(
        world.driver_at(TANK).unwrap().power.mark(Timed::PowerUp),
        None,
        "nobody's tank"
    );
    world.sim.objects[TANK].owner = Some(Player::new(0));
    steps(&mut world, &pack, 1);
    let again = world
        .driver_at(TANK)
        .unwrap()
        .power
        .mark(Timed::PowerUp)
        .expect("made again");
    let Sort::Model(model) = world.sim.effects.get(again).unwrap().sort else {
        panic!("a model");
    };
    assert_eq!(model.life, 398, "for the steps left");
    steps(&mut world, &pack, 399);
    assert_eq!(world.driver_at(TANK).unwrap().power.mark(Timed::PowerUp), None);
}

/// The samples of bank 4 the world has started since the sounds were last cleared.
#[test]
fn types_0_1_4_8_and_11_play_sample_86_where_the_pickup_is_as_they_are_used() {
    for kind in [0, 1, 2, 4, 7, 8, 10, 11] {
        let (pack, mut world) = armed(kind);
        world.local.sounds.clear();
        let [x, _, z] = world.objects()[PICKUP].position();
        touch(&mut world, &pack);
        let heard = samples_at(&world).contains(&(86, (x, z)));
        assert_eq!(heard, [0, 1, 4, 8, 11].contains(&kind), "type {kind}");
    }
    let (pack, mut world) = tank_and_pickups(0, &[(0, [6 * ONE, 4 * ONE, 6 * ONE])]);
    world.local.sounds.clear();
    touch(&mut world, &pack);
    assert_eq!(samples_at(&world), [], "an unarmed pickup bounces in silence");
}

#[test]
fn a_change_of_rank_plays_83_or_84_at_a_keyboard_players_tank() {
    let at = |world: &World| {
        let [x, _, z] = world.objects()[TANK].world.translation();
        (Fixed(x), Fixed(z))
    };
    let (pack, mut world) = armed(2);
    world.local.sounds.clear();
    touch(&mut world, &pack);
    assert_eq!(samples_at(&world), [(83, at(&world))]);

    let (pack, mut world) = armed(2);
    world.driver_at(TANK).unwrap().rank.set(5);
    world.local.sounds.clear();
    touch(&mut world, &pack);
    assert_eq!(samples_at(&world), [], "no rank above 5 and no sample");

    let (pack, mut world) = armed(10);
    world.driver_at(TANK).unwrap().rank.set(1);
    world.local.sounds.clear();
    touch(&mut world, &pack);
    assert_eq!(samples_at(&world), [(84, at(&world))]);

    let (pack, mut world) = armed(2);
    world.sim.objects[TANK].owner = Some(Player::new(1));
    world.local.sounds.clear();
    touch(&mut world, &pack);
    assert_eq!(world.driver_at(TANK).unwrap().rank.rank, 1);
    assert_eq!(samples_at(&world), [], "another player's tank");
}

#[test]
fn a_chosen_tank_shows_its_new_rank_on_its_radar() {
    let radar = PARTS[3];
    let marker = |world: &World| world.objects()[radar].marker().animation();
    let (pack, mut world) = armed(2);
    touch(&mut world, &pack);
    assert_eq!(marker(&world), None, "a tank that is not chosen");

    let (pack, mut world) = armed(2);
    world.choose_tank(ObjectNumber::new(TANK).unwrap());
    assert_eq!(marker(&world), Some(44));
    touch(&mut world, &pack);
    assert_eq!(marker(&world), Some(45), "44 plus the new rank");

    let (pack, mut world) = armed(2);
    world.driver_at(TANK).unwrap().rank.set(5);
    world.choose_tank(ObjectNumber::new(TANK).unwrap());
    world.sim.objects[radar].marker.end();
    touch(&mut world, &pack);
    assert_eq!(marker(&world), None, "no change of rank at 5");
}
