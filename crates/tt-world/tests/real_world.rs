//! Builds the world of each of the 40 levels of a player's own image of the retail CD and steps
//! it once. The tests are ignored unless asked for, and take the image from `OPENTANK_IMAGE`,
//! the path of an `.mds` descriptor or a `.cue` sheet:
//!
//! ```sh
//! OPENTANK_IMAGE=/path/to/TANKTICS.mds cargo test -p tt-world -- --ignored
//! ```
//!
//! Only counts and hashes of what was built are asserted; no game data lives here.

mod common;

use common::{tables, worlds};

use std::collections::BTreeMap;

use tt_disc::testutil::real;
use tt_formats::StableHash as _;
use tt_formats::era::EraSet;
use tt_formats::frames::FrameTable;
use tt_formats::model::FaceFlags;
use tt_formats::objects::PartKind;
use tt_formats::objects::TypeNumber;
use tt_formats::tiles::Piece;
use tt_formats::trig::TrigTable;
use tt_world::drive::DriveFlags;
use tt_world::effect::Picture;
use tt_world::local::steer::{Keys, Steering};
use tt_world::order::{Action, Order};
use tt_world::{Bounds, Flags, Kind, LOCAL_PLAYER, PartBits, Sprite, World};

/// The stable hash of the objects of every level as the loader leaves them, in pack order
/// and all in one: their kinds, types, flags, positions, turns, matrices, boxes and parents.
/// It is this crate's own and pins no picture of the original's.
const WORLDS_AS_LOADED: &str = "2b907640c249674c3a4601fcb1e4b169b50c5f4decc0dd1f3624c84247a06c00";

/// The same after one step.
const WORLDS_AFTER_A_STEP: &str = "235e1cbfea5491a6efe1cf22d58cc00b13b8291af36a8ddb335ec4b134122897";

/// How many objects of each sort the 40 levels make between them.
const OBJECTS: [(&str, usize); 26] = [
    ("array 18's base", 1),
    ("array 18's holder", 1),
    ("array 18's middle", 1),
    ("array 18's top", 1),
    ("boulder", 302),
    ("carrier", 40),
    ("crate", 331),
    ("flyer", 40),
    ("funnel", 31),
    ("gate", 81),
    ("gate fence", 162),
    ("gate tower", 162),
    ("hopper", 31),
    ("magnet", 40),
    ("part", 1_714),
    ("part-o-matic", 31),
    ("pickup", 146),
    ("projectile", 2),
    ("receiver", 63),
    ("receiver piece", 189),
    ("ring", 31),
    ("sheep", 476),
    ("switch", 308),
    ("tank", 263),
    ("transmitter", 35),
    ("wall", 976),
];

/// How many objects with no parent have [`Flags::PLACE_AGAIN`] set as loaded: 4 loose parts,
/// the 263 tanks, the 146 pickups, the flyer and the carrier of the 40 cranes, the 976 walls,
/// the 331 crates, the 35 transmitters, the 476 sheep, the holder and the funnel of the 31
/// part-o-matics, the holders of the 63 receivers, the five objects of the 81 gates, and the
/// holder of the one turret.
const TO_REST: usize = 4 + 263 + 146 + 2 * 40 + 976 + 331 + 35 + 476 + 2 * 31 + 63 + 5 * 81 + 1;

/// How many loose parts start with [`PartBits::NO_STEER`] set, and so fall without steering
/// towards a tank: each takes its record's part bits in place of its maker's, and 15 records
/// have that flag. The other 400 steer as they fall.
const LOOSE_PARTS_NOT_STEERING: [usize; 2] = [15, 400];

/// How many objects of each sort the first step moves. The crates are rested on the ground and the
/// cranes' carriers set over it; none of the 35 transmitters moves, and 2 of the 162 towers of
/// gates do; all 146 pickups start in the air and land on this step, 143 of them where their
/// records put them and 3 lower; the loose parts and boulders are pushed down the slopes they lie
/// on, landed where they reach into the ground, or lifted by the map's edge. Every tank starts in
/// the air and falls an eighth of a map point: 257 land where their records put them, and the 6
/// that start higher keep falling, with their 30 parts. The other 136 parts are loose, and every
/// part above the first on a tank, 1,036 of the 1,299 on the 263 tanks, rises with the 32,768 a
/// step its fitting gave it. The sheep are moved on every step, and 12 of them are rested on the
/// ground by the first. The ring and the hopper of each part-o-matic turn, and its holder and its
/// funnel stay where they were made. The 63 rings of petals and the 63 cores of the receivers on 24
/// levels turn about their y axes.
const MOVED_BY_THE_FIRST_STEP: [(&str, usize); 12] = [
    ("boulder", 22),
    ("carrier", 40),
    ("crate", 110),
    ("flyer", 40),
    ("gate tower", 2),
    ("hopper", 31),
    ("magnet", 40),
    ("part", 1_175),
    ("receiver piece", 126),
    ("ring", 31),
    ("sheep", 12),
    ("tank", 6),
];

