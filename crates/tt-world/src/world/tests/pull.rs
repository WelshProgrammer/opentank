use super::*;
use crate::magnet;
use crate::object::{PartBits, PartMarks, Pose, Side};
use crate::order::{Action, Order};
use crate::sound::Sample;

/// The flags of the loose parts of these tests: `GROUND_TESTED`, `HITS`, `HELD_IN_MAP`,
/// `TUMBLES`, `TILTS`, `MOVED_ON_CHANGE`, `DRAGGED`, `STOPS_WHEN_SLOW`, and bit 25, which has no
/// name.
pub(super) const LOOSE: Flags = Flags::from_bits_retain(1_107_339_406);

/// A crane of player 0 over (5, 3) of flat ground and loose wheels at each of `places`.
pub(super) fn magnet_world(places: &[[i32; 3]]) -> (Pack, World) {
    let pack = Pack::new(&[
        (349, [-300, -100, -300], [300, 150, 300]),
        (348, [-50, -220, -60], [50, 30, 60]),
        (0, [-100, -20, -90], [100, 60, 90]),
    ]);
    let parts: Vec<Vec<u8>> = places
        .iter()
        .map(|place| loose_part(LOOSE, *place, [0; 3], 0, 0))
        .collect();
    let parts: Vec<&[u8]> = parts.iter().map(Vec::as_slice).collect();
    let record = crane(5 * ONE, 3 * ONE, 0);
    let world = world_of(
        map(|_, _| 2),
        &[(Array::LooseParts, &parts), (Array::Cranes, &[&record])],
        &[player(2)],
        &pack,
    )
    .unwrap();
    (pack, world)
}

pub(super) fn switch(world: &mut World) {
    assert!(world.give(Order {
        player: Player::new(0),
        object: 0,
        action: Action::SwitchMagnet,
    }));
}

/// The point under the magnet: the carrier's height less the magnet's reach, the 220 units
/// its box goes down.
pub(super) const POINT: [i32; 3] = [5 * ONE, GROUND + 504_480 - 220 * 256, 3 * ONE];

pub(super) fn place(world: &World, index: usize) -> [i32; 3] {
    world.objects()[index].position().map(|part| part.0)
}

#[test]
fn a_magnet_switched_on_pulls_the_nearest_part_below_it_up_to_the_point_under_it() {
    let near = [5 * ONE + ONE / 2, REST, 3 * ONE];
    let places = [[5 * ONE - ONE, REST, 3 * ONE], near, [ONE, REST, 6 * ONE]];
    let (pack, mut world) = magnet_world(&places);
    let tables = pack.tables();
    world.step(&tables);
    assert_eq!(
        world.magnet_target(Player::new(0)),
        None,
        "a magnet that is off looks for nothing"
    );

    switch(&mut world);
    world.step(&tables);
    assert_eq!(world.bolts(), [], "the step it is switched on it pulls nothing");
    let before = world.sim.random.clone();
    world.step(&tables);
    assert_eq!(world.magnet_target(Player::new(0)), ObjectNumber::new(1));
    let bolt = world.bolts();
    let crate::shot::Stretch([first, second, _]) = bolt[0];
    assert_eq!(
        (first, second),
        (POINT, POINT),
        "a bolt from the point to the part"
    );
    assert!(bolt.len() >= 4, "{} stretches", bolt.len());
    assert_ne!(world.sim.random, before, "which takes the world's random numbers");
    let pulled = magnet::pull(POINT, near);
    assert_eq!(pulled, [-ONE / 4, (POINT[1] - REST) / 2, 0]);
    assert_eq!(
        velocity(&world, 1),
        [-15_645, 203_706, 0],
        "half the way to the point, less gravity's 8,192 and the air's drag"
    );
    assert!(pulled[1] - 8_192 > 203_706);
    assert_eq!(place(&world, 1), [near[0] - 15_645, REST + 203_706, near[2]]);
    let part = &world.objects()[1];
    assert!(part.is_aloft());
    assert!(part.flags().contains(Flags::HIGHLIGHTED));
    assert_eq!(part.glow().pulse, 12, "a pulse of colour starts with the pull");
    assert_eq!(
        part.part_marks(),
        PartMarks {
            bits: PartBits::NO_STEER,
            steer_wait: 0,
            ..PartMarks::RUNNING_OUT
        },
        "with no player at the keyboard its maker left a count of 600, and its record's byte 4 took bit 4 away"
    );
    for other in [0, 2] {
        assert!(!world.objects()[other].is_aloft());
        assert_eq!(place(&world, other), places[other], "one target a player");
    }

    for _ in 0..4 {
        let [_, y, _] = place(&world, 1);
        world.step(&tables);
        assert!(place(&world, 1)[1] > y, "it rises on every step");
    }
    world.step(&tables);
    let stopped = [328_843, 444_809, 3 * ONE];
    assert_eq!(
        (velocity(&world, 1), place(&world, 1)),
        ([0; 3], stopped),
        "bit 30 stops it once the pull less gravity is under a tenth of a point"
    );
    assert!(world.objects()[1].is_aloft());
    world.step(&tables);
    assert!(
        place(&world, 1)[1] > stopped[1],
        "the magnet's material animation draws the point in, and the part after it"
    );
    assert_eq!(world.held(Player::new(0)), None);
    assert_eq!(
        place(&world, 3),
        [5 * ONE, GROUND + 504_480, 3 * ONE],
        "the carrier is not touched"
    );
    world.step(&tables);
    world.step(&tables);
    assert_eq!(
        world.held(Player::new(0)),
        ObjectNumber::new(1),
        "until the part touches the magnet and hangs"
    );
}

