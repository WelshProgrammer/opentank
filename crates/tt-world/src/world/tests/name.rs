use super::pointing::{BOXES, OTHER, PART, TANK, fly_to, pointed};
use super::*;
use crate::local::input::Buttons;
use crate::machine::Sheep;
use crate::object::{Boulder, Pickup, TurretHolder};
use crate::world::Name;
use tt_formats::objects::Part;
use tt_formats::pickup::PickupType;

fn name(world: &mut World, kind: Kind) -> Option<Name> {
    world.sim.objects[PART].kind = kind;
    world.name_of(ObjectNumber::new(PART).unwrap())
}

fn part(world: &mut World, kind: u8, number: u8) -> Option<Name> {
    name(world, Kind::Part(Part::new(kind, number).unwrap()))
}

#[test]
fn a_parts_name_comes_from_its_kind_and_number() {
    let pack = Pack::round(&BOXES);
    let (mut world, _) = pointed(&pack);
    let shared = |numbers: &[u8]| numbers.iter().map(|n| Some(Name::Shared(*n))).collect::<Vec<_>>();
    let wheels: Vec<_> = [0, 1, 6, 2, 3, 14, 21, 22, 24]
        .map(|n| part(&mut world, 0, n))
        .to_vec();
    assert_eq!(wheels, shared(&[0, 1, 2, 3, 4, 5, 0, 3, 5]));
    let engines: Vec<_> = [0, 4, 11, 12].map(|n| part(&mut world, 1, n)).to_vec();
    assert_eq!(engines, shared(&[8, 9, 10, 36]));
    let weapon = |era, index| Some(Name::Weapon { era, index });
    assert_eq!(part(&mut world, 2, 8), weapon(0, 0));
    assert_eq!(part(&mut world, 2, 9), weapon(0, 6));
    assert_eq!(part(&mut world, 2, 21), weapon(1, 2));
    assert_eq!(part(&mut world, 2, 39), weapon(2, 3));
    assert_eq!(part(&mut world, 2, 59), weapon(3, 6));
    assert_eq!(part(&mut world, 2, 64), Some(Name::Shared(37)));
    assert_eq!(part(&mut world, 2, 70), Some(Name::Shared(43)));
    assert_eq!(part(&mut world, 2, 5), None, "a weapon no list names");
    assert_eq!(part(&mut world, 3, LOCAL_PLAYER.raw()), Some(Name::Shared(6)));
    assert_eq!(part(&mut world, 3, 1), Some(Name::Shared(7)));
}

#[test]
fn other_kinds_are_named_by_owner_record_or_kind() {
    let pack = Pack::round(&BOXES);
    let (mut world, _) = pointed(&pack);
    let of = |world: &World, index: usize| world.name_of(ObjectNumber::new(index).unwrap());
    assert_eq!(of(&world, TANK), Some(Name::Shared(33)));
    assert_eq!(of(&world, OTHER), Some(Name::Shared(34)));
    world.sim.objects[OTHER].owner = Some(NO_OWNER);
    assert_eq!(of(&world, OTHER), None, "nobody's tank");

    assert_eq!(
        name(&mut world, Kind::Boulder(Boulder::new(1))),
        Some(Name::Shared(16))
    );
    let sheep = |blackness, energy| {
        Kind::Sheep(Sheep {
            blackness,
            energy,
            ..Sheep::default()
        })
    };
    let sheep: Vec<_> = [(32_767, 5), (3, 0), (0, 0), (0, 7)]
        .map(|(word, energy)| name(&mut world, sheep(word, energy)))
        .to_vec();
    assert_eq!(sheep, [14, 13, 12, 11].map(|n| Some(Name::Shared(n))));
    let pickup = |kind| {
        Kind::Pickup(Pickup {
            kind,
            steps_left: None,
            armed: false,
        })
    };
    assert_eq!(
        name(&mut world, pickup(PickupType::SlowDown)),
        Some(Name::Shared(23))
    );
    assert_eq!(name(&mut world, pickup(PickupType::PartoShield)), None);
    assert_eq!(
        name(&mut world, pickup(PickupType::RepairAll)),
        Some(Name::Shared(20))
    );
    assert_eq!(name(&mut world, Kind::Funnel), Some(Name::Shared(30)));
    assert_eq!(name(&mut world, Kind::Crate), Some(Name::Shared(44)));
    let holder = Kind::TurretHolder(TurretHolder::default());
    assert_eq!(name(&mut world, holder), Some(Name::Shared(45)));
    assert_eq!(name(&mut world, Kind::TurretBase), Some(Name::Shared(45)));
    assert_eq!(name(&mut world, Kind::Wall), None);
}

#[test]
fn the_name_shows_from_the_41st_frame_on_one_object_and_a_frame_without_a_step_restarts_it() {
    let pack = Pack::round(&BOXES);
    let (mut world, flyer) = pointed(&pack);
    let tables = pack.tables();
    let frame = |world: &mut World, step: bool| {
        if step {
            world.step_pointer(Buttons::empty(), &tables);
        }
        world.name_frame()
    };
    fly_to(&mut world, flyer, [12 * ONE, 0, 12 * ONE]);
    assert_eq!(frame(&mut world, true), None, "open ground");
    fly_to(&mut world, flyer, [4 * ONE + ONE / 2, 0, 4 * ONE + ONE / 2]);
    let shown: Vec<_> = (0..41).map(|_| frame(&mut world, true)).collect();
    assert_eq!(shown[..40], [None; 40]);
    assert_eq!(shown[40], Some(Name::Shared(33)));
    assert_eq!(frame(&mut world, true), Some(Name::Shared(33)));
    assert_eq!(frame(&mut world, false), None, "a pause");
    let shown: Vec<_> = (0..41).map(|_| frame(&mut world, true)).collect();
    assert_eq!(shown.iter().position(Option::is_some), Some(40), "counted again");
}