/// How many steps the levels are left to themselves for.
const STEPS_LEFT_ALONE: usize = 60;

/// The projectiles the first armed tank of level 12 makes in 200 steps of an attack on a
/// place three map points up x from it, those the tanks of the other player make in those
/// steps, at the sheep and loose parts their own searches find, and the samples the level
/// starts, the sounds of landings and bounces among them.
const SHOTS_AND_SOUNDS_OF_AN_ATTACK: (usize, usize, usize) = (71, 28, 161);

/// Where that tank and each projectile in flight are after each of those steps.
const FLIGHTS_OF_AN_ATTACK: &str = "794061cfdfa01d7a3231c8596f450daebff2b2c2d564936066303ca41df5c456";

/// How many objects of each sort are then more than a square, along x or z, from where
/// their level put them: the ones that slid down a slope, 10 of the parts through a liquid,
/// and the sheep that have walked further than that. Some of the parts are there only for
/// what the tanks of the players away from the keyboard do in those steps.
const SLID: [(&str, usize); 3] = [("boulder", 10), ("part", 33), ("sheep", 273)];

/// How many objects have been in each liquid by then, by the liquid's number and the
/// object's sort: the loose parts and pickups that lie in pools, one tank, and three of the
/// projectiles fired in those steps.
const SOAKED: [((u8, &str), usize); 8] = [
    ((0, "projectile"), 1),
    ((1, "part"), 43),
    ((1, "pickup"), 3),
    ((1, "tank"), 1),
    ((2, "part"), 2),
    ((3, "projectile"), 2),
    ((4, "part"), 4),
    ((5, "part"), 5),
];

/// How many parts are marked to run out: the parts of the tanks whose era is another than
/// that of the player at the keyboard. A loose part takes its record's part bits in place of
/// the mark, and no record on the disc has [`PartBits::RUNS_OUT`].
const PARTS_OF_ANOTHER_ERA: usize = 1_096;

/// How many objects of each sort are still moving then. The six flyers of the future spin by
/// 170 a step, and each turns its carrier and its magnet with it. Five loose parts lie in
/// pools, one on level 2, three on level 11 and one on level 17: on the bottom of a pool the
/// liquid's drag takes the place of the ground's, and they slide on. One of level 14 lies on a
/// slope that pushes it against the map's edge. Two tanks of level 0 and two of level 19
/// start from 29 to 632 map points above the ground and are still falling, an eighth of a
/// point a step, with their 20 parts. The original's do the same: its loader takes a tank's
/// height from its record and nothing sets these four on the ground. A tank of level 4 on
/// amphibious wheels, floating since its radar went on, bobs in a pool with its 4 parts. The
/// ring and the hopper of every part-o-matic turn for as long as the level runs, and so do
/// the 262 radar dishes that have a speed. The projectiles in flight and some more parts move
/// with the fire of the tanks of the players away from the keyboard. Six of the projectiles
/// are the Hunter Killers of level 23, which circle their targets. The sheep walk, turn and
/// hop, and the petals and core of every receiver spin.
const STILL_MOVING: [(&str, usize); 10] = [
    ("carrier", 6),
    ("flyer", 6),
    ("hopper", 31),
    ("magnet", 6),
    ("part", 294),
    ("projectile", 46),
    ("receiver piece", 126),
    ("ring", 31),
    ("sheep", 314),
    ("tank", 5),
];

/// How many more object numbers the levels have in use after those steps: those the
/// projectiles made in those steps took. The count follows the random numbers, which
/// every idle terrain sprite of type 78 and every sheep that chooses a step draws.
const MADE: usize = 184;

/// How many more objects of each sort are gone by then than as the levels loaded: a loose
/// part of level 18, which a boulder comes down on, two more parts, and the projectiles
/// that have ended.
const GONE: [(&str, usize); 2] = [("part", 3), ("projectile", 122)];

/// How many objects of each armour class the 40 levels make between them.
const ARMOUR_CLASSES: [usize; 7] = [3_490, 579, 486, 426, 370, 107, 0];

/// How many objects of each sort have lost strength by then: the loose part that lies in
/// acid, which is hit while it throws off pieces, and the loose parts and sheep that the
/// tanks of the players away from the keyboard find and fire on.
const HARMED: [(&str, usize); 2] = [("part", 16), ("sheep", 11)];

/// The objects of every level after those steps.
const WORLDS_LEFT_ALONE: &str = "c9c705e50338be37c7ad130139d9ec1e514e6869e62aa2943e5f2a1b6495aadd";

/// The stable hash of the terrain sprites of every level, in pack order and all in one: their
/// types, models, map points and positions. It is this crate's own.
const SPRITES_AS_LOADED: &str = "93ce9d762304b11670c8f01e0b350a28313119ecddf2c8765a9509c58f0ebb56";

/// How many systems of liquid the 40 levels hold between them, each with one pool shown.
const POOLS: usize = 396;

/// The squares of the 40 levels the water loader leaves with no ground.
const SQUARES_WITH_NO_GROUND: usize = 39_397;