#[test]
fn a_magnet_switched_off_stops_its_target_and_lets_it_fall() {
    let (pack, mut world) = magnet_world(&[[5 * ONE, REST, 3 * ONE]]);
    let tables = pack.tables();
    switch(&mut world);
    for _ in 0..4 {
        world.step(&tables);
    }
    let [_, height, _] = place(&world, 0);
    assert!(velocity(&world, 0)[1] > 8_192 && height > 4 * ONE);

    switch(&mut world);
    world.step(&tables);
    world.step(&tables);
    assert_eq!(world.magnet_target(Player::new(0)), None);
    let part = &world.objects()[0];
    assert_eq!(
        part.part_marks().bits,
        PartBits::empty(),
        "bit 3 goes with the target"
    );
    assert!(part.is_aloft());
    assert_eq!(
        velocity(&world, 0),
        [0, -8_120, 0],
        "stopped, and then one step of gravity and the air's drag"
    );

    let landed = (0..200).find(|_| {
        world.step(&tables);
        let part = &world.objects()[0];
        !part.is_aloft() && part.velocity() == [Fixed::ZERO; 3]
    });
    assert!(landed.is_some(), "it bounces to rest");
    assert_eq!(place(&world, 0), [5 * ONE, REST, 3 * ONE]);
}

#[test]
fn a_target_that_changes_side_or_gains_a_parent_is_dropped() {
    let (pack, mut world) = magnet_world(&[[5 * ONE, REST, 3 * ONE], [ONE, REST, 6 * ONE]]);
    let tables = pack.tables();
    switch(&mut world);
    world.step(&tables);
    world.step(&tables);
    assert_eq!(world.magnet_target(Player::new(0)), ObjectNumber::new(0));

    world.sim.objects[0].side = Side::Player(Player::new(1));
    world.step(&tables);
    assert_eq!(world.magnet_target(Player::new(0)), None, "another player's now");
    world.step(&tables);
    assert_eq!(
        world.magnet_target(Player::new(0)),
        None,
        "and nothing else is in reach"
    );
    assert_eq!(world.objects()[0].part_marks().bits, PartBits::NO_STEER);

    let down = (0..200).find(|_| {
        world.step(&tables);
        !world.objects()[0].is_aloft()
    });
    assert!(
        down.is_some(),
        "dropped with the speed it had, it flies on and falls back"
    );
    world.sim.objects[0].side = Side::Player(Player::new(0));
    world.step(&tables);
    assert_eq!(
        world.magnet_target(Player::new(0)),
        ObjectNumber::new(0),
        "the magnet's own side"
    );
    world.sim.objects[0].parent = ObjectNumber::new(1);
    world.step(&tables);
    assert_eq!(world.magnet_target(Player::new(0)), None);
}

#[test]
fn of_two_objects_as_near_the_one_of_lower_number_is_chosen_and_height_does_not_count() {
    let level = |x: i32, y: i32| [5 * ONE + x, y, 3 * ONE];
    let places = [
        level(ONE, 9 * ONE),
        level(-ONE / 2, REST),
        level(ONE / 2, 5 * ONE),
        level(0, REST),
    ];
    let (pack, mut world) = magnet_world(&places);
    world.sim.objects[3].side = Side::Nobody;
    let tables = pack.tables();
    switch(&mut world);
    world.step(&tables);
    world.step(&tables);
    assert_eq!(
        world.magnet_target(Player::new(0)),
        ObjectNumber::new(1),
        "nobody's is passed over, and the first of the two half a point off is taken"
    );
    assert!(!world.objects()[3].is_aloft());
}

