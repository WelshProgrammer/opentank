//! Builds the map of each of the 40 levels of a player's own image of the retail CD. The tests
//! are ignored unless asked for, and take the image from `OPENTANK_IMAGE`, the path of an
//! `.mds` descriptor or a `.cue` sheet:
//!
//! ```sh
//! OPENTANK_IMAGE=/path/to/TANKTICS.mds cargo test -p tt-map -- --ignored
//! ```
//!
//! Only counts and hashes of what was built are asserted; no game data lives here.

use std::collections::BTreeMap;

use sha2::{Digest as _, Sha256};
use tt_disc::testutil::real;
use tt_formats::hash::hex;
use tt_formats::kali::LevelNumber;
use tt_formats::level::{Level, Terrain};
use tt_formats::parallel;
use tt_formats::{Fixed, StableHash};
use tt_map::{GroundAt, Map};
use tt_random::Random;

/// The SHA-256 of level 0's squares as `tanktics.exe` itself leaves them.
const FIRST_LEVEL: &str = "a708e072bad6e4ef7ac9daef178523fb015d44d612a289a8cab7bc6f67237dfd";

/// The SHA-256 of level 39's squares as `tanktics.exe` itself leaves them.
const LAST_LEVEL: &str = "070909f5e6c2835a8e5107bb41d908fe4275fbdef27d1ee916435f2f1bd17dbb";

/// The SHA-256 of the squares of all 40 levels as one stream, as `tanktics.exe` itself leaves
/// them.
const ALL_LEVELS: &str = "a57626cab198a889df5d11da411b4089c196c99998185b365ff4eb9bbdf9f444";

/// The stable hash of each level's map, in pack order.
const MAP_HASHES: [&str; LevelNumber::COUNT] = [
    "c1386281f03ed089377a6d40b9a23407f3d6571a1d5ad6d2a3b51a384940d600",
    "1573b3c5a298384ff0c14b2aa59ff4db3474171747c484b2eabdb2f6ca5b03ab",
    "d7621871d866cbb1ce37ffa52296e48da03eed3651a40a648f5dbfa2a167a47b",
    "9777261c0264314d502775c3ca5069a322db2227e46cbf9d31bc5340a34d50f9",
    "b89a043896a0ef68911c891af1c70fc413e9a2cf7c4fc20343b3fd58ea58ddf2",
    "ae4da6f49d3b130281570c5deec76b6f695d5c858f35e0d0338d65ba566b8638",
    "4eaa309d64321b8565d750422310bae13c480dae7099c29e81844a2a72d0565a",
    "cd1d2c999f5120801aa66681ee3d79c161bf6b5e3b338024e08e65d777c3fd29",
    "66aad6c2793a5c709487a4c485f96056e0e8d2d109b2004cd8c19eaeb520b615",
    "2d3ea72714595d397e37318ee0f91bdd7e99778197d72673a4128dd8e49f4431",
    "4418337bb5adbdf4114703a8a838435e3c72bf9cd4e3ede44eddf8fc2e1ee4a0",
    "3d4949160e95008c0342c09f5de802f114a732e3943ec29e26d979170870f25c",
    "3ed0384513a69ab2a569be30bcdc93e5574b61464ad2e1e76f7735a0b5a45f1b",
    "1d4c635fa36b78cf5fc5ce4ca018f969b38e2e13381b9b4ab1bbc4b3fc9a1d23",
    "3204fd02d5991e81b46e11db0f34980cf1974b068011839805644b3a99c922ba",
    "7ce0da48aea80fc3cc89deaf4c2982269e9a1ded3f453862a15bd2f6ec954320",
    "a977e9195cbb0922bdd6952c11cc6d5bb26788c8e9ef90d7b4863da7812d07e9",
    "33dad50581a73f6730057d35fd638bf5158ab09c733eb4f196c888ce5e361eef",
    "985b5fe801f7b4fe3c28330d5bd45acc312f78a37ac9023fed9e112feab7e480",
    "644c670004a9182fdae7799e910a2b7359953850d21cdd776cc73782b301b5b4",
    "6b600a79e70427e5a8d18350ee5b0508db7b3bb2034e3752fa0c62d093387d6b",
    "967120cda836c5b5cf019868c2ed9867274418bb01ce3b587db1d35aeef6b3fd",
    "0d80fd47d6cb8f12bbf2364636bce6718b684fcc6c3783b1b39c8d62a948b4a1",
    "d399d8e4eda79f00079c058a83c0c2e26fd01d3aa9e5a8f3ed0ac2b51d68226e",
    "82241bc7435f7703a366af278291e5eff4cb1f8f388048f9a34da7b6f48dc6ae",
    "63611dd99a46bbdf7aa497715bc220ce4e9fa62ce391c3a1d0371e029eeab11d",
    "5c14e7c6769246fe9de2e06551c09959b6b09e0a00f56fbed8ca4fd235dabf45",
    "def1ed9e91554c1dca129b03403289efe54811e5abc6eb539dded987a5e75364",
    "7861c1b95cde1ae5819f4a30878160552d73a0d0d9b6ad48dd4a0e3d4afd9ae8",
    "876673a99a4a2f22457fd6c66d23319e8b263254f901eb0f0d66627ca14e3e91",
    "8bd7fc2276cce60225d51cb0796006c3538c7612737ab349b8093e744d3c7485",
    "ebeadd77d6ab332cc2a7e67a02d56c0186f7dd8a9c8d6595eb0c6851d894222a",
    "f92978e51353fef76fe20813021129737c0b4f1ea99ab74bebae502572f6c2cd",
    "d869f7e5b693a7353e57030457901d7acbdbb268bf2c93d60a98abdbf0813b94",
    "ca2ab9a15c0eedc3a1a0437130684fcbf356aaab3d1f053da1e1633e3c609162",
    "02383f0eeb1e3541acf3ee16013b3da0f35fcff2707a9636296173429519be40",
    "589c87683e2323f254be17104ef6a0b65037e0f795466599173643d0371a8683",
    "cff73a9a0b320f6d5cebd4033fd5c0d1260c42a0d418a37a70a8e224805bdc1a",
    "b42161fceea6fbee2c59503f3f462ceb34e856c1efbb8ab39f035ddff9e835df",
    "3225131063d0feca64f8feb192e2f85ee1b11e74ed198a1e0e9f9a52575e5d33",
];