/// The stable hash of the liquids of every level as loaded, in pack order and all in one:
/// each pool's liquid, level, pixel, reach, pieces and animation, and the wave presets. It is
/// this crate's own.
const LIQUIDS_AS_LOADED: &str = "8d682e9b0b638cacc64eecb5f6f7261cafd0914f6b095934b872cd15623da903";

/// The stable hash of where the flyer of level 0 is after each of 30 steps with the right
/// arrow held and 30 more with nothing held. It is this crate's own.
const FLYER_STEERED_RIGHT: &str = "f58652ac7e2a85080414667406082cbc26ae03e0382a4070e9b91098d9a74b38";

/// The stable hash of the way the search finds for the first tank of player 0 on level 0, from
/// its square to the one 4 squares up x and 3 up z. It is this crate's own.
const WAY_OF_THE_FIRST_TANK: &str = "70568c683e71d02ca043ac008672354a14dc25db50d23118434d5c0b4b1677ce";

/// The positions of the first tank of player 0 on level 0 and of the tank nearest it after
/// each step of the first one's drive to within 3 map points of the other's square.
const PATHS_OF_TWO_TANKS_THAT_MEET: &str = "8d54c09e8c6b54dbb38e273a76baf7bc709e6ec95c4507bf8df0ce68ffd321d5";

/// The position and y angle of the first tank of player 0 on level 0 after each step of
/// its drive 4 squares up x and 3 up z.
const PATH_OF_THE_FIRST_TANK: &str = "29dd01c6ffe779f979085ac6c85e639cddba1cb9b99d459c28403239e216c4be";

/// The first level on which a player has a tank on wheels that hover, and the positions of
/// the first such tank after each of the 40 steps that follow an order 2 squares up x.
const HOVERING_TANK: (usize, &str) = (
    5,
    "7faeb6819c498df59e7b76658e1c36898e028630c3fd78b59e6dc597889422f3",
);

/// How many terrain sprites the 40 levels hold between them.
const SPRITES: usize = 15_374;

fn sort(kind: Kind) -> &'static str {
    match kind {
        Kind::Part(_) => "part",
        Kind::Flyer => "flyer",
        Kind::Magnet => "magnet",
        Kind::Carrier => "carrier",
        Kind::Boulder(_) => "boulder",
        Kind::Sheep(_) => "sheep",
        Kind::Machine(_) => "part-o-matic",
        Kind::Ring => "ring",
        Kind::Hopper => "hopper",
        Kind::Funnel => "funnel",
        Kind::Wall => "wall",
        Kind::Crate => "crate",
        Kind::Transmitter(_) => "transmitter",
        Kind::Switch(_) => "switch",
        Kind::Tank => "tank",
        Kind::Pickup(_) => "pickup",
        Kind::Receiver(_) => "receiver",
        Kind::ReceiverPiece(_) => "receiver piece",
        Kind::GateHolder(_) => "gate",
        Kind::GateTower => "gate tower",
        Kind::GateFence(_) => "gate fence",
        Kind::TurretHolder(_) => "array 18's holder",
        Kind::TurretBase => "array 18's base",
        Kind::TurretMiddle => "array 18's middle",
        Kind::TurretTop(_) => "array 18's top",
        Kind::Shot(_) => "projectile",
        _ => "another",
    }
}

#[test]
#[ignore = "needs OPENTANK_IMAGE"]
fn every_terrain_sprite_resolves_to_a_picture_and_stands_on_the_ground() {
    let disc = tables();
    let tables = disc.tables();
    assert_eq!(disc.pictures.pictures().len(), 215);
    let worlds = worlds(&tables);
    let levels = real::levels();

    let mut sprites = 0;
    let mut from_another_era = Vec::new();
    for (number, (world, level)) in worlds.iter().zip(&levels).enumerate() {
        assert_eq!(
            world.sprites().len(),
            level.objects.terrain_sprites().len(),
            "level {number}"
        );
        sprites += world.sprites().len();
        for sprite in world.sprites() {
            let picture = disc
                .pictures
                .of_type(sprite.model())
                .unwrap_or_else(|| panic!("level {number}: model {} has a picture", sprite.model().get()));
            let [x, y, z] = sprite.position();
            let lowest = Bounds::of_picture(picture.rectangle()).lowest[1];
            assert_eq!(
                y.0 + lowest.0,
                world.map().ground_at(x, z).height.0,
                "level {number}: the lowest y of the box is on the ground"
            );
            let set = picture.set();
            if set != EraSet::Shared && set != EraSet::from(level.header.era) {
                from_another_era.push((number, set));
            }
        }
    }
    assert_eq!(sprites, SPRITES);
    let all: Vec<&[Sprite]> = worlds.iter().map(World::sprites).collect();
    assert_eq!(all.stable_hash_hex(), SPRITES_AS_LOADED);
    let stone_age_in = |level: usize| {
        let found = from_another_era.iter();
        found.filter(|found| **found == (level, EraSet::StoneAge)).count()
    };
    assert_eq!(stone_age_in(6) + stone_age_in(9) + stone_age_in(10), 5);
    let modern_in_11 = from_another_era
        .iter()
        .filter(|found| **found == (11, EraSet::Modern))
        .count();
    assert_eq!(modern_in_11, 104);
    assert_eq!(from_another_era.len(), 5 + 104);
}

