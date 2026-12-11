use tt_formats::objects::WheelFlags;

use super::*;
use crate::drive::DriveFlags;
use crate::effect::{EffectFlags, Sort};
use crate::machine::Machine;
use crate::object::{Bounds, Pickup, Side};
use tt_formats::pickup::PickupType;

/// A piece of a part-o-matic of `kind` whose box reaches `reach` along x and z and goes
/// from 0 up to `top`.
fn piece(kind: Kind, reach: i32, top: i32) -> Object {
    let bounds = Bounds {
        lowest: [-reach, 0, -reach].map(Fixed),
        highest: [reach, top, reach].map(Fixed),
    };
    Object {
        bounds,
        model_bounds: bounds,
        side: Side::Nobody,
        hit_bits: crate::object::HitBits::BY_POINT,
        ..Object::new(kind, Pose::NEW)
    }
}

/// A tank of player 0 and one of player 1 as objects 0 and 3, each of wheels and an engine,
/// and then a part-o-matic of player 0 as object 6 with its ring, its hopper and its funnel as
/// objects 7 to 9, and a pickup of `kind` as object 10.
pub(super) fn machine_world(kind: PickupType) -> (Pack, World) {
    let places = [[2 * ONE, REST, 2 * ONE], [6 * ONE, REST, 2 * ONE]];
    let (pack, mut world) = tanks::driving_world_of(WheelFlags::GROUNDED, |_, _| 2, &places);
    world.own(ObjectNumber::new(3).unwrap(), Player::new(1));
    let tables = pack.tables();
    let pieces = [
        piece(Kind::Ring, ONE, ONE / 2),
        piece(Kind::Hopper, ONE / 2, ONE),
        piece(Kind::Funnel, ONE / 2, ONE),
    ];
    let at = (Fixed(4 * ONE), Fixed(6 * ONE), 3_072);
    let machine = world.make_machine(Machine::default(), at, pieces, Vec::new(), tables.trig);
    assert_eq!(machine, ObjectNumber::new(MACHINE));
    for (piece, strength) in [(HOPPER, 100), (FUNNEL, -2_000), (RING, 0)] {
        world.sim.objects[piece].strength = strength;
    }
    let pickup = Pickup {
        kind,
        steps_left: None,
        armed: false,
    };
    let pose = Pose {
        position: [2 * ONE, REST, 6 * ONE].map(Fixed),
        ..Pose::NEW
    };
    let pickup = Object {
        flags: Flags::PICKUP,
        ..Object::new(Kind::Pickup(pickup), pose)
    };
    assert_eq!(world.add(pickup, tables.trig), ObjectNumber::new(DROPPED));
    (pack, world)
}

pub(super) const HOPPER: usize = 6;
pub(super) const RING: usize = 7;
pub(super) const FUNNEL: usize = 8;
pub(super) const MACHINE: usize = 9;
const DROPPED: usize = 10;

fn drop_in(world: &mut World, pack: &Pack, piece: usize) {
    world.hand_on([(DROPPED, DROPPED), (MACHINE, piece)], &pack.tables());
}

#[test]
fn a_freeze_pickup_in_the_part_o_matic_stops_every_enemy_tank_for_600_steps() {
    let (pack, mut world) = machine_world(PickupType::Freeze);
    drop_in(&mut world, &pack, HOPPER);
    assert!(
        world.objects()[DROPPED].flags().contains(Flags::DESTROYED),
        "unarmed and still used up"
    );
    let flashing = |world: &World, index: usize| {
        let object = &world.objects()[index];
        (
            object.flags().contains(Flags::FLASHING),
            object.flash(),
            object.shade_row(),
        )
    };
    assert_eq!(
        flashing(&world, 4),
        (true, 600, Some(1)),
        "each part of the enemy tank"
    );
    assert_eq!(flashing(&world, 5), (true, 600, Some(1)));
    assert_eq!(
        flashing(&world, 3),
        (false, 0, None),
        "the tank itself does not flash"
    );
    assert_eq!(
        flashing(&world, 1),
        (false, 0, None),
        "nor the machine's owner's tank"
    );
    let waiting = DriveFlags::WAITING | DriveFlags::HALTED;
    let enemy = world.driver_at(3).unwrap();
    assert_eq!((enemy.wait, enemy.flags & waiting), (600, waiting));
    assert_eq!(world.driver_at(0).unwrap().wait, 0);

    for _ in 0..576 {
        world.step(&pack.tables());
    }
    assert_eq!(
        flashing(&world, 4),
        (true, 24, Some(0)),
        "under 25 the shade row blinks"
    );
    world.step(&pack.tables());
    assert_eq!(flashing(&world, 4), (true, 23, Some(1)));
    for _ in 0..23 {
        world.step(&pack.tables());
    }
    assert_eq!(flashing(&world, 4), (false, 0, Some(0)));
    let enemy = world.driver_at(3).unwrap();
    assert_eq!(
        (enemy.wait, enemy.flags & waiting),
        (0, waiting),
        "the wait has run down"
    );
    world.step(&pack.tables());
    assert!(
        !world.driver_at(3).unwrap().flags.intersects(waiting),
        "and the step after ends it"
    );
}