/// A crane of stone age player 0 over (5, 3) and tanks at `places`, each of wheels, an
/// engine and the radar of the player in `radars`.
pub(super) fn tanks_under_a_magnet(places: &[[i32; 3]], radars: &[u8]) -> (Pack, World) {
    let pack = Pack::new(&[
        (73, [-300, -100, -300], [300, 150, 300]),
        (71, [-50, -220, -60], [50, 30, 60]),
        (0, [-100, -20, -90], [100, 60, 90]),
        (8, [-50, -10, -50], [50, 40, 50]),
        (60, [-10, -8, -10], [10, 12, 10]),
    ]);
    let parts: Vec<Vec<u8>> = radars
        .iter()
        .flat_map(|&player| {
            [
                tanks::tank_part(0, 0),
                tanks::tank_part(1, 0),
                tanks::tank_part(3, player),
            ]
        })
        .collect();
    let parts: Vec<&[u8]> = parts.iter().map(Vec::as_slice).collect();
    let records: Vec<Vec<u8>> = places
        .iter()
        .map(|place| tanks::tank(*place, [0; 3], 3))
        .collect();
    let records: Vec<&[u8]> = records.iter().map(Vec::as_slice).collect();
    let record = crane(5 * ONE, 3 * ONE, 0);
    let world = world_of(
        map(|_, _| 2),
        &[
            (Array::Cranes, &[&record]),
            (Array::Tanks, &records),
            (Array::TankParts, &parts),
        ],
        &[player(0), player(0)],
        &pack,
    )
    .unwrap();
    (pack, world)
}

#[test]
fn a_tank_takes_its_last_parts_side_and_the_magnet_takes_the_top_part_off_its_own() {
    let rest = GROUND + 20 * 256;
    let places = [
        [5 * ONE - ONE / 4, rest, 3 * ONE],
        [5 * ONE + ONE / 2, rest, 3 * ONE],
    ];
    let (pack, mut world) = tanks_under_a_magnet(&places, &[1, 0]);
    still_stacks(&mut world);
    let tables = pack.tables();
    let [.., theirs, _, _, _, ours, _, _, radar] = world.objects() else {
        panic!("a crane and two tanks of three parts");
    };
    assert_eq!(
        [theirs.side(), ours.side(), radar.side()],
        [
            Side::Player(Player::new(1)),
            Side::Player(Player::new(0)),
            Side::Player(Player::new(0))
        ]
    );
    assert_eq!(world.objects()[5].side(), Side::Anyone, "wheels in a tank");
    let top = world.objects()[11].matrix().translation();
    let weight = world.objects()[8].weight();

    switch(&mut world);
    world.step(&tables);
    world.step(&tables);
    assert_eq!(
        world.magnet_target(Player::new(0)),
        ObjectNumber::new(11),
        "the nearer tank is another player's"
    );
    let [.., theirs, _, _, _, ours, _, _, radar] = world.objects() else {
        panic!("the same objects");
    };
    assert_eq!(theirs.parts().len(), 3);
    assert_eq!(ours.parts().len(), 2, "the radar has left the list");
    assert_eq!(
        ours.weight().0,
        weight.0 - radar.weight().0,
        "the part's weight comes off the tank's"
    );
    assert_eq!(
        ours.side(),
        Side::Anyone,
        "the side of the engine, now the last part"
    );
    assert_eq!(radar.parent(), None);
    assert!(radar.is_aloft());
    assert_eq!(
        radar.part_marks(),
        PartMarks {
            bits: PartBits::STEER_WAIT | PartBits::NO_STEER,
            steer_wait: 11,
            steps_left: 600,
            ..PartMarks::NEW
        },
        "taken off with a count of 12, which the part's own step, after the magnet's, took 1 from, \
         and the count of 600 its fitting left"
    );
    let risen = [top[0], top[1] + ONE / 2, top[2]];
    let moved = radar.velocity().map(|part| part.0);
    assert_eq!(
        radar.position().map(|part| part.0),
        [0, 1, 2].map(|axis| risen[axis] + moved[axis]),
        "from half a point above where it sat"
    );
    assert!(moved[1] > ONE);

    for _ in 0..12 {
        world.step(&tables);
    }
    assert_eq!(world.magnet_target(Player::new(0)), ObjectNumber::new(11));
    assert_eq!(world.objects()[8].parts().len(), 2, "one part at a time");
}

#[test]
fn a_tank_with_no_parts_is_left_alone_and_is_no_target() {
    let (pack, mut world) = tanks_under_a_magnet(&[], &[]);
    let bare = Object {
        side: Side::Anyone,
        ..Object::new(
            Kind::Tank,
            Pose {
                position: [5 * ONE, GROUND, 3 * ONE].map(Fixed),
                ..world.objects()[0].pose
            },
        )
    };
    world.add(bare, &pack.trig).unwrap();
    let tables = pack.tables();
    switch(&mut world);
    for _ in 0..4 {
        world.step(&tables);
    }
    assert!(world.magnet(Player::new(0)).unwrap().is_on());
    assert_eq!(world.magnet_target(Player::new(0)), None);
    assert_eq!(world.objects()[4].velocity(), [Fixed::ZERO; 3]);
}

