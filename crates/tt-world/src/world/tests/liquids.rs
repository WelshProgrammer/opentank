use tt_formats::era::EraNumber;
use tt_formats::level::{Bounds as PoolBounds, GridPosition, Pool};
use tt_formats::liquid::Liquid;
use tt_formats::objects::{ObjectClass, WheelFlags};

use super::*;
use crate::animation;
use crate::drive::SquareBits;
use crate::drive::power::PowerUps;
use crate::effect::Sort;
use crate::liquid::record::Hit;
use crate::object::{Drop, Fire, PartBits, Side, Soak};

/// The flags of a loose thing the mover looks at when it has changed and tests against the
/// ground.
const LOOSE: Flags = Flags::MOVED_ON_CHANGE
    .union(Flags::GROUND_TESTED)
    .union(Flags::HITS);

/// The level of every test pool, in the units of the height map, and as a height.
const LEVEL: u8 = 4;
const SURFACE: i32 = 4 * 12_612;

/// The middle of the test pool, and a place on dry ground.
pub(super) const IN_POOL: [i32; 3] = [3 * ONE, ONE / 4, 3 * ONE];
pub(super) const DRY: [i32; 3] = [6 * ONE + ONE / 2, ONE / 4, 6 * ONE + ONE / 2];

/// A pool of `liquid` whose cells are the points 2 to 4 each way, with point (1, 1) on its
/// edge.
fn pool(liquid: Liquid) -> Water {
    let point = |x: u16, y: u16| GridPosition { x, y };
    let pool = Pool {
        link: -1,
        level: LEVEL,
        beside: 0,
        bounds: PoolBounds {
            min_x: 1,
            max_x: 4,
            min_y: 1,
            max_y: 4,
        },
        liquid,
        edges: vec![point(1, 1)],
        cells: (2..=4).flat_map(|x| (2..=4).map(move |y| point(x, y))).collect(),
    };
    Water {
        piece_count: 0,
        systems: vec![vec![pool]],
    }
}

/// A world of flat ground at height 0 with a pool of `liquid` and the objects of `arrays`.
fn world_in(liquid: Liquid, arrays: &[(Array, &[&[u8]])], players: &[level::Player], pack: &Pack) -> World {
    let section = object_section(arrays);
    let objects = Objects::parse(&section).unwrap();
    World::new(
        map(|_, _| 0),
        &pool(liquid),
        &objects,
        players,
        &pack.tables(),
        Setting::Tough,
    )
    .unwrap()
}

/// Loose wheels with `flags` at each of `places`, in a world with a pool of `liquid`.
pub(super) fn wheels_in(liquid: Liquid, flags: Flags, places: &[[i32; 3]], pack: &Pack) -> World {
    let parts: Vec<Vec<u8>> = places
        .iter()
        .map(|place| loose_part(flags, *place, [0; 3], 0, 0))
        .collect();
    let parts: Vec<&[u8]> = parts.iter().map(Vec::as_slice).collect();
    world_in(liquid, &[(Array::LooseParts, &parts)], &[player(0)], pack)
}

/// A tank of wheels, an engine and a weapon standing in a pool of `liquid`, as objects 0 to
/// 3.
pub(super) fn tank_in(liquid: Liquid, pack: &Pack) -> World {
    let parts = [
        tanks::tank_part(0, 0),
        tanks::tank_part(1, 0),
        tanks::tank_part(2, 1),
    ];
    let parts: Vec<&[u8]> = parts.iter().map(Vec::as_slice).collect();
    let tank = tanks::tank(IN_POOL, [0; 3], 3);
    let mut world = world_in(
        liquid,
        &[(Array::Tanks, &[&tank]), (Array::TankParts, &parts)],
        &[player(0)],
        pack,
    );
    still_stacks(&mut world);
    world
}

/// Whether the object at `index` has been destroyed on this step or freed after an earlier
/// one.
fn destroyed(world: &World, index: usize) -> bool {
    let object = &world.objects()[index];
    object.is_gone() || object.flags().contains(Flags::DESTROYED)
}

