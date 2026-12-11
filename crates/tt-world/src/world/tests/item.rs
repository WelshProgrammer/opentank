use super::machine::{Made, X, Z, machine_among, record};
use super::tanks::{tank, tank_part};
use super::*;
use crate::drive::DriveFlags;
use crate::effect::Routine;
use crate::order::{Action, Order};
use tt_formats::pickup::PickupType;

/// The part-o-matic of player 0 with a tank of player 0 `away` map points east of it in x,
/// carrying a resource block. Gives the machine, the tank and the block.
fn carrying(away: i32) -> (Made, usize, usize) {
    let parts = [tank_part(0, 0)];
    let parts: Vec<&[u8]> = parts.iter().map(Vec::as_slice).collect();
    let tank = tank([X + away * ONE, 0, Z], [0; 3], 1);
    let mut made = machine_among(
        &record(0, 1, &[]),
        &[(Array::Tanks, &[&tank]), (Array::TankParts, &parts)],
    );
    let trig = made.pack.trig.clone();
    let world = &mut made.world;
    let tank = world
        .objects()
        .iter()
        .position(|object| object.kind() == Kind::Tank)
        .unwrap();
    world.own(ObjectNumber::new(tank).unwrap(), Player::new(0));
    let at = world.sim.objects[tank].pose.position;
    let block = Object {
        flags: Flags::NEW | Flags::LOADED_BY_TANKS,
        model: TypeNumber::new(0),
        ..Object::new(
            Kind::Crate,
            Pose {
                position: at,
                ..Pose::NEW
            },
        )
    };
    let block = world.add(block, &trig).unwrap().index();
    assert!(world.load_cargo(block, tank, &trig));
    (made, tank, block)
}

fn steps(made: &mut Made, count: usize) {
    let tables = made.pack.tables();
    for _ in 0..count {
        made.world.step(&tables);
    }
}

#[test]
fn a_block_near_its_part_o_matic_is_delivered_on_the_20th_step_and_thrown_to_the_hopper() {
    let (mut made, tank, block) = carrying(4);
    let stock = made.record().stock;
    steps(&mut made, 19);
    assert_eq!(
        made.world.objects()[tank].cargo().len(),
        1,
        "carried for 19 steps"
    );
    steps(&mut made, 1);
    let driver = made.world.driver(ObjectNumber::new(tank).unwrap()).unwrap();
    assert!(driver.flags.contains(DriveFlags::ITEM_ASKED), "asked on the 20th");
    assert_eq!(driver.item_count, 20);
    steps(&mut made, 1);
    assert_eq!(made.world.objects()[tank].cargo().len(), 0);
    assert!(made.world.objects()[block].is_gone(), "swallowed");
    assert_eq!(made.record().stock, stock + 20);
    let mut thrown = made.world.effects().iter().map(|(_, effect)| effect);
    let thrown = thrown
        .find(|effect| effect.when_freed == Some(Routine::Thrown))
        .expect("the block is thrown");
    assert!(!thrown.flags.contains(crate::effect::EffectFlags::NO_GRAVITY));
    assert!(thrown.velocity[0] < 0, "west, toward the hopper");
}

#[test]
fn a_block_too_far_away_stays_carried_and_order_12_drops_anything_else() {
    let (mut made, tank, block) = carrying(11);
    steps(&mut made, 21);
    assert_eq!(made.world.objects()[tank].cargo().len(), 1, "11 map points away");
    let flags = made.world.driver(ObjectNumber::new(tank).unwrap()).unwrap().flags;
    assert!(!flags.intersects(DriveFlags::ITEM_ASKED | DriveFlags::USING_ITEM));

    made.world.sim.objects[block].kind = Kind::Pickup(crate::object::Pickup {
        kind: PickupType::SlowDown,
        steps_left: None,
        armed: false,
    });
    let order = Order {
        player: Player::new(0),
        object: u16::try_from(tank).unwrap(),
        action: Action::UseItem,
    };
    assert!(made.world.give(order));
    steps(&mut made, 2);
    assert_eq!(made.world.objects()[tank].cargo().len(), 0, "put down");
    assert!(!made.world.objects()[block].is_gone());
}

#[test]
fn a_move_to_an_object_drives_to_its_square_and_lasts_until_the_object_goes() {
    use tt_formats::objects::WheelFlags;

    let places = [[3 * ONE, 0, 3 * ONE], [7 * ONE + ONE / 2, 0, 5 * ONE + ONE / 2]];
    let (pack, mut world) = super::tanks::driving_world_of(WheelFlags::GROUNDED, |_, _| 0, &places);
    let tables = pack.tables();
    let mover = ObjectNumber::new(0).unwrap();
    let target = world
        .objects()
        .iter()
        .rposition(|object| object.kind() == Kind::Tank)
        .unwrap();
    let order = Order {
        player: Player::new(0),
        object: mover.raw(),
        action: Action::MoveToObject {
            target: u16::try_from(target).unwrap(),
            distance: 0,
        },
    };
    assert!(world.give(order));
    world.step(&tables);
    world.step(&tables);
    let [x, _, z] = world.objects()[target].matrix().translation();
    let route = world.route(mover).unwrap();
    assert_eq!((route.ring.nearest, route.ring.farthest), (262_144, 262_144));
    let corner = |value: i32| value / ONE * ONE;
    assert_eq!(
        route.place,
        (corner(x), corner(z)),
        "the corner of the object's square"
    );
    for _ in 0..120 {
        world.step(&tables);
    }
    let flags = world.driver(mover).unwrap().flags;
    assert!(flags.contains(DriveFlags::MOVING), "arriving does not end it");
    world.free(target, &tables);
    world.step(&tables);
    let flags = world.driver(mover).unwrap().flags;
    assert!(
        !flags.contains(DriveFlags::MOVING),
        "ended once the object is gone"
    );
}