#[test]
fn each_maker_gives_its_objects_a_side() {
    let sides = |world: &World| -> Vec<Side> {
        let made = world.objects().iter().filter(|object| !object.is_gone());
        made.map(Object::side).collect()
    };
    let (_, world) = magnet_world(&[[ONE, REST, ONE]]);
    assert_eq!(
        sides(&world),
        [
            Side::Anyone,
            Side::Player(Player::new(0)),
            Side::Player(Player::new(0)),
            Side::Player(Player::new(0))
        ],
        "loose wheels, and the carrier, flyer and magnet of player 0's crane"
    );

    let pack = Pack::new(&[]);
    let spot = |point: i32| [point * ONE, ONE, point * ONE];
    let sheep = |sheep_start: u16| {
        let mut record = placed(0, spot(2), [0, 4]);
        record[30..32].copy_from_slice(&sheep_start.to_le_bytes());
        record
    };
    let flock = [0, 1, 2, 4, 5, 6].map(sheep);
    let boulder = placed(8_192, spot(1), [0, 0]);
    let boulders_and_sheep: Vec<&[u8]> = std::iter::once(&boulder)
        .chain(&flock)
        .map(Vec::as_slice)
        .collect();
    let (wall, barrel, transmitter) = (
        placed(1_024, spot(3), [1, 0]),
        placed(1_024, spot(4), [1, 0]),
        transmitter_or_receiver(spot(5), 0, 2),
    );
    let arrays: [(Array, &[&[u8]]); 5] = [
        (Array::BouldersAndSheep, &boulders_and_sheep),
        (Array::Cranes, &[]),
        (Array::Walls, &[&wall]),
        (Array::Crates, &[&barrel]),
        (Array::TransmittersAndReceivers, &[&transmitter]),
    ];
    let world = world_of(map(|_, _| 0), &arrays, &[], &pack).unwrap();
    let anyone = Side::Anyone;
    assert_eq!(
        sides(&world),
        [
            [anyone; 4].as_slice(),
            &[Side::Nobody, anyone, anyone],
            &[Side::Nobody; 3]
        ]
        .concat(),
        "a boulder, six sheep of which the one with bit 2 alone is nobody's, a wall, a barrel and a transmitter"
    );
}

#[test]
fn a_boulder_and_a_sheep_are_pulled_as_they_are() {
    let pack = Pack::new(&[
        (349, [-300, -100, -300], [300, 150, 300]),
        (348, [-50, -220, -60], [50, 30, 60]),
    ]);
    let under = [5 * ONE, GROUND + ONE, 3 * ONE];
    let record = crane(5 * ONE, 3 * ONE, 0);
    let lifted = |picks: [u8; 2]| {
        let thing = placed(8_192, under, picks);
        let arrays: [(Array, &[&[u8]]); 2] =
            [(Array::BouldersAndSheep, &[&thing]), (Array::Cranes, &[&record])];
        let mut world = world_of(map(|_, _| 2), &arrays, &[player(2)], &pack).unwrap();
        let tables = pack.tables();
        world.step(&tables);
        let [_, start, _] = place(&world, 0);
        switch(&mut world);
        for _ in 0..4 {
            world.step(&tables);
        }
        let object = &world.objects()[0];
        assert_eq!(world.magnet_target(Player::new(0)), ObjectNumber::new(0));
        assert_eq!(
            object.part_marks(),
            PartMarks::default(),
            "only a part has the marks"
        );
        (object.is_aloft(), place(&world, 0)[1] - start)
    };
    for (picks, thing) in [([0, 0], "a boulder"), ([0, 4], "a sheep")] {
        let (aloft, risen) = lifted(picks);
        assert!(aloft && risen > 3 * ONE, "{thing} rises: {risen}");
    }
}

#[test]
fn a_switch_either_way_plays_sample_18_at_the_magnet() {
    let (pack, mut world) = magnet_world(&[]);
    let magnet = world
        .objects()
        .iter()
        .position(|object| object.kind() == Kind::Magnet)
        .unwrap();
    let switched = |world: &World| {
        let [x, _, z] = world.objects()[magnet].matrix().translation();
        let at = (Fixed(x), Fixed(z));
        world
            .sounds()
            .iter()
            .filter(|sound| (sound.sample, sound.at) == (Sample::MAGNET_SWITCHED, at))
            .count()
    };
    world.step(&pack.tables());
    assert_eq!(switched(&world), 0);
    for _ in 0..2 {
        switch(&mut world);
        world.step(&pack.tables());
        assert_eq!(switched(&world), 0, "the order is due when the step ends");
        world.step(&pack.tables());
        assert_eq!(switched(&world), 1);
        world.step(&pack.tables());
        assert_eq!(switched(&world), 0, "once for each switch");
    }
}