#[test]
fn an_object_whose_box_is_below_the_level_is_in_the_liquid_until_it_is_above_it() {
    let pack = Pack::new(&[]);
    let on_edge = [ONE + ONE / 4, ONE / 4, ONE + ONE / 4];
    let far_corner = [4 * ONE + 3 * ONE / 4, ONE / 4, 4 * ONE + 3 * ONE / 4];
    let mut world = wheels_in(Liquid::Water, LOOSE, &[IN_POOL, DRY, on_edge, far_corner], &pack);
    world.sim.objects[3].flags.insert(Flags::IGNORES_LIQUID);
    steps(&mut world, &pack, 1);
    let wet = Soak {
        in_liquid: true,
        pieces: 16,
        liquid: Some(Liquid::Water),
    };
    assert_eq!(world.objects()[0].soak(), wet);
    assert!(world.objects()[0].flags().contains(Flags::SHEDS_PIECES));
    assert!(
        world.objects()[0].has_no_shadow(),
        "its shadow goes as it goes in"
    );
    assert!(!world.objects()[1].has_no_shadow());
    steps(&mut world, &pack, 2);
    assert_eq!(
        world.objects()[0].soak().pieces,
        16,
        "in the liquid the count keeps its value"
    );
    assert_eq!(world.objects()[1].soak(), Soak::default(), "dry ground");
    assert!(
        world.objects()[2].soak().in_liquid,
        "a point on the edge reads the size of its byte, the pool's level"
    );
    assert_eq!(world.objects()[3].soak(), Soak::default(), "bit 28 of the flags");

    let tables = pack.tables();
    let above = Pose {
        position: [IN_POOL[0], SURFACE + ONE / 4, IN_POOL[2]].map(Fixed),
        turn: world.objects()[0].pose.turn,
    };
    world.sim.objects[0].flags.insert(Flags::NO_GRAVITY);
    world.place(0, above, tables.trig);
    world.step(&tables);
    assert!(!world.objects()[0].has_no_shadow(), "and comes back as it leaves");
    let left = world.objects()[0].soak();
    assert_eq!(
        (left.in_liquid, left.pieces, left.liquid),
        (false, 16, Some(Liquid::Water)),
        "the count starts down on the step after the liquid is left"
    );
    steps(&mut world, &pack, 16);
    assert_eq!(world.objects()[0].soak().pieces, 0);
    assert!(world.objects()[0].flags().contains(Flags::SHEDS_PIECES));
    let drops = world
        .effects()
        .iter()
        .filter(|(_, effect)| matches!(effect.sort, Sort::Drop(_)));
    let fallen = world
        .objects()
        .iter()
        .filter(|object| matches!(object.kind(), Kind::Drop(_)));
    assert_eq!(
        (drops.count(), fallen.count()),
        (3, 1),
        "of the piece thrown each step in the air: the drops still falling, and the objects of \
         kind 19, which start lower by the top of their picture's box"
    );
    world.step(&tables);
    assert!(
        !world.objects()[0].flags().contains(Flags::SHEDS_PIECES),
        "bit 27 goes on the step after the count runs out"
    );
}

#[test]
fn mud_halves_the_speed_of_wheels_and_weapons_and_water_gives_it_back() {
    let pack = tanks::tank_pack();
    let mut world = tank_in(Liquid::Mud, &pack);
    world.own(ObjectNumber::new(0).unwrap(), Player::new(0));
    steps(&mut world, &pack, 12);
    let factors = |world: &World| [1, 2, 3].map(|part| world.objects()[part].part_marks().factor.0);
    assert_eq!(
        factors(&world),
        [ONE / 2, ONE, ONE / 2],
        "the engine keeps its speed"
    );
    let number = ObjectNumber::new(0).unwrap();
    assert_eq!(world.driver(number).unwrap().power.bits, PowerUps::MUDDY);
    assert_eq!(
        [0, 1, 2, 3].map(|index| world.objects()[index].shade_row()),
        [None, Some(4), Some(4), Some(4)],
        "a slowed part keeps shade row 4 on itself and the parts after it"
    );
    assert_eq!(
        world.shot_strength(number),
        Some(3 * ONE),
        "any bit of byte 209 triples the strength of a shot, mud too"
    );

    let wash = Liquid::Water;
    let record = crate::liquid::record::Record::of(wash);
    for part in [1, 2, 3] {
        world.enter(part, record.entering, &pack.tables());
    }
    assert_eq!(factors(&world), [ONE; 3]);
    assert_eq!(world.driver(number).unwrap().power.bits, PowerUps::empty());
    assert_eq!(
        [1, 2, 3].map(|index| world.objects()[index].shade_row()),
        [Some(0); 3]
    );
}