/// The stable hash of the ground under eight places of every square of every level.
const GROUND_HASH: &str = "41402682e8258221993a8627ec663789d4758e9a502a8eb4bea8b86622a81c1c";

/// Squares on the disc.
const SQUARES: usize = 476_693;

/// Squares on the disc whose shape or ground bytes differ once blending has run.
const BLENDED_SQUARES: usize = 56_451;

/// Squares on the disc that come out differently when blending starts from a seed of 0.
const SQUARES_THE_SEED_CHANGES: usize = 589;

/// How many squares on the disc have each of the flat shape and the six rare ones.
const SHAPE_COUNTS: [(u8, usize); 7] = [
    (0, 264_528),
    (36, 61),
    (38, 4),
    (42, 245),
    (44, 12),
    (45, 35),
    (46, 80),
];

/// Shapes the levels on the disc use.
const SHAPES_IN_USE: usize = 24;

/// Numbers the 40 levels draw while blending, the most one level draws, and how many levels
/// draw none.
const DRAWS: usize = 141;
const MOST_DRAWS: usize = 16;
const LEVELS_WITHOUT_A_DRAW: usize = 10;

/// Bytes hashed for a square: its shape, then the ground bytes and `other` numbers of its
/// pieces.
const SQUARE_BYTES: usize = 7;

const SHAPE_AT: usize = 6;
const GROUND_AT: usize = 10;

/// Places in a square where the ground is sampled, in 32nds along x and z: the four corners,
/// and two places either side of each diagonal.
const PLACES: [(i32, i32); 8] = [
    (0, 0),
    (31, 0),
    (0, 31),
    (31, 31),
    (16, 15),
    (15, 16),
    (10, 10),
    (20, 20),
];

/// The map of every level and the random source as blending left it.
fn maps_from(seed: u32) -> Vec<(Map, Random)> {
    parallel::try_map(&real::levels(), |_, level: &Level<'_>| {
        let mut random = Random::new(seed);
        Map::load(&level.terrain, &mut random).map(|map| (map, random))
    })
    .expect("every level has a map")
}

fn maps() -> Vec<Map> {
    let terrains: Vec<Terrain<'_>> = real::levels().iter().map(|level| level.terrain).collect();
    Map::load_all(&terrains).expect("every level has a map")
}

/// A square as the game's own routines were hashed: its shape, then the ground bytes and
/// `other` numbers of its pieces.
type Square = [u8; SQUARE_BYTES];

/// The squares of a map in the order they were hashed: x from 0 to width − 2 and, within each
/// x, z from 0 to height − 2.
fn squares(map: &Map) -> Vec<Square> {
    let mut squares = Vec::new();
    for x in map.square_columns() {
        for z in map.square_rows() {
            let record = map.record(x, z).bytes();
            let mut square = [record[SHAPE_AT]; SQUARE_BYTES];
            square[1..].copy_from_slice(&record[GROUND_AT..]);
            squares.push(square);
        }
    }
    squares
}