/// How many loose parts of `levels` start with [`PartBits::NO_STEER`] set, and how many
/// without.
fn loose_parts_by_steering(levels: &[Vec<tt_world::Object>]) -> [usize; 2] {
    let loose = levels.iter().flatten().filter(|object| {
        matches!(object.kind(), Kind::Part(_)) && object.parent().is_none() && !object.is_gone()
    });
    let still = loose
        .clone()
        .filter(|object| object.part_marks().bits.contains(PartBits::NO_STEER));
    let still = still.count();
    [still, loose.count() - still]
}

#[test]
#[ignore = "needs OPENTANK_IMAGE"]
fn every_level_makes_its_objects_and_is_left_alone_for_60_steps() {
    let disc = tables();
    let tables = disc.tables();
    let mut worlds = worlds(&tables);
    for world in &mut worlds {
        world.open_ground(disc.wheels.records(), disc.engines.records());
    }

    let mut sorts: BTreeMap<&str, usize> = BTreeMap::new();
    for object in worlds
        .iter()
        .flat_map(World::objects)
        .filter(|object| !object.is_gone())
    {
        *sorts.entry(sort(object.kind())).or_default() += 1;
    }
    assert_eq!(sorts.into_iter().collect::<Vec<_>>(), OBJECTS);
    let objects = |worlds: &[World]| -> Vec<Vec<tt_world::Object>> {
        worlds.iter().map(|world| world.objects().to_vec()).collect()
    };
    let loaded = objects(&worlds);
    assert_eq!(loaded.stable_hash_hex(), WORLDS_AS_LOADED);
    let mut classes = [0; ARMOUR_CLASSES.len()];
    for object in loaded.iter().flatten().filter(|object| !object.is_gone()) {
        classes[usize::from(object.armour().class)] += 1;
    }
    assert_eq!(classes, ARMOUR_CLASSES);
    let to_rest =
        |object: &&tt_world::Object| object.parent().is_none() && object.flags().contains(Flags::PLACE_AGAIN);
    assert_eq!(loaded.iter().flatten().filter(to_rest).count(), TO_REST);
    assert_eq!(loose_parts_by_steering(&loaded), LOOSE_PARTS_NOT_STEERING);

    for world in &mut worlds {
        world.step(&tables);
    }
    let stepped = objects(&worlds);
    assert_eq!(stepped.stable_hash_hex(), WORLDS_AFTER_A_STEP);
    let by_sort = |before: &[Vec<tt_world::Object>],
                   after: &[Vec<tt_world::Object>],
                   counts: fn(&tt_world::Object, &tt_world::Object) -> bool| {
        let mut sorts: BTreeMap<&str, usize> = BTreeMap::new();
        let levels = before.iter().zip(after);
        for (before, after) in levels.flat_map(|(before, after)| before.iter().zip(after)) {
            if counts(before, after) {
                *sorts.entry(sort(after.kind())).or_default() += 1;
            }
        }
        sorts.into_iter().collect::<Vec<_>>()
    };
    let moved = |before: &tt_world::Object, after: &tt_world::Object| before.matrix() != after.matrix();
    assert_eq!(by_sort(&loaded, &stepped, moved), MOVED_BY_THE_FIRST_STEP);

    for _ in 1..STEPS_LEFT_ALONE {
        for world in &mut worlds {
            world.step(&tables);
        }
    }
    let left_alone = objects(&worlds);
    assert_eq!(left_alone.stable_hash_hex(), WORLDS_LEFT_ALONE);
    let harmed = |before: &tt_world::Object, after: &tt_world::Object| {
        sort(before.kind()) == sort(after.kind()) && after.strength() < before.strength()
    };
    assert_eq!(by_sort(&loaded, &left_alone, harmed), HARMED);
    let slid = |before: &tt_world::Object, after: &tt_world::Object| {
        let square = tt_formats::Fixed::ONE.0;
        let (from, to) = (before.matrix().translation(), after.matrix().translation());
        let same = sort(before.kind()) == sort(after.kind()) && after.parent().is_none();
        same && ((to[0] - from[0]).abs() > square || (to[2] - from[2]).abs() > square)
    };
    let mut soaked: BTreeMap<(u8, &str), usize> = BTreeMap::new();
    for object in left_alone.iter().flatten() {
        if let Some(liquid) = object.soak().liquid {
            *soaked.entry((liquid.raw(), sort(object.kind()))).or_default() += 1;
        }
    }
    assert_eq!(soaked.into_iter().collect::<Vec<_>>(), SOAKED);
    let runs_out = |object: &&tt_world::Object| object.part_marks().bits.contains(PartBits::RUNS_OUT);
    assert_eq!(
        left_alone.iter().flatten().filter(runs_out).count(),
        PARTS_OF_ANOTHER_ERA
    );
    assert_eq!(by_sort(&loaded, &left_alone, slid), SLID);
    let made = left_alone
        .iter()
        .zip(&loaded)
        .map(|(after, before)| after.len() - before.len());
    let gone = |worlds: &[Vec<tt_world::Object>]| {
        let mut sorts: BTreeMap<&str, usize> = BTreeMap::new();
        for object in worlds.iter().flatten().filter(|object| object.is_gone()) {
            *sorts.entry(sort(object.kind())).or_default() += 1;
        }
        sorts
    };
    let mut gone_since = gone(&left_alone);
    for (sort, count) in gone(&loaded) {
        *gone_since.entry(sort).or_default() -= count;
    }
    gone_since.retain(|_, count| *count != 0);
    assert_eq!(made.sum::<usize>(), MADE);
    assert_eq!(gone_since.into_iter().collect::<Vec<_>>(), GONE);
    for world in &mut worlds {
        world.step(&tables);
    }
    assert_eq!(by_sort(&left_alone, &objects(&worlds), moved), STILL_MOVING);
}