#[test]
fn lava_sets_what_is_in_it_burning_unless_bit_17_keeps_the_fire_off() {
    let pack = Pack::new(&[]);
    let beside = [4 * ONE, ONE / 4, 3 * ONE];
    let mut world = wheels_in(Liquid::Lava, LOOSE, &[IN_POOL, beside], &pack);
    world.sim.objects[1].flags.insert(Flags::FIREPROOF);
    let mut random = world.sim.random.clone();
    steps(&mut world, &pack, 1);
    let burning = &world.objects()[0];
    assert!(burning.flags().contains(Flags::BURNING));
    assert_eq!(
        burning.fire(),
        Fire {
            amount: 20,
            hits: 240,
            between: 1,
            wait: 1
        }
    );
    assert!(!world.objects()[1].flags().contains(Flags::BURNING));
    random.below(10);
    random.below(10);
    random.draw();
    assert_eq!(
        world.sim.random, random,
        "one number drawn for each object in the lava and one by the fire"
    );
    let sorts = |sort: fn(&Sort) -> bool| {
        world
            .effects()
            .iter()
            .filter(|(_, effect)| sort(&effect.sort))
            .count()
    };
    assert_eq!(sorts(|sort| matches!(sort, Sort::Fire { object: 0, .. })), 1);
    assert_eq!(
        sorts(|sort| matches!(sort, Sort::Splash(0))),
        26,
        "a ring of splashes round each on the way in: 12 and one for a reach doubled of a map point"
    );

    steps(&mut world, &pack, 5);
    assert_eq!(
        world.objects()[0].fire().hits,
        235,
        "lava does not light what burns again, and the fire burns one hit a step"
    );
}

#[test]
fn lava_destroys_the_sheep_whose_record_holds_32_767_at_offset_38_and_no_other() {
    let pack = Pack::new(&[]);
    let sheep = |sheep_start: u16, place: [i32; 3]| {
        let mut record = placed(8_192, place, [0, 4]);
        record[30..32].copy_from_slice(&sheep_start.to_le_bytes());
        record
    };
    let records = [
        sheep(0, IN_POOL),
        sheep(4, [4 * ONE, ONE / 4, 3 * ONE]),
        sheep(4, DRY),
    ];
    let records: Vec<&[u8]> = records.iter().map(Vec::as_slice).collect();
    let mut world = world_in(Liquid::Lava, &[(Array::BouldersAndSheep, &records)], &[], &pack);
    steps(&mut world, &pack, 2);
    assert_eq!(
        [0, 1, 2].map(|index| destroyed(&world, index)),
        [false, true, false],
        "the one of word 30's bit 2 that is in the lava"
    );
}

