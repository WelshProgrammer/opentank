use super::*;

#[test]
fn a_box_is_the_reach_of_a_models_vertices_at_256_to_the_point() {
    let item = model_item(&[
        TestModel {
            vertices: vec![[3, -4, 5], [-7, 2, 1], [0, 9, -6]],
            ..TestModel::default()
        },
        TestModel::default(),
    ]);
    let set = ModelSet::parse(&item).unwrap();
    assert_eq!(
        Bounds::of(&set.models()[0]),
        Bounds {
            lowest: [Fixed(-7 * 256), Fixed(-4 * 256), Fixed(-6 * 256)],
            highest: [Fixed(3 * 256), Fixed(9 * 256), Fixed(5 * 256)],
        }
    );
    assert_eq!(Bounds::of(&set.models()[1]), Bounds::default());
}

#[test]
fn a_loose_part_is_placed_where_its_record_says() {
    let pack = Pack::new(&[]);
    let position = [3 * ONE + ONE / 2, 3 * ONE / 4, 2 * ONE];
    let part = loose_part(Flags::TILTS, position, [0, 1_024, 0], 0, 0);
    let cranes: &[&[u8]] = &[];
    let world = world_of(
        map(|_, _| 5),
        &[(Array::LooseParts, &[&part]), (Array::Cranes, cranes)],
        &[player(0)],
        &pack,
    )
    .unwrap();
    let [object] = world.objects() else {
        panic!("one record makes one object");
    };
    assert_eq!(object.kind(), Kind::Part(Part::new(0, 0).unwrap()));
    assert_eq!(object.type_number(), Part::new(0, 0).unwrap().type_number());
    assert_eq!(object.position(), position.map(Fixed));
    assert_eq!(
        object.turn(),
        Turn {
            order: TurnOrder::Zxy,
            x: 0,
            y: 1_024,
            z: 0
        }
    );
    assert_eq!(object.flags(), Flags::TILTS | Flags::PLACED);
    assert!(!object.is_aloft());
    assert_eq!(object.parent(), None);
    assert_eq!(
        object.matrix(),
        &Matrix::new([
            [0, 0, ONE, position[0]],
            [0, ONE, 0, position[1]],
            [-ONE, 0, 0, position[2]],
        ])
    );
    assert_eq!(
        object.model_bounds().lowest,
        [-ONE / 2, -ONE / 4, -ONE / 2].map(Fixed)
    );
    assert_eq!(
        object.model_bounds().highest,
        [ONE / 2, 3 * ONE / 4, ONE / 2].map(Fixed)
    );
    assert_eq!(
        object.bounds().lowest,
        [-PART_REACH, -ONE / 4, -PART_REACH].map(Fixed),
        "the maker of wheels widens the box along x and z"
    );
    assert_eq!(
        object.bounds().highest,
        [PART_REACH, 3 * ONE / 4, PART_REACH].map(Fixed)
    );
}

#[test]
fn a_parts_box_is_widened_unless_it_is_a_radar_or_wide_already() {
    let pack = Pack::new(&[(8, [-300, 0, -10], [10, 5, 300])]);
    let part = |kind: u8, number: u8| loose_part(Flags::empty(), [ONE; 3], [0; 3], kind, number);
    let (engine, weapon, radar) = (part(1, 0), part(2, 1), part(3, 0));
    let world = world_of(
        map(|_, _| 0),
        &[(Array::LooseParts, &[&engine, &weapon, &radar])],
        &[player(0)],
        &pack,
    )
    .unwrap();
    let [engine, weapon, radar] = world.objects() else {
        panic!("three parts");
    };
    assert_eq!(engine.bounds().lowest, [-300 * 256, 0, -PART_REACH].map(Fixed));
    assert_eq!(
        engine.bounds().highest,
        [PART_REACH, 5 * 256, 300 * 256].map(Fixed)
    );
    assert_eq!(weapon.bounds().highest[0], Fixed(PART_REACH));
    assert_eq!(radar.bounds(), radar.model_bounds());
    assert_eq!(radar.bounds().highest[0], Fixed(ONE / 2));
}