#[test]
#[ignore = "needs OPENTANK_IMAGE"]
fn every_level_makes_the_liquid_pieces_its_water_header_counts() {
    let disc = tables();
    let tables = disc.tables();
    let worlds = worlds(&tables);
    let levels = real::levels();
    let mut pools = 0;
    for (number, (world, level)) in worlds.iter().zip(&levels).enumerate() {
        let liquids = world.liquids();
        let pieces: usize = liquids.pools().iter().map(|pool| pool.pieces().len()).sum();
        assert_eq!(
            u32::try_from(pieces),
            Ok(level.water.piece_count),
            "level {number}"
        );
        assert_eq!(liquids.pools().len(), level.water.systems.len(), "level {number}");
        assert!(
            liquids.pools().iter().all(|pool| !pool.pieces().is_empty()),
            "level {number}"
        );
        pools += liquids.pools().len();
    }
    assert_eq!(pools, POOLS);
    let all: Vec<&tt_world::Liquids> = worlds.iter().map(World::liquids).collect();
    assert_eq!(all.stable_hash_hex(), LIQUIDS_AS_LOADED);
}

#[test]
#[ignore = "needs OPENTANK_IMAGE"]
fn the_squares_under_the_liquids_other_than_acid_lose_their_ground() {
    let disc = tables();
    let tables = disc.tables();
    let side = tt_map::Map::SIDE;
    let bare: usize = worlds(&tables)
        .iter()
        .map(|world| {
            (0..side * side)
                .filter(|at| {
                    let record = world.map().record(at / side, at % side);
                    Piece::ALL.iter().any(|piece| !record.ground(*piece).has_tile())
                })
                .count()
        })
        .sum();
    assert_eq!(bare, SQUARES_WITH_NO_GROUND);
}

#[test]
#[ignore = "needs OPENTANK_IMAGE"]
fn the_set_up_leaves_48_models_unlit_and_the_water_splash_drawn_by_its_frames_flags() {
    let mut disc = tables();
    tt_world::faces::set_up(&mut disc.models, &mut disc.pictures);
    let model = |number: u16| disc.models.model(TypeNumber::new(number).unwrap());
    let unlit = (0..980)
        .filter(|number| {
            model(*number).is_some_and(|model| {
                !model.faces().is_empty()
                    && model
                        .faces()
                        .iter()
                        .all(|face| face.flags.contains(FaceFlags::NO_LIGHT))
            })
        })
        .count();
    assert_eq!(
        unlit, 64,
        "the 48 of the list and those whose faces are all team faces"
    );
    let splash = disc.pictures.of_type(TypeNumber::new(640).unwrap()).unwrap();
    assert_eq!(splash.flags().bits(), 24_602);
    let frames: FrameTable = real::pack().read().expect("the frames parse");
    let first = |number: u8| Picture::start(number).and_then(Picture::shown).unwrap();
    for animation in [31, 24] {
        assert!(
            (first(animation)..first(animation) + 8).all(|frame| frames
                .get(frame)
                .unwrap()
                .kind
                .flags()
                .bits()
                == 16),
            "every frame of animation {animation} draws as a solid copy over the face's 24,602"
        );
    }
    let tinted = model(576).unwrap();
    assert!(
        tinted
            .faces()
            .iter()
            .all(|face| face.colour == 100 && face.flags.contains(FaceFlags::BLENDED))
    );
    assert_eq!((tinted.faces()[0].flags & FaceFlags::TABLE_B).bits(), 8_192);
}