#[test]
fn a_fire_burns_its_hits_down_and_any_liquid_but_lava_puts_it_out() {
    let pack = Pack::new(&[]);
    let mut world = wheels_in(Liquid::Water, LOOSE, &[DRY, IN_POOL], &pack);
    world.set_burning(0, (3, 2, 20));
    world.set_burning(1, (3, 2, 20));
    assert_eq!(world.objects()[0].fire().wait, 2);
    let trace: Vec<(u8, u8, bool)> = (0..7)
        .map(|_| {
            world.step(&pack.tables());
            let object = &world.objects()[0];
            let fire = object.fire();
            (fire.hits, fire.wait, object.flags().contains(Flags::BURNING))
        })
        .collect();
    assert_eq!(
        trace,
        [
            (3, 1, true),
            (2, 2, true),
            (2, 1, true),
            (1, 2, true),
            (1, 1, true),
            (1, 0, false),
            (1, 0, false)
        ]
    );
    assert!(
        !world.objects()[1].flags().contains(Flags::BURNING),
        "put out by the water it is in"
    );

    world.sim.objects[0].flags.insert(Flags::FIREPROOF);
    world.set_burning(0, (3, 2, 20));
    assert!(!world.objects()[0].flags().contains(Flags::BURNING));
    let oil = crate::liquid::record::Record::of(Liquid::Oil);
    world.enter(0, oil.entering, &pack.tables());
    assert!(
        !world.objects()[0].flags().contains(Flags::FIREPROOF),
        "oil takes bit 17 away"
    );
}

#[test]
fn a_fire_spreads_to_the_other_part_of_a_bounce_with_one_hit_fewer() {
    let pack = Pack::new(&[]);
    let mut world = wheels_in(Liquid::Water, LOOSE, &[DRY, [5 * ONE, ONE / 4, 6 * ONE]], &pack);
    world.set_burning(0, (9, 2, 20));
    world.bounce(crate::world::handlers::Hit::of(0, 1), pack.tables().trig);
    let spread = Fire {
        amount: 20,
        hits: 8,
        between: 2,
        wait: 2,
    };
    assert!(world.objects()[1].flags().contains(Flags::BURNING));
    assert_eq!(world.objects()[1].fire(), spread);
    world.bounce(crate::world::handlers::Hit::of(0, 1), pack.tables().trig);
    assert_eq!(
        world.objects()[1].fire(),
        spread,
        "two that burn leave each other as they are"
    );
}

#[test]
fn quicksand_takes_the_wheels_off_a_tank_and_swallows_what_stands_alone() {
    let pack = tanks::tank_pack();
    let mut world = tank_in(Liquid::Quicksand, &pack);
    steps(&mut world, &pack, 12);
    assert!(world.objects()[1].is_gone(), "the wheels");
    let number = |index: usize| ObjectNumber::new(index).unwrap();
    assert_eq!(
        world.objects()[0].parts(),
        [number(2), number(3)],
        "an engine under a weapon is still a tank"
    );
    assert!(!destroyed(&world, 0) && !destroyed(&world, 2) && !destroyed(&world, 3));

    let pack = Pack::new(&[]);
    let mut world = wheels_in(Liquid::Quicksand, LOOSE, &[IN_POOL, DRY], &pack);
    steps(&mut world, &pack, 3);
    assert!(world.objects()[0].is_gone());
    assert!(!world.objects()[1].is_gone());
}

/// The engine of a tank in a pool of quicksand, as object 2, after the tank's first step
/// there, with and without a weapon on the tank. The engine is set going first.
fn engine_after_quicksand(armed: bool) -> World {
    let pack = tanks::tank_pack();
    let mut parts = vec![tanks::tank_part(0, 0), tanks::tank_part(1, 0)];
    if armed {
        parts.push(tanks::tank_part(2, 1));
    }
    let parts: Vec<&[u8]> = parts.iter().map(Vec::as_slice).collect();
    let tank = tanks::tank(IN_POOL, [0; 3], u8::try_from(parts.len()).unwrap());
    let mut world = world_in(
        Liquid::Quicksand,
        &[(Array::Tanks, &[&tank]), (Array::TankParts, &parts)],
        &[player(0)],
        &pack,
    );
    world.driver_at(0).unwrap().start_engines();
    world.start_engines(0);
    world.sim.objects[2].model = TypeNumber::new(1);
    world.sim.objects[2]
        .animation
        .start(animation::transmitter_rests(EraNumber::from(0)).unwrap());
    steps(&mut world, &pack, 1);
    assert!(world.objects()[1].is_gone(), "the wheels");
    world
}