/// How many squares differ between two sets of maps of the same levels.
fn squares_that_differ(maps: &[Map], others: &[Map]) -> usize {
    maps.iter()
        .zip(others)
        .map(|(map, other)| {
            let differ = |(square, other): &(Square, Square)| square != other;
            squares(map)
                .into_iter()
                .zip(squares(other))
                .filter(differ)
                .count()
        })
        .sum()
}

/// How many numbers were drawn from the level seed to reach `random`.
fn draws(random: &Random) -> usize {
    let mut stepped = Random::new(Random::LEVEL_SEED);
    (0..=MOST_DRAWS)
        .find(|_| {
            let reached = stepped == *random;
            stepped.draw();
            reached
        })
        .expect("a level draws at most 16 numbers")
}

fn sha256(bytes: &[u8]) -> String {
    hex(&Sha256::digest(bytes))
}

#[test]
#[ignore = "needs OPENTANK_IMAGE"]
fn the_squares_are_the_ones_the_game_builds() {
    let squares: Vec<Vec<Square>> = maps().iter().map(squares).collect();
    assert_eq!(squares.len(), LevelNumber::COUNT);
    assert_eq!(squares.iter().map(Vec::len).sum::<usize>(), SQUARES);
    assert_eq!(sha256(squares[0].as_flattened()), FIRST_LEVEL, "level 0");
    assert_eq!(
        sha256(squares[LevelNumber::COUNT - 1].as_flattened()),
        LAST_LEVEL,
        "level 39"
    );
    assert_eq!(
        sha256(squares.concat().as_flattened()),
        ALL_LEVELS,
        "levels 0 to 39"
    );
}

#[test]
#[ignore = "needs OPENTANK_IMAGE"]
fn every_map_has_its_hash() {
    for (level, (map, expected)) in maps().iter().zip(MAP_HASHES).enumerate() {
        assert_eq!(map.stable_hash_hex(), expected, "level {level}");
    }
}

#[test]
#[ignore = "needs OPENTANK_IMAGE"]
fn the_shapes_are_the_ones_the_disc_uses() {
    let mut counts: BTreeMap<u8, usize> = BTreeMap::new();
    for map in maps() {
        for x in map.square_columns() {
            for z in map.square_rows() {
                *counts.entry(map.record(x, z).shape().get()).or_default() += 1;
            }
        }
    }
    assert_eq!(counts.values().sum::<usize>(), SQUARES);
    assert_eq!(counts.len(), SHAPES_IN_USE);
    for (shape, count) in SHAPE_COUNTS {
        assert_eq!(counts.get(&shape), Some(&count), "shape {shape}");
    }
}

#[test]
#[ignore = "needs OPENTANK_IMAGE"]
fn blending_changes_the_squares_along_the_borders() {
    let plain = parallel::try_map(&real::levels(), |_, level: &Level<'_>| Map::plain(&level.terrain))
        .expect("every level has a map");
    assert_eq!(squares_that_differ(&maps(), &plain), BLENDED_SQUARES);
}

#[test]
#[ignore = "needs OPENTANK_IMAGE"]
fn blending_draws_from_the_level_seed() {
    let seeded = maps_from(Random::LEVEL_SEED);
    let draws: Vec<usize> = seeded.iter().map(|(_, random)| draws(random)).collect();
    assert_eq!(draws.iter().sum::<usize>(), DRAWS);
    assert_eq!(draws.iter().max(), Some(&MOST_DRAWS));
    assert_eq!(
        draws.iter().filter(|draws| **draws == 0).count(),
        LEVELS_WITHOUT_A_DRAW
    );

    let from_zero: Vec<Map> = maps_from(0).into_iter().map(|(map, _)| map).collect();
    let seeded: Vec<Map> = seeded.into_iter().map(|(map, _)| map).collect();
    assert_eq!(squares_that_differ(&seeded, &from_zero), SQUARES_THE_SEED_CHANGES);
}

#[test]
#[ignore = "needs OPENTANK_IMAGE"]
fn the_ground_under_every_square_has_its_hash() {
    let part = Fixed::ONE.0 / 32;
    let ground: Vec<Vec<GroundAt>> = maps()
        .iter()
        .map(|map| {
            let mut ground = Vec::new();
            for x in map.square_columns() {
                for z in map.square_rows() {
                    for (fx, fz) in PLACES {
                        let along = |whole: usize, parts: i32| {
                            Fixed(i32::try_from(whole).expect("a map point") * Fixed::ONE.0 + parts * part)
                        };
                        ground.push(map.ground_at(along(x, fx), along(z, fz)));
                    }
                }
            }
            ground
        })
        .collect();
    assert_eq!(ground.iter().map(Vec::len).sum::<usize>(), SQUARES * PLACES.len());
    assert_eq!(ground.stable_hash_hex(), GROUND_HASH);
}