#[test]
#[ignore = "needs OPENTANK_IMAGE"]
fn the_map_s_low_x_edge_stops_a_box_and_lets_it_slide_by_the_tables_steps() {
    const WEIGHT: i32 = 6_553;
    let disc = tables();
    let cases = [
        ([-65_536, 0, 5_750], [-7, 0, 0]),
        ([-65_536, 0, 6_000], [-7, 0, 8_309]),
        ([-65_536, 0, 8_000], [-7, 0, 8_220]),
        ([-65_536, 0, 20_000], [-7, 0, 20_776]),
        ([-65_536, 0, 65_536], [-7, 0, 66_030]),
        ([-3_000, 0, 1_000], [0, 0, 858]),
        ([-600, 0, 600], [0, 0, 564]),
        ([-300, 0, 300], [0, 0, 0]),
    ];
    for (before, after) in cases {
        assert_eq!(
            tt_world::hit::against_wall(before, [1, 0, 0], WEIGHT, &disc.trig),
            after,
            "{before:?}"
        );
    }
}

#[test]
#[ignore = "needs OPENTANK_IMAGE"]
fn holding_right_flies_the_crane_of_level_0_and_letting_go_stops_it() {
    const STEPS: usize = 30;
    let disc = tables();
    let tables = disc.tables();
    let mut world = worlds(&tables).swap_remove(0);
    let mut steering = Steering::default();
    let place = |world: &World| -> [i32; 3] {
        let flyer = world.flyer(LOCAL_PLAYER).expect("level 0 has a crane");
        flyer.position().map(|value| value.0)
    };
    let start = place(&world);
    let mut places = Vec::new();
    for step in 0..2 * STEPS {
        let keys = if step < STEPS { Keys::RIGHT } else { Keys::empty() };
        world.steer(&mut steering, keys, [0, 0], &disc.trig);
        world.step(&tables);
        places.push(place(&world));
    }
    let [x, _, z] = places[STEPS - 1];
    assert!(
        x > start[0] && z < start[2],
        "right on the screen is up x and down z"
    );
    assert_eq!(steering, Steering::default());
    assert_eq!(
        places[2 * STEPS - 1],
        places[2 * STEPS - 2],
        "the crane has stopped"
    );
    assert_ne!(places[STEPS], places[STEPS - 1], "it runs on for a few steps");
    assert_eq!(places.stable_hash_hex(), FLYER_STEERED_RIGHT);
}

/// Whether a tank with these flags has no move asked of it or under way.
fn stands_still(flags: DriveFlags) -> bool {
    let busy = DriveFlags::MOVE_ASKED | DriveFlags::MOVING | DriveFlags::DRIVING;
    flags.contains(DriveFlags::HALTED) && !flags.intersects(busy)
}

#[test]
#[ignore = "needs OPENTANK_IMAGE"]
fn a_move_order_drives_the_first_tank_of_level_0_to_its_target() {
    const STEPS: usize = 600;
    let disc = tables();
    let tables = disc.tables();
    let mut world = worlds(&tables).swap_remove(0);
    world.open_ground(disc.wheels.records(), disc.engines.records());
    let ours =
        |object: &tt_world::Object| object.kind() == Kind::Tank && object.owner() == Some(LOCAL_PLAYER);
    let (tank, start) = world
        .numbered()
        .find(|(_, object)| ours(object))
        .map(|(number, object)| (number, object.position()))
        .expect("a tank of player 0");
    let along = |value: tt_formats::Fixed, squares: i32| {
        u16::try_from(value.0 / 256 + squares * 256).expect("on the map")
    };
    let order = Order {
        player: LOCAL_PLAYER,
        object: tank.raw(),
        action: Action::MoveToPlace {
            x: along(start[0], 4),
            z: along(start[2], 3),
            distance: 0,
        },
    };
    assert!(world.give(order));
    let mut path = Vec::with_capacity(STEPS);
    let mut step = || {
        world.step(&tables);
        let object = world.objects().get(usize::from(tank.raw())).expect("the tank");
        path.push((object.position(), object.turn().y));
        world.driver(tank).expect("a record to drive by").flags
    };
    for _ in 0..3 {
        step();
    }
    let arrived = (3..STEPS).find(|_| stands_still(step()));
    let route = world.route(tank).expect("the tank has a route record");
    assert_eq!(route.way.stable_hash_hex(), WAY_OF_THE_FIRST_TANK);
    let (first, last) = (route.way[0], route.way[route.way.len() - 1]);
    assert_eq!((last.0 - first.0, last.1 - first.1), (4, 3));

    assert!(
        arrived.is_some(),
        "the tank stands still again within {STEPS} steps"
    );
    let object = world.objects().get(usize::from(tank.raw())).expect("the tank");
    let [x, _, z] = object.position();
    let square = tt_formats::Fixed::ONE.0;
    let off = |at: tt_formats::Fixed, target: u8| (at.0 - i32::from(target) * square).abs();
    assert!(
        off(x, last.0) < square && off(z, last.1) < square,
        "within a square of the target"
    );
    assert_eq!(object.velocity(), [tt_formats::Fixed::ZERO; 3]);
    assert_eq!(path.stable_hash_hex(), PATH_OF_THE_FIRST_TANK);
}