/// Opens the ground of `world` with wheels that cross every band.
fn opened(world: &mut World) {
    world.open_ground(&[tanks::wheels(WheelFlags::empty(), ONE); 25], &[]);
}

#[test]
fn the_square_table_holds_the_liquids_from_the_start() {
    let pack = Pack::new(&[]);
    let mut world = wheels_in(Liquid::Water, Flags::empty(), &[DRY], &pack);
    opened(&mut world);
    let in_pool = world.sim.driving.squares.at((3, 3));
    let dry = world.sim.driving.squares.at((6, 6));
    assert_eq!(
        in_pool.bits() & !dry.bits(),
        0b1111 << 6,
        "water keeps wheels of classes 0 to 3 out by their own bits"
    );
}

#[test]
fn a_tank_in_quicksand_shuts_its_owner_out() {
    let pack = tanks::tank_pack();
    let mut world = tank_in(Liquid::Quicksand, &pack);
    opened(&mut world);
    world.sim.objects[0].owner = Some(Player::new(1));
    let shut = |world: &World, square| {
        world
            .sim
            .driving
            .squares
            .at(square)
            .contains(SquareBits::PLAYER_1_LIQUID)
    };
    assert_eq!(world.liquids().pools()[0].shut_out(), 0);
    assert!(!shut(&world, (3, 3)));
    steps(&mut world, &pack, 1);
    assert_eq!(world.liquids().pools()[0].shut_out(), 2, "player 1's bit");
    assert!(shut(&world, (3, 3)) && !shut(&world, (6, 6)));
    assert!(
        !world
            .sim
            .driving
            .squares
            .at((3, 3))
            .contains(SquareBits::PLAYER_0_LIQUID)
    );
}

#[test]
fn a_stirred_pool_of_quicksand_in_view_shuts_the_keyboard_player_out() {
    let pack = Pack::new(&[]);
    let mut world = wheels_in(Liquid::Quicksand, Flags::empty(), &[DRY], &pack);
    opened(&mut world);
    world.note_stirred(&[0, 0]);
    assert_eq!(world.liquids().pools()[0].shut_out(), 1 << LOCAL_PLAYER.raw());
    assert!(
        world
            .sim
            .driving
            .squares
            .at((3, 3))
            .contains(SquareBits::PLAYER_0_LIQUID)
    );
    world.note_stirred(&[5]);
    assert_eq!(world.liquids().pools()[0].shut_out(), 1 << LOCAL_PLAYER.raw());
}

#[test]
fn an_object_entering_a_liquid_stirs_it_by_1() {
    let pack = Pack::new(&[]);
    let mut world = wheels_in(Liquid::Quicksand, LOOSE, &[IN_POOL], &pack);
    assert_eq!(world.liquids().pools()[0].stage(), 0);
    steps(&mut world, &pack, 1);
    assert_eq!(world.liquids().pools()[0].stage(), 1);
}

#[test]
fn quicksand_stops_the_engines_of_a_tank_with_no_weapon() {
    let world = engine_after_quicksand(false);
    let engine = &world.objects()[2];
    assert!(!engine.material.runs() && engine.animation.number().is_none());
    assert_eq!(engine.model, engine.type_number, "the model of its type");

    let world = engine_after_quicksand(true);
    let engine = &world.objects()[2];
    assert!(engine.material.runs() && engine.animation.number().is_some());
    assert!(
        world
            .driver(ObjectNumber::new(0).unwrap())
            .unwrap()
            .engines_started()
    );
}