#[test]
fn a_radar_dish_takes_the_type_of_its_owners_era() {
    let pack = Pack::new(&[]);
    let dish = |player: u8| loose_part(Flags::empty(), [ONE; 3], [0; 3], 3, player);
    let (first, second, third) = (dish(0), dish(1), dish(2));
    let types = |players: &[level::Player]| {
        world_of(
            map(|_, _| 0),
            &[(Array::LooseParts, &[&first, &second])],
            players,
            &pack,
        )
        .map(|world| {
            world
                .objects()
                .iter()
                .filter_map(|object| object.type_number().map(TypeNumber::get))
                .collect::<Vec<u16>>()
        })
    };
    assert_eq!(types(&[player(1), player(4)]), Ok(vec![199, 566]));
    assert_eq!(types(&[player(3), player(0)]), Ok(vec![475, 60]));

    let record = Record {
        array: Array::LooseParts,
        index: 1,
    };
    assert_eq!(
        types(&[player(1), player(5)]).unwrap_err().to_string(),
        "record 1 of object array 1 belongs to player 1: era set 5 does not exist"
    );
    assert_eq!(
        types(&[player(1)]),
        Err(Error::NoPlayer {
            record,
            player: Player::new(1),
            players: 1
        })
    );
    let stray = world_of(
        map(|_, _| 0),
        &[(Array::LooseParts, &[&third])],
        &[player(0), player(0)],
        &pack,
    );
    assert_eq!(
        stray.unwrap_err().to_string(),
        "record 0 of object array 1 belongs to player 2; the level has 2 players"
    );
}