#[test]
#[ignore = "needs OPENTANK_IMAGE"]
fn a_tank_ordered_near_another_tanks_square_goes_round_it_and_stops_short() {
    const STEPS: usize = 600;
    let disc = tables();
    let tables = disc.tables();
    let mut world = worlds(&tables).swap_remove(0);
    world.open_ground(disc.wheels.records(), disc.engines.records());
    let (mover, other) = tanks_that_meet(&world);
    let place = |world: &World, tank: tt_world::ObjectNumber| {
        let object = world.objects().get(usize::from(tank.raw())).expect("the tank");
        object.position().map(|part| part.0)
    };
    let target = place(&world, other);
    let in_256ths = |value: i32| u16::try_from(value / 256).expect("on the map");
    let order = Order {
        player: LOCAL_PLAYER,
        object: mover.raw(),
        action: Action::MoveToPlace {
            x: in_256ths(target[0]),
            z: in_256ths(target[2]),
            distance: 768,
        },
    };
    assert!(world.give(order));
    let square = tt_formats::Fixed::ONE.0;
    let overlap = |a: [i32; 3], b: [i32; 3]| (a[0] - b[0]).abs() < square && (a[2] - b[2]).abs() < square;
    let mut paths = Vec::with_capacity(STEPS);
    let mut knocked = None;
    for step in 0..STEPS {
        world.step(&tables);
        let places = (place(&world, mover), place(&world, other));
        if knocked.is_none() && places.1 != target {
            knocked = Some(step);
        }
        paths.push(places);
        let resting = [mover, other].iter().all(|tank| {
            let object = world.objects().get(usize::from(tank.raw())).expect("the tank");
            object.velocity() == [tt_formats::Fixed::ZERO; 3] && !object.is_aloft()
        });
        let driver = world.driver(mover).expect("a record to drive by");
        if step > 3 && resting && stands_still(driver.flags) {
            break;
        }
    }
    let (ends, pushed) = paths[paths.len() - 1];
    assert!(
        knocked.is_none(),
        "the squares under the other tank are shut to it"
    );
    assert!(paths.len() < STEPS, "both stand still again within {STEPS} steps");
    assert!(!overlap(ends, pushed), "they do not end inside each other");
    assert_eq!(paths.stable_hash_hex(), PATHS_OF_TWO_TANKS_THAT_MEET);
}

/// The first tank of player 0 and the tank nearest it in x and z.
fn tanks_that_meet(world: &World) -> (tt_world::ObjectNumber, tt_world::ObjectNumber) {
    let tanks = || world.numbered().filter(|(_, object)| object.kind() == Kind::Tank);
    let (mover, at) = tanks()
        .find(|(_, object)| object.owner() == Some(LOCAL_PLAYER))
        .map(|(number, object)| (number, object.position()))
        .expect("a tank of player 0");
    let apart = |object: &tt_world::Object| {
        let [x, _, z] = object.position();
        i64::from(x.0 - at[0].0).pow(2) + i64::from(z.0 - at[2].0).pow(2)
    };
    let (other, _) = tanks()
        .filter(|(number, _)| *number != mover)
        .min_by_key(|(_, object)| apart(object))
        .expect("a second tank");
    (mover, other)
}

#[test]
#[ignore = "needs OPENTANK_IMAGE"]
fn the_slope_tables_are_what_the_discs_sine_makes_of_the_nine_slopes() {
    use tt_map::Slope;
    use tt_maths::{cross, unit};
    use tt_world::hit::ground::{downhill, normal};

    const ONE: i32 = tt_formats::Fixed::ONE.0;
    const SIXTEEN_DEGREES: usize = 182;
    let pack = real::pack();
    let trig: TrigTable = pack.read().expect("the trig tables parse");
    let fall = trig.sin(SIXTEEN_DEGREES).0;
    let up = [0, ONE, 0];
    for slope in Slope::ALL {
        let (x_rise, z_rise) = slope.rise();
        let drop = if x_rise != 0 && z_rise != 0 {
            2 * fall
        } else {
            fall
        };
        let down = match slope {
            Slope::Flat => [0; 3],
            _ => [-x_rise * ONE, -drop, -z_rise * ONE],
        };
        let (pushes, _) = unit(down);
        assert_eq!(pushes, downhill(slope), "{slope:?}");
        let (stands, _) = unit(cross(cross(pushes, up), pushes));
        let stands = if slope == Slope::Flat { up } else { stands };
        assert_eq!(stands, normal(slope), "{slope:?}");
    }
}