#[test]
fn a_liquid_that_harms_wears_a_shield_down_by_the_sum_of_its_hit() {
    let pack = Pack::new(&[]);
    let mut world = wheels_in(Liquid::Acid, LOOSE, &[IN_POOL, DRY], &pack);
    world.shield(0, 1_024, &pack.tables());
    let mut random = world.sim.random.clone();
    steps(&mut world, &pack, 4);
    assert_eq!(
        world.objects()[0].part_marks().shield,
        1_024 - 3 * 10,
        "10 on each step that starts with it in"
    );
    assert!(world.objects()[0].part_marks().bits.contains(PartBits::SHIELDED));
    random.below(10);
    assert_eq!(
        world.sim.random, random,
        "acid draws a number for its fumes on a step the mover moves the object"
    );

    world.shield(1, 25, &pack.tables());
    world.hurt(1, Hit::of(0, 3), pack.tables().trig);
    assert_eq!(world.objects()[1].part_marks().shield, 22);
    world.sim.objects[1].flags.insert(Flags::FLASHING);
    world.hurt(1, Hit([1, 1, 1, 0, 0, 0, 0]), pack.tables().trig);
    assert_eq!(
        world.objects()[1].part_marks().shield,
        22 - 4 - 2 - 1,
        "a flashing target"
    );
    world.sim.objects[1].flags.insert(Flags::INVULNERABLE);
    world.hurt(1, Hit::of(0, 3), pack.tables().trig);
    assert_eq!(world.objects()[1].part_marks().shield, 15, "bit 18 takes no hit");

    world.sim.objects[1]
        .flags
        .remove(Flags::INVULNERABLE | Flags::FLASHING);
    world.hurt(1, Hit::of(6, 15), pack.tables().trig);
    world.step(&pack.tables());
    assert!(
        !world.objects()[1].part_marks().bits.contains(PartBits::SHIELDED),
        "the part's own step ends a shield that is worn out"
    );
}

#[test]
fn an_object_that_floats_is_lifted_by_a_quarter_of_how_far_it_has_sunk() {
    let pack = Pack::new(&[]);
    let near_corner = [2 * ONE + ONE / 4, 2 * ONE, 2 * ONE + ONE / 4];
    let far_corner = [4 * ONE + 3 * ONE / 4, 2 * ONE, 4 * ONE + 3 * ONE / 4];
    let mut world = wheels_in(
        Liquid::Water,
        LOOSE | Flags::FLOATS,
        &[near_corner, far_corner],
        &pack,
    );
    world.sim.objects[1].flags.remove(Flags::FLOATS);
    steps(&mut world, &pack, 7);
    assert!(world.objects()[0].soak().in_liquid);
    let bottom = world.objects()[0].position()[1].0 - ONE / 4;
    assert_eq!(world.sunk(0), Some(SURFACE - bottom));
    assert_eq!(world.sunk(1), None, "bit 26 is clear");
    assert_eq!(world.liquid_drag(0), Some(6_553));
    assert_eq!(
        world.liquid_drag(1),
        Some(6_553),
        "the drag is the liquid's for both"
    );
    let rising = &world.objects()[0];
    assert!(
        rising.is_aloft() && rising.velocity()[1].0 > 0 && bottom > 0,
        "it has been to the bottom and is on its way up"
    );
    steps(&mut world, &pack, 40);
    let sunk = &world.objects()[1];
    assert_eq!(
        (sunk.position()[1].0, sunk.is_aloft()),
        (ONE / 4, false),
        "the other lies on the bottom"
    );
}

/// A drop of `liquid` over wheels that burn, as objects 0 (the wheels) and 1.
fn drop_over(liquid: Option<Liquid>, pack: &Pack) -> World {
    let mut world = wheels_in(Liquid::Water, LOOSE, &[DRY], pack);
    world.set_burning(0, (200, 1, 1));
    let above = [DRY[0], DRY[1] + ONE, DRY[2]].map(Fixed);
    world.make_drop(liquid, above, &pack.tables()).unwrap();
    world
}

