//! What the tests against a player's own image share: the tables of its pack and the world of
//! each of its levels.

use tt_disc::testutil::real::{levels, pack};
use tt_map::Map;
use tt_random::Random;
use tt_world::{LevelTables, Setting, Tables, World};

/// The tables of the image's pack.
#[allow(dead_code, reason = "not every test file builds a world")]
pub fn tables() -> LevelTables {
    LevelTables::read(&pack()).expect("the tables parse")
}

/// The world of each level as its loader leaves it, in pack order.
#[allow(dead_code, reason = "not every test file builds a world")]
pub fn worlds(tables: &Tables<'_>) -> Vec<World> {
    levels()
        .iter()
        .enumerate()
        .map(|(number, level)| {
            let map = Map::load(&level.terrain, &mut Random::new(Random::LEVEL_SEED)).expect("a map");
            World::new(
                map,
                &level.water,
                &level.objects,
                &level.players,
                tables,
                Setting::Tough,
            )
            .unwrap_or_else(|error| panic!("level {number}: {error}"))
        })
        .collect()
}