#[test]
#[ignore = "needs OPENTANK_IMAGE"]
fn a_tank_on_wheels_that_hover_rises_three_quarters_of_a_point_when_it_is_ordered_off() {
    const STEPS: usize = 40;
    const HOVER: i32 = 49_152;
    const HOVER_WHEELS: [u8; 3] = [14, 20, 24];
    let disc = tables();
    let tables = disc.tables();
    let hovers = |world: &World, tank: &tt_world::Object| {
        let first = tank
            .parts()
            .first()
            .and_then(|part| world.objects().get(usize::from(part.raw())));
        tank.kind() == Kind::Tank
            && tank.owner().is_some_and(tt_world::Player::is_player)
            && first.is_some_and(|part| match part.kind() {
                Kind::Part(part @ tt_formats::objects::Part::Wheels(_)) => {
                    HOVER_WHEELS.contains(&part.number())
                }
                _ => false,
            })
    };
    let (level, mut world, tank) = worlds(&tables)
        .into_iter()
        .enumerate()
        .find_map(|(level, world)| {
            let tank = world.numbered().find(|(_, object)| hovers(&world, object))?.0;
            Some((level, world, tank))
        })
        .expect("a level where a player has a tank on wheels that hover");
    world.open_ground(disc.wheels.records(), disc.engines.records());
    let object = |world: &World| {
        world
            .objects()
            .get(usize::from(tank.raw()))
            .expect("the tank")
            .clone()
    };
    world.step(&tables);
    let parked = object(&world);
    assert!(
        parked.is_aloft(),
        "level {level}: bit 19 of its flags, from its wheels, keeps it in the air"
    );
    let [x, _, z] = parked.position();
    let order = Order {
        player: parked.owner().expect("an owner"),
        object: tank.raw(),
        action: Action::MoveToPlace {
            x: u16::try_from(x.0 / 256 + 2 * 256).expect("on the map"),
            z: u16::try_from(z.0 / 256).expect("on the map"),
            distance: 0,
        },
    };
    assert!(world.give(order));
    let mut path = Vec::with_capacity(STEPS);
    for _ in 0..STEPS {
        world.step(&tables);
        path.push(object(&world).position());
    }
    let flying = object(&world);
    assert!(flying.is_aloft());
    let [x, y, z] = flying.position();
    let ground = world.map().ground_at(x, z).height.0;
    let bottom = y.0 + flying.bounds().lowest[1].0;
    assert!(
        (HOVER - 2..=HOVER).contains(&(bottom - ground)),
        "level {level}: {}",
        bottom - ground
    );
    assert_eq!((level, path.stable_hash_hex().as_str()), HOVERING_TANK);
}

#[test]
#[ignore = "needs OPENTANK_IMAGE"]
fn an_attack_on_a_place_has_the_first_armed_tank_of_level_12_fire_on_it() {
    const LEVEL: usize = 12;
    const STEPS: usize = 200;
    let disc = tables();
    let tables = disc.tables();
    let mut world = worlds(&tables).swap_remove(LEVEL);
    world.open_ground(disc.wheels.records(), disc.engines.records());
    let is_weapon = |part: &tt_world::ObjectNumber| {
        let kind = world.objects()[usize::from(part.raw())].kind();
        matches!(kind, Kind::Part(part) if part.kind() == PartKind::Weapon)
    };
    let armed = |object: &&tt_world::Object| {
        let ours = object.kind() == Kind::Tank && object.owner() == Some(LOCAL_PLAYER);
        ours && object.parts().iter().any(is_weapon)
    };
    let tank = world
        .objects()
        .iter()
        .position(|object| armed(&object))
        .expect("an armed tank");
    let start = world.objects()[tank].position();
    let along = |value: tt_formats::Fixed, squares: i32| {
        u16::try_from(value.0 / 256 + squares * 256).expect("on the map")
    };
    let order = Order {
        player: LOCAL_PLAYER,
        object: u16::try_from(tank).expect("an object number"),
        action: Action::AttackPlace {
            x: along(start[0], 3),
            y: along(start[1], 0),
            z: along(start[2], 0),
        },
    };
    assert!(world.give(order));

    let shots = |world: &World| -> Vec<(usize, [tt_formats::Fixed; 3])> {
        let live = |(_, object): &(usize, &tt_world::Object)| {
            matches!(object.kind(), Kind::Shot(_)) && !object.is_gone()
        };
        let objects = world.objects().iter().enumerate().filter(live);
        objects
            .map(|(number, object)| (number, object.position()))
            .collect()
    };
    let own = |world: &World, shot: usize| {
        let Kind::Shot(shot) = world.objects()[shot].kind() else {
            return false;
        };
        let weapon = shot.thrower.map(|thrower| &world.objects()[thrower.index()]);
        weapon
            .and_then(tt_world::Object::parent)
            .map(tt_world::ObjectNumber::index)
            == Some(tank)
    };
    let (mut made, mut others, mut sounds) = (0, 0, 0);
    let mut flying: Vec<usize> = Vec::new();
    let mut flights = Vec::with_capacity(STEPS);
    for _ in 0..STEPS {
        world.step(&tables);
        let now = shots(&world);
        for (number, _) in now.iter().filter(|(number, _)| !flying.contains(number)) {
            if own(&world, *number) {
                made += 1;
            } else {
                others += 1;
            }
        }
        flying = now.iter().map(|(number, _)| *number).collect();
        sounds += world.sounds().len();
        flights.push((world.objects()[tank].position(), now));
    }
    assert_eq!((made, others, sounds), SHOTS_AND_SOUNDS_OF_AN_ATTACK);
    assert_eq!(flights.stable_hash_hex(), FLIGHTS_OF_AN_ATTACK);
}