#[test]
fn a_drop_of_liquid_is_made_in_the_air_and_never_lands() {
    let pack = Pack::new(&[]);
    let mut world = drop_over(Some(Liquid::Water), &pack);
    let drop = &world.objects()[1];
    assert_eq!(
        drop.kind(),
        Kind::Drop(Drop {
            liquid: Some(Liquid::Water),
            shedder_parent: None
        })
    );
    assert_eq!(drop.kind().class(), ObjectClass::Drop);
    assert_eq!(
        (drop.weight().0, drop.strength(), drop.side()),
        (655, 1_024, Side::Nobody)
    );
    assert_eq!(drop.type_number().map(TypeNumber::get), Some(647));
    assert_eq!(drop.model(), drop.type_number());
    assert_eq!(drop.picture().map(|picture| picture.number), Some(24));
    assert!(drop.is_aloft() && drop.flags().contains(Flags::STAYS_ALOFT));
    steps(&mut world, &pack, 30);
    assert!(
        world.objects()[1].is_gone(),
        "destroyed where it meets the ground"
    );
    assert!(
        world.objects()[0].flags().contains(Flags::BURNING),
        "it fell through the wheels: the word at offset 0 of its record names no object, and they have no parent"
    );
}

#[test]
fn a_drop_puts_a_fire_out_and_one_of_a_liquid_that_harms_hits_what_it_meets() {
    let pack = Pack::new(&[]);
    let mut world = drop_over(Some(Liquid::Water), &pack);
    world.hand_on([(0, 0), (1, 1)], &pack.tables());
    assert!(!world.objects()[0].flags().contains(Flags::BURNING));
    assert!(destroyed(&world, 1));

    let mut world = drop_over(Some(Liquid::Lava), &pack);
    world.shield(0, 100, &pack.tables());
    world.hand_on([(0, 0), (1, 1)], &pack.tables());
    assert!(
        world.objects()[0].flags().contains(Flags::BURNING),
        "lava puts nothing out"
    );
    assert_eq!(world.objects()[0].part_marks().shield, 80, "and hits for 20");
    assert!(destroyed(&world, 1));

    let mut world = drop_over(None, &pack);
    assert_eq!(world.objects()[1].type_number(), None, "liquid 7 has no type");
    world.hand_on([(0, 0), (1, 1)], &pack.tables());
    assert!(world.objects()[0].flags().contains(Flags::BURNING));
    assert!(!destroyed(&world, 1), "a drop of liquid 7 does nothing");
}

#[test]
fn acid_leaves_an_object_its_shadow_and_a_pickup_in_sight() {
    let pack = Pack::new(&[]);
    let mut world = wheels_in(Liquid::Acid, LOOSE, &[IN_POOL], &pack);
    steps(&mut world, &pack, 1);
    assert!(world.objects()[0].soak().in_liquid);
    assert!(!world.objects()[0].has_no_shadow());

    for (liquid, hidden) in [(Liquid::Water, true), (Liquid::Acid, false)] {
        let pickup = tanks::placed_pickup(4, IN_POOL);
        let mut world = world_in(liquid, &[(Array::Pickups, &[&pickup])], &[], &pack);
        world.step_pickup(0);
        assert!(!world.objects()[0].is_hidden(), "out of the liquid it is shown");
        world.sim.objects[0].soak = Soak {
            in_liquid: true,
            pieces: 0,
            liquid: Some(liquid),
        };
        world.step_pickup(0);
        assert_eq!(world.objects()[0].is_hidden(), hidden, "{liquid:?}");
    }
}

#[test]
fn a_drop_is_destroyed_once_its_animation_stops_or_bit_27_is_set() {
    let pack = Pack::new(&[]);
    let mut world = wheels_in(Liquid::Water, LOOSE, &[DRY], &pack);
    let high = [DRY[0], DRY[1] + 100 * ONE, DRY[2]].map(Fixed);
    world.make_drop(Some(Liquid::Mud), high, &pack.tables()).unwrap();
    steps(&mut world, &pack, 15);
    assert!(!destroyed(&world, 1), "8 frames of 2 steps each");
    steps(&mut world, &pack, 1);
    assert!(destroyed(&world, 1));

    let mut world = wheels_in(Liquid::Water, LOOSE, &[DRY], &pack);
    world.make_drop(Some(Liquid::Mud), high, &pack.tables()).unwrap();
    world.sim.objects[1].flags.insert(Flags::SHEDS_PIECES);
    steps(&mut world, &pack, 1);
    assert!(destroyed(&world, 1));
}