#[test]
fn a_crane_is_a_flyer_and_a_magnet_hung_from_a_carrier() {
    let pack = Pack::new(&[
        (349, [-300, -100, -300], [300, 150, 300]),
        (348, [-50, -220, -60], [50, 30, 60]),
    ]);
    let record = crane(5 * ONE, 3 * ONE, 1);
    let world = world_of(
        map(|_, _| 2),
        &[(Array::Cranes, &[&record])],
        &[player(0), player(2)],
        &pack,
    )
    .unwrap();
    let hang = 504_480 - 100 * 256 - 30 * 256;
    assert_snapshot!(summary(&world), @"
    0: Carrier type None at (327680, 471200, 196608) Yxy (0, 0, 0) flags 3019791 aloft
    1: Flyer type Some(349) at (327680, 504480, 196608) Yzx (0, 0, 0) flags 3019777 aloft
    2: no object
    3: Magnet type Some(348) at (0, 0, 0) Zxy (0, 1024, 0) flags 1074174991 aloft in 0
    ");
    let [carrier, flyer, _, magnet] = world.objects() else {
        panic!("a crane takes four numbers");
    };
    assert_eq!(
        [flyer, magnet, carrier].map(Object::owner),
        [Some(Player::new(1)); 3]
    );
    assert_eq!(
        [flyer, magnet, carrier].map(Object::colour),
        [
            Some(TeamColour::Player(Player::new(1))),
            Some(TeamColour::Entry(102)),
            None
        ]
    );
    assert_eq!(world.flyer(Player::new(1)), Some(flyer));
    assert_eq!(world.flyer(LOCAL_PLAYER), None);
    assert_eq!(carrier.position()[1], Fixed(hang));
    assert_eq!(carrier.bounds(), magnet.bounds());
    assert_eq!(carrier.parts().len(), 1);
    assert_eq!(carrier.parts()[0].index(), 3);
    assert_eq!(flyer.parts(), []);
    assert_eq!(
        magnet.matrix(),
        &Matrix::new([[0, 0, ONE, 5 * ONE], [0, ONE, 0, hang], [-ONE, 0, 0, 3 * ONE]])
    );
    assert_eq!(carrier.matrix().translation(), [5 * ONE, hang, 3 * ONE]);

    let stone_age = world_of(
        map(|_, _| 2),
        &[(Array::Cranes, &[&record])],
        &[player(2), player(0)],
        &pack,
    )
    .unwrap();
    let shown = |object: &Object| (object.type_number(), object.model());
    let number = |number: u16| TypeNumber::try_from(number).ok();
    assert_eq!(shown(&stone_age.objects()[1]), (number(73), number(72)));
    assert_eq!(shown(&stone_age.objects()[3]), (number(71), number(71)));
    assert_eq!(shown(&stone_age.objects()[0]), (None, None));

    let no_era = world_of(
        map(|_, _| 2),
        &[(Array::Cranes, &[&record])],
        &[player(0), player(4)],
        &pack,
    );
    assert_eq!(
        no_era.unwrap_err().to_string(),
        "record 0 of object array 3 names a thing that has no object type"
    );
}

#[test]
fn a_boulders_and_sheep_record_of_a_kind_past_1_makes_nothing_and_1_counts_as_0() {
    let pack = Pack::new(&[]);
    let at = [2 * ONE, ONE, 4 * ONE];
    let records = [[1, 0], [2, 4], [255, 0], [0, 4]].map(|picks| placed(8_192, at, picks));
    let records: Vec<&[u8]> = records.iter().map(Vec::as_slice).collect();
    let world = world_of(map(|_, _| 0), &[(Array::BouldersAndSheep, &records)], &[], &pack).unwrap();
    let kinds: Vec<_> = world.objects().iter().map(Object::kind).collect();
    assert!(
        matches!(kinds[..], [Kind::Boulder(_), Kind::Sheep(_)]),
        "{kinds:?}"
    );
}

#[test]
fn the_other_arrays_make_one_object_for_each_record() {
    let pack = Pack::new(&[]);
    let at = [2 * ONE, ONE, 4 * ONE];
    let (boulder, sheep) = (placed(8_192, at, [0, 0]), placed(8_192, at, [0, 4]));
    let (wall, wall_end) = (placed(1_024, at, [1, 0]), placed(1_024, at, [3, 1]));
    let barrel = placed(1_024, at, [1, 0]);
    let (transmitter, receiver) = (
        transmitter_or_receiver(at, 0, 2),
        transmitter_or_receiver(at, 1, 2),
    );
    let arrays: [(Array, &[&[u8]]); 5] = [
        (Array::BouldersAndSheep, &[&boulder, &sheep]),
        (Array::Cranes, &[]),
        (Array::Walls, &[&wall, &wall_end]),
        (Array::Crates, &[&barrel]),
        (Array::TransmittersAndReceivers, &[&receiver, &transmitter]),
    ];
    let world = world_of(map(|_, _| 0), &arrays, &[], &pack).unwrap();
    assert_snapshot!(summary(&world), @"
    0: Boulder(Boulder { byte_0: 0, number: 0 }) type Some(575) at (131072, 65536, 262144) Zyx (0, 100, 0) flags 12288
    1: Sheep(Sheep { byte_0: 0, state: Chosen, blackness: 0, ring: None, radius: 0, angle: 0, energy: 32767, just_hit: false, dying: false, count: 14, target: (327680, 327680), pace: 0, aim: 0, turn_rate: 0, direction: 2, spin: 0, sneeze_at: None }) type Some(593) at (131072, 65536, 262144) Zyx (0, 100, 0) flags 67149199
    2: Wall type Some(217) at (131072, 65536, 262144) Zyx (0, 100, 0) flags 3553029
    3: Wall type Some(480) at (131072, 65536, 262144) Zyx (0, 100, 0) flags 3553029
    4: Crate type Some(692) at (131072, 65536, 262144) Zyx (0, 100, 0) flags 3221666959
    5: ReceiverPiece(Base) type Some(394) at (0, 0, 0) Zxy (0, 0, 0) flags 1073912847 in 8
    6: ReceiverPiece(Petals) type Some(395) at (0, 65536, 0) Zxy (0, 0, 0) flags 1073912847 in 8
    7: ReceiverPiece(Core) type Some(405) at (0, 65536, 0) Zxy (0, 0, 0) flags 1073912847 in 8
    8: Receiver(Receiver { era: 2, raised: false, middle: Some(ObjectNumber(6)) }) type None at (131072, 65536, 262144) Zyx (0, 0, 0) flags 69615375
    9: Transmitter(Transmitter { era: 2, loose: false }) type Some(379) at (131072, 65536, 262144) Zyx (0, 0, 0) flags 1141292815
    ");

    let spot = |point: i32| [point * ONE, ONE, point * ONE];
    let (wall, barrel, transmitter) = (
        placed(1_024, spot(1), [1, 0]),
        placed(1_024, spot(3), [1, 0]),
        transmitter_or_receiver(spot(5), 0, 2),
    );
    let apart: [(Array, &[&[u8]]); 5] = [
        (Array::BouldersAndSheep, &[]),
        (Array::Cranes, &[]),
        (Array::Walls, &[&wall]),
        (Array::Crates, &[&barrel]),
        (Array::TransmittersAndReceivers, &[&transmitter]),
    ];
    let mut world = world_of(map(|_, _| 0), &apart, &[], &pack).unwrap();
    world.step(&pack.tables());
    for object in world.objects() {
        assert_eq!(
            object.position()[1].0 + object.bounds().lowest[1].0,
            0,
            "the first step rests a {:?} on the ground",
            object.kind()
        );
        assert!(!object.flags().contains(Flags::PLACE_AGAIN));
    }

    let mut early_only = object_section(&arrays);
    early_only[6] = 0;
    let objects = Objects::parse(&early_only).unwrap();
    let tables = pack.tables();
    let world = World::new(map(|_, _| 0), &Water::default(), &objects, &[], &tables, TOUGH).unwrap();
    assert_eq!(world.objects().len(), 2);
}

#[test]
fn a_record_the_original_makes_nothing_sound_of_is_an_error() {
    let pack = Pack::new(&[]);
    let at = [ONE; 3];
    let one = |array: Array, record: &[u8]| {
        world_of(map(|_, _| 0), &[(array, &[record])], &[], &pack)
            .unwrap_err()
            .to_string()
    };
    assert_eq!(
        one(Array::BouldersAndSheep, &placed(0, at, [0, 2])),
        "record 0 of object array 2 names a thing that has no object type"
    );
    assert_eq!(
        one(Array::Crates, &placed(0, at, [6, 0])),
        "record 0 of object array 13 names a thing that has no object type"
    );

    let short = Tables {
        models: &ModelTable::new(std::array::from_fn(|_| {
            ModelSet::parse(&model_item(&[])).unwrap()
        })),
        ..pack.tables()
    };
    let section = object_section(&[(Array::BouldersAndSheep, &[&placed(0, at, [0, 0])])]);
    let unmodelled = World::new(
        map(|_, _| 0),
        &Water::default(),
        &Objects::parse(&section).unwrap(),
        &[],
        &short,
        TOUGH,
    );
    assert_eq!(
        unmodelled.unwrap_err().to_string(),
        "record 0 of object array 2 makes object type 575, which has no model"
    );

    let boulder = placed(0, at, [0, 0]);
    let many: Vec<&[u8]> = vec![&boulder; 513];
    assert_eq!(
        world_of(map(|_, _| 0), &[(Array::BouldersAndSheep, &many)], &[], &pack).unwrap_err(),
        Error::Full {
            record: Record {
                array: Array::BouldersAndSheep,
                index: 512
            }
        }
    );
    assert!(
        world_of(
            map(|_, _| 0),
            &[(Array::BouldersAndSheep, &many[..512])],
            &[],
            &pack
        )
        .is_ok()
    );
}

/// A map that rises one level for each point along x, with a part of [`USUAL_BOX`] at x 2.5.
/// The ground is 2.5 levels up under the part, 2 under the low side of its box and 3 under the
/// high side, so the slope is 12,612 in 65,536 and entry 24 of the arctangent table.
/// [`Flags::NO_SLOPE_PUSH`] keeps the slope from pushing the parts, and they start within 8,192
/// of where they rest, so none is put in the air.
#[test]
fn a_part_with_bit_10_is_rested_on_the_ground_by_the_first_step() {
    const KEPT: Flags = Flags::MOVED_ON_CHANGE.union(Flags::NO_SLOPE_PUSH);
    const MOVED_PART: Flags = KEPT.union(Flags::PLACE_AGAIN).union(Flags::TILTS);
    let pack = Pack::new(&[]);
    let ground = 5 * 12_612 / 2;
    let position = [2 * ONE + ONE / 2, ground + ONE / 4 + 4_096, 3 * ONE];
    let tilted = loose_part(MOVED_PART, position, [9, 300, 9], 0, 0);
    let level = loose_part(MOVED_PART.difference(Flags::TILTS), position, [9, 300, 9], 0, 0);
    let left = loose_part(KEPT, position, [9, 300, 9], 0, 0);
    let unseen = loose_part(Flags::PLACE_AGAIN | Flags::TILTS, position, [9, 300, 9], 0, 0);
    let mut world = world_of(
        map(|x, _| x),
        &[(Array::LooseParts, &[&tilted, &level, &left, &unseen])],
        &[],
        &pack,
    )
    .unwrap();
    let before = world.clone();
    world.step(&pack.tables());

    let rested = [position[0], ground + ONE / 4, position[2]].map(Fixed);
    let [tilted, level, left, unseen] = world.objects() else {
        panic!("four records make four objects");
    };
    assert_eq!(tilted.position(), rested);
    assert_eq!((tilted.turn().x, tilted.turn().y, tilted.turn().z), (0, 300, 24));
    assert_eq!(tilted.flags(), KEPT | Flags::TILTS | Flags::PLACED | Flags::MOVED);
    assert_eq!(tilted.matrix().translation(), rested.map(|value| value.0));

    assert_eq!(level.position(), rested);
    assert_eq!((level.turn().x, level.turn().y, level.turn().z), (9, 300, 9));

    assert_eq!(left.position(), position.map(Fixed));
    assert_eq!(left.flags(), KEPT);
    assert_eq!(left.matrix(), before.objects()[2].matrix());

    assert_eq!(unseen, &before.objects()[3]);

    let after_one = world.clone();
    world.step(&pack.tables());
    assert_eq!(world.objects()[0].flags(), KEPT | Flags::TILTS);
    assert_eq!(world.objects()[0].position(), rested);
    assert_eq!(world.objects()[1].flags(), KEPT);
    assert_eq!(world.objects()[2..], after_one.objects()[2..]);
    let after_two = world.clone();
    world.step(&pack.tables());
    assert_eq!(world.objects(), after_two.objects());
}

#[test]
fn an_object_that_is_aloft_or_within_another_keeps_its_height() {
    let pack = Pack::new(&[]);
    let turn = Turn {
        order: TurnOrder::Zxy,
        x: 0,
        y: 0,
        z: 0,
    };
    let pose = Pose {
        position: [3 * ONE, 7 * ONE, 3 * ONE].map(Fixed),
        turn,
    };
    let sim = Sim {
        map: map(|x, _| x),
        objects: Vec::new(),
        sprites: Vec::new(),
        effects: crate::effect::Effects::new(),
        liquids: Liquids::new(
            &Water::default(),
            8,
            &tt_formats::waves::still(),
            &TrigTable::parse(&trig_item()).unwrap(),
        ),
        colour_numbers: Vec::new(),
        player_eras: Vec::new(),
        setting: TOUGH,
        freed: Vec::new(),
        cranes: Vec::new(),
        orders: Orders::default(),
        driving: tank::Driving::default(),
        grid: Grid::default(),
        random: Random::new(Random::LEVEL_SEED),
        lists: Vec::new(),
        free_numbers: Vec::new(),
        live: Vec::new(),
        last_numbers: Vec::new(),
        score: 0,
        white_sheep_made: 0,
        builds: 0,
        shakes: Shakes::default(),
        script: crate::script::Script::default(),
        tank_lists: Default::default(),
        turret_pulse: 0,
        rock: 0,
        in_play: false,
        cheats: crate::world::cheat::Cheats::default(),
        cheat_mode: crate::cheat_mode::CheatMode::default(),
        keyboard_shot: false,
        counted: crate::world::counted::Counted::default(),
        pulse_angle: 0,
        instances_made: 0,
    };
    let mut world = World {
        sim,
        local: Local::default(),
    };
    let moved = Flags::MOVED | Flags::PLACE_AGAIN | Flags::TILTS;
    let aloft = Object {
        flags: moved | Flags::NO_GRAVITY,
        aloft: true,
        ..Object::new(Kind::Flyer, pose)
    };
    let child = Object {
        flags: moved,
        ..Object::new(Kind::Magnet, pose)
    };
    let aloft = world.add(aloft, &pack.trig).unwrap();
    let child = world.add(child, &pack.trig).unwrap();
    world.attach(child, aloft);
    assert_eq!(
        world.objects()[child.index()].matrix().translation(),
        [6 * ONE, 14 * ONE, 6 * ONE]
    );
    world.step(&pack.tables());
    let [aloft, child] = world.objects() else {
        panic!("two objects were added");
    };
    assert_eq!(aloft.position(), pose.position);
    assert_eq!(aloft.turn(), turn);
    assert_eq!(
        aloft.flags(),
        Flags::MOVED | Flags::TILTS | Flags::PLACED | Flags::NO_GRAVITY,
        "bit 21 keeps it from falling"
    );
    assert_eq!(child.position(), pose.position);
    assert_eq!(child.flags(), moved | Flags::PLACED);

    world.step(&pack.tables());
    assert_eq!(
        world.objects()[0].flags(),
        Flags::MOVED | Flags::TILTS | Flags::NO_GRAVITY
    );
}

#[test]
fn the_box_of_a_picture_comes_from_its_rectangle() {
    let of = |width, height| Bounds::of_picture(Rectangle::new(3, 5, width, height).unwrap());
    let reach = |bounds: Bounds| {
        assert_eq!(bounds.lowest, bounds.highest.map(|value| Fixed(-value.0)));
        bounds.highest.map(|value| value.0)
    };
    assert_eq!(reach(of(58, 46)), [38_233, 42_479, 38_233]);
    assert_eq!(reach(of(59, 47)), [39_599, 44_410, 39_599], "29 and 23 pixels");
    assert_eq!(reach(of(1, 1)), [0; 3]);
    assert_eq!(reach(of(2, 2)), [0; 3], "half of one pixel is none");
    assert_eq!(reach(of(3, 3)), [1_365, 1_931, 1_365]);
    assert_eq!(reach(of(128, 128)), [86_025, 121_645, 86_025]);
}

#[test]
fn a_sprite_stands_in_the_middle_of_its_point_with_its_box_on_the_ground() {
    let pack = Pack::new(&[]);
    let records = [sprite(2, 5, 16), sprite(0, 0, 122), sprite(7, 7, 50)];
    let records: Vec<&[u8]> = records.iter().map(Vec::as_slice).collect();
    let (_, up) = PICTURE_REACH;
    let flat = world_of(map(|_, _| 0), &[(Array::TerrainSprites, &records)], &[], &pack).unwrap();
    assert_eq!(flat.objects().len(), 0);
    let seen: Vec<_> = flat
        .sprites()
        .iter()
        .map(|sprite| {
            (
                sprite.sprite_type().get(),
                sprite.model().get(),
                sprite.point(),
                sprite.position().map(|value| value.0),
            )
        })
        .collect();
    assert_eq!(
        seen,
        [
            (16, 85, (2, 5), [2 * ONE + ONE / 2, up, 5 * ONE + ONE / 2]),
            (122, 512, (0, 0), [ONE / 2, up, ONE / 2]),
            (50, 697, (7, 7), [7 * ONE + ONE / 2, up, 7 * ONE + ONE / 2]),
        ]
    );

    let raised = world_of(map(|_, _| 3), &[(Array::TerrainSprites, &records)], &[], &pack).unwrap();
    let [x, y, z] = raised.sprites()[0].position();
    assert_eq!(y.0, raised.map().ground_at(x, z).height.0 + up);
    assert_eq!(y.0, 3 * tt_map::HEIGHT_UNIT.0 + up);

    let mut stepped = raised.clone();
    stepped.step(&pack.tables());
    assert_eq!(stepped.sprites(), raised.sprites());

    let mut early_only = object_section(&[(Array::TerrainSprites, &records)]);
    early_only[6] = 0;
    let objects = Objects::parse(&early_only).unwrap();
    let tables = pack.tables();
    let world = World::new(map(|_, _| 0), &Water::default(), &objects, &[], &tables, TOUGH).unwrap();
    assert_eq!(world.sprites(), []);
}

#[test]
fn a_sprite_the_original_makes_nothing_sound_of_is_an_error() {
    let pack = Pack::new(&[]);
    let refused = |records: &[Vec<u8>]| {
        let records: Vec<&[u8]> = records.iter().map(Vec::as_slice).collect();
        world_of(map(|_, _| 0), &[(Array::TerrainSprites, &records)], &[], &pack)
            .unwrap_err()
            .to_string()
    };
    assert_eq!(
        refused(&[sprite(1, 1, 49)]),
        "record 0 of object array 16 has sprite type 49, which has no model"
    );
    assert_eq!(
        refused(&[sprite(1, 1, 16), sprite(1, 2, 123)]),
        "record 1 of object array 16 has sprite type 123, which has no model"
    );
    assert_eq!(
        refused(&[sprite(1, 1, 256 + 16)]),
        "record 0 of object array 16 has sprite type 272, which has no model"
    );
    assert_eq!(
        refused(&[sprite(8, 1, 16)]),
        "record 0 of object array 16 stands on map point (8, 1), which is off the map"
    );
    assert_eq!(
        refused(&[sprite(1, 256 + 1, 16)]),
        "record 0 of object array 16 stands on map point (1, 257), which is off the map"
    );
    assert_eq!(
        refused(&[sprite(3, 4, 16), sprite(4, 3, 17), sprite(3, 4, 18)]),
        "record 2 of object array 16 stands on map point (3, 4), which already has a sprite"
    );
}

#[test]
fn a_switch_takes_its_records_flags_and_the_box_of_its_picture_from_y_0_up() {
    let pack = Pack::new(&[]);
    let at = [2 * ONE, 5 * ONE, 3 * ONE];
    let rest = (Flags::MOVED | Flags::PLACE_AGAIN).bits();
    let records = [switch(rest, at, 1), switch(0, at, 4)];
    let records: Vec<&[u8]> = records.iter().map(Vec::as_slice).collect();
    let mut world = world_of(map(|_, _| 0), &[(Array::Switches, &records)], &[], &pack).unwrap();
    let (across, up) = PICTURE_REACH;
    let [first, second] = world.objects() else {
        panic!("two switches");
    };
    assert!(matches!(
        (first.kind(), second.kind()),
        (Kind::Switch(_), Kind::Switch(_))
    ));
    let types = [first, second].map(|object| object.type_number().map(TypeNumber::get));
    assert_eq!(types, [Some(223), Some(895)]);
    assert_eq!(first.bounds().highest.map(|value| value.0), [across, up, across]);
    assert_eq!(first.position().map(|value| value.0), at);
    assert!(first.flags().contains(Flags::PLACE_AGAIN));

    world.step(&pack.tables());
    let [first, second] = world.objects() else {
        panic!("two switches");
    };
    assert_eq!(first.bounds().lowest.map(|value| value.0), [-across, 0, -across]);
    assert_eq!(first.position().map(|value| value.0), [2 * ONE, 0, 3 * ONE]);
    assert_eq!(second.position().map(|value| value.0), at);

    let unknown = [switch(0, at, 5)];
    let unknown: Vec<&[u8]> = unknown.iter().map(Vec::as_slice).collect();
    assert_eq!(
        world_of(map(|_, _| 0), &[(Array::Switches, &unknown)], &[], &pack)
            .unwrap_err()
            .to_string(),
        "record 0 of object array 11 names a thing that has no object type"
    );
}