#[test]
fn a_parto_health_mends_the_part_o_matics_pieces_and_a_parto_frenzy_starts_the_frenzy() {
    let (pack, mut world) = machine_world(PickupType::PartoHealth);
    drop_in(&mut world, &pack, HOPPER);
    assert!(world.objects()[DROPPED].flags().contains(Flags::DESTROYED));
    assert_eq!(
        [HOPPER, FUNNEL, RING].map(|piece| world.objects()[piece].strength()),
        [6_144, -464, 6_144],
        "1,536 more, and the full 6,144 once that is above 1,024"
    );
    assert_eq!(
        world.objects()[MACHINE].strength(),
        -464,
        "the least of the three"
    );

    let (pack, mut world) = machine_world(PickupType::PartoFrenzy);
    drop_in(&mut world, &pack, HOPPER);
    assert!(world.objects()[DROPPED].flags().contains(Flags::DESTROYED));
    let Kind::Machine(record) = world.objects()[MACHINE].kind() else {
        panic!("the machine");
    };
    assert_eq!((record.count, record.in_frenzy(), record.speed), (360, true, 8));

    let (pack, mut world) = machine_world(PickupType::SlowDown);
    drop_in(&mut world, &pack, HOPPER);
    assert!(
        world.objects()[DROPPED].flags().contains(Flags::DESTROYED),
        "any type is used up"
    );
    assert!(!world.objects()[4].flags().contains(Flags::FLASHING));
}

#[test]
fn a_pickup_bounces_off_the_holder_and_is_pushed_away_by_the_ring() {
    let (pack, mut world) = machine_world(PickupType::Freeze);
    drop_in(&mut world, &pack, MACHINE);
    let pickup = &world.objects()[DROPPED];
    assert!(
        !pickup.flags().contains(Flags::DESTROYED),
        "only the hopper takes a pickup"
    );
    assert!(pickup.is_aloft(), "the bounce");

    drop_in(&mut world, &pack, RING);
    let pickup = &world.objects()[DROPPED];
    assert!(!pickup.flags().contains(Flags::DESTROYED));
    assert_eq!(
        pickup.velocity().map(|part| part.0),
        [-ONE / 2, (REST - GROUND) / 4 + 16_384, 0],
        "half of the vector from the ring's middle over its length of 2, and 16,384 up"
    );
}

/// The samples of bank 4 started since the sounds were last cleared, with their x and z.
fn placed(world: &World, index: usize) -> (Fixed, Fixed) {
    let [x, _, z] = world.objects()[index].position();
    (x, z)
}

#[test]
fn the_three_part_o_matic_types_play_their_samples_in_the_part_o_matic() {
    let played = [
        (PickupType::PartoFrenzy, 80, MACHINE),
        (PickupType::Freeze, 85, MACHINE),
        (PickupType::PartoHealth, 81, DROPPED),
    ];
    for (kind, sample, at) in played {
        let (pack, mut world) = machine_world(kind);
        world.local.sounds.clear();
        drop_in(&mut world, &pack, HOPPER);
        assert_eq!(samples_at(&world), [(sample, placed(&world, at))], "{kind:?}");
    }
    let (pack, mut world) = machine_world(PickupType::SlowDown);
    world.local.sounds.clear();
    drop_in(&mut world, &pack, HOPPER);
    assert_eq!(samples_at(&world), [], "any other type is used up in silence");
}

#[test]
fn a_parto_shield_is_used_up_with_a_debug_line_and_a_type_past_11_with_a_warning() {
    use tt_formats::testutil::logged;

    let (pack, mut world) = machine_world(PickupType::PartoShield);
    let ((), logs) = logged(|| drop_in(&mut world, &pack, HOPPER));
    assert!(world.objects()[DROPPED].flags().contains(Flags::DESTROYED));
    let lines: Vec<_> = logs.iter().map(|log| (log.level, log.field("message"))).collect();
    assert_eq!(
        lines,
        [(
            tracing::Level::DEBUG,
            Some("The pickup type ID: 6 (PartoShield) was called and does nothing")
        )]
    );

    let (pack, mut world) = machine_world(PickupType::from(12));
    let ((), logs) = logged(|| drop_in(&mut world, &pack, HOPPER));
    assert!(world.objects()[DROPPED].flags().contains(Flags::DESTROYED));
    let lines: Vec<_> = logs.iter().map(|log| (log.level, log.field("message"))).collect();
    assert_eq!(
        lines,
        [(
            tracing::Level::WARN,
            Some("An unknown pickup type ID: 12 was called but is not implemented")
        )]
    );
}

#[test]
fn a_freeze_pickup_makes_a_growing_flash_at_the_part_o_matic() {
    let (pack, mut world) = machine_world(PickupType::Freeze);
    let before = world.effects().len();
    drop_in(&mut world, &pack, HOPPER);
    assert_eq!(world.effects().len(), before + 1);
    let (_, flash) = world
        .effects()
        .iter()
        .find(|(_, effect)| effect.model == 677)
        .expect("the flash");
    assert_eq!(flash.position(), world.objects()[MACHINE].world.translation());
    assert_eq!((flash.drawing, flash.shade_row), (16_393, 1));
    assert!(flash.flags.contains(EffectFlags::KEPT_OUT_OF_VIEW));
    let Sort::Model(model) = flash.sort else {
        panic!("a model, and it is {:?}", flash.sort);
    };
    assert_eq!((model.life, model.fade), (0, 1));
    assert_eq!(model.growth.map(|growth| growth.rate), Some(98_304));
}
