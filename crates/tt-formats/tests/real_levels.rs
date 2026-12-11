//! Parses the 40 levels of `tankdata.bin` from a player's own image of the retail CD. The tests
//! are ignored unless asked for, and take the image from `OPENTANK_IMAGE`, the path of an `.mds`
//! descriptor or a `.cue` sheet:
//!
//! ```sh
//! OPENTANK_IMAGE=/path/to/TANKTICS.mds cargo test -p tt-formats -- --ignored
//! ```
//!
//! Only counts, tallies and hashes of what was parsed are asserted; no game data lives here.

mod common;

use std::collections::BTreeMap;

use common::{pin, tally};
use tt_disc::testutil::real::pack;
use tt_formats::kali::{GameMode, LevelNumber};
use tt_formats::level::{self, Array, Era, Level, Mode, TriggerAction, TriggerCondition};
use tt_formats::objects::{Part, PartKind};

/// The stable hash of each parsed level, in pack order.
const LEVEL_HASHES: [&str; LevelNumber::COUNT] = [
    "5f2ec38ee84e9f991a7d26ba57b5e3b86decb1e429c669a980555788b03f45fa",
    "2a64e8ce3f8a6dcea4e45e4f4b6c40466c0ceb4bfd9c359c5f4949007d8c965e",
    "b6faed02df1ebc9cd23ff100bf2eb80caddaf693bd9ab62815979ce60cd91f53",
    "df6d68882a5b2288cb34f62c4192889af058dfb867e3f5a01cad39b6394e05ec",
    "097b914f685f006710d7afa537a291eebbdb83d1c6136e85b93b9ed8c41be63a",
    "1b8c0d7ba612dfb5d578e2df15357351b104cbbfcceb70ff301c40b36ec05932",
    "73432d1e2709a1ba2d2a312b39b83869ae7bcddecd792843e7b54ab9e69ffd76",
    "eca745ac0801db87b94ae22308ce65980637fafe39652617caee6239f365597f",
    "737ed669b1d71db84af93c5ef260518467fafa1dede495fa9829a7708baa1b1f",
    "3f34c82a9a928efa23b35d4e040dfda061a34beb021799813b11089cd307bb63",
    "80d1482b77bee8a287061cbf9ad3fcbd06cc8e92272319dff22a69eb460867df",
    "5562271b0f4cb8a81832481243df15793c6201af7dbc9c4e0a2e7f8c2372a11d",
    "95c14c33e89318cb6dbbf99af3d4f992708d41b5dc624ed69fde5b9e9c41a4d5",
    "adc490a98acea4115bc2b4655f297434f4d6c801ee8ce5c473dc5a1abd9b68f0",
    "3a23fa45c59a2888b51e7afe209c1c8c0c0aaa9b669b9eb626b6327e8eba70f0",
    "557e7c2db7b3c11269a9919ffa09dcb0d616c9869537fb32813d391f4e45332c",
    "8dbce632ffcbf4875cdcf5d113953eb9fab11b58f8bfb6ecb86f9ebde97f1589",
    "df93165362d731ae38bdbb4ed3e611ee34e3c8b00cd714732708aa88f7acfae1",
    "3ab0edd10e7aeed5fe559be000ee3da68af67f6223295dc80a68a2d14a66fa26",
    "14d14ec39538c837ab5024c8791675c5c740bdcc0223c76b2cc78f72f260b244",
    "2b4cb63b17618fe4bb24611bcb5e21fe3d5803974b75c1871e9b16ab72dc6f10",
    "3b899cbbd5ce077f1e98f1c7a0597f308559962138163ef1e2455f5e83ecddcb",
    "c53e5e4321e2e98f52bf21e8877e3a2e82436bd6bcbbe8076711f933386bef6b",
    "a1fc4fb5ecdc2f117c2e977b6a3e2aa0aa8a9de009875a408c0ac4eb3b581139",
    "f0924701d8b0728d85e9ca3779e93569ab348cda8a465d0ad279af2cb01db23d",
    "9771bfc2023d20aa635eb1ab1392a89157be0a149cd11064f27784c4297fe56a",
    "fb903f6f7145236f080b9aed8446ef8e9672d8ead606de8ff4ba863737ecc400",
    "84469f9ed4c7c8e8f405ed830d2b4dc0ffc060afbb6ddaec1d3b5404fc3ab1df",
    "b37c5fd261a20b492098ffcc5b51d556d8b40615527df8f3f1924ea2cf1c08a4",
    "373ae6f7a38db62231d16b2584fab4de40997b965d538198606d9f421cd28910",
    "31eb106f158c7d146e8bc1c34ac9a78a08ebd9da343c8a1a93342e98093c0585",
    "1a5ddda3349e3afb8d0edc0dee8f2efa5d081b89bd22b68ea3ccbac8eb03e325",
    "ec47b5a9ab96e76a8478489088a91f3669076194db5bc9b76aced1dea7432369",
    "a02ae31294e30bc968f42fe5be783f8dcc8226d1025309dc67aa2485ff3aff52",
    "5260ba89ab1a382618cd41a0612d3b6d56e04e3e34f4c060d1cb9b11ed597065",
    "ef91d18730937abbe473066e827c8d968a6593574da61404d4d2a2d9c882afd3",
    "43d479de2c7ce61d8c0c575549c541a3172f1723f10ce8a87a31aa36ac4f3a75",
    "e7ffe27e8e3aeaec13c6433cea50a415240c7b0d0fbf862f9c3c138907ff9f31",
    "369270338454377d227f1a922f02c5d9795a4bb69263cede8b19d229ca1b1c95",
    "3356252834e533c682fcb37fa84dd5250f77ee51400fa38b0fb9acf5bb5ffaef",
];

/// The map sizes the levels have.
const MAP_SIZES: [u8; 6] = [63, 64, 95, 97, 113, 127];

/// In how many levels each of the 19 object arrays has a record.
const LEVELS_USING_ARRAY: [usize; Array::COUNT] = [
    32, 38, 40, 0, 35, 35, 28, 0, 22, 20, 36, 1, 33, 0, 31, 40, 30, 1, 0,
];

/// Every level of the pack, parsed. Parsing fails unless a level ends on its blob's last byte.
fn levels() -> Vec<Level<'static>> {
    pack().parse_levels().expect("every level parses")
}

#[test]
#[ignore = "needs OPENTANK_IMAGE"]
fn every_level_has_its_pinned_hash() {
    let levels = levels();
    assert_eq!(levels.len(), LEVEL_HASHES.len());
    for (index, (level, expected)) in levels.iter().zip(LEVEL_HASHES).enumerate() {
        pin(&format!("level {index}"), level, expected);
    }
}

#[test]
#[ignore = "needs OPENTANK_IMAGE"]
fn the_headers_and_terrain_of_every_level_are_the_retail_ones() {
    let levels = levels();
    for (mode, era) in GameMode::ALL
        .into_iter()
        .zip(Era::ALL.into_iter().chain([Era::StoneAge; 2]))
    {
        for level in 0..mode.level_count() {
            let number = mode.level(level).expect("the mode has the level");
            assert_eq!(
                levels[usize::from(number.get())].header.era,
                era,
                "{mode:?} level {level}"
            );
        }
    }
    for (index, level) in levels.iter().enumerate() {
        assert_eq!(level.header.model_era, level.header.era);
        assert_eq!(level.header.panel_era, level.header.era);
        assert_eq!(level.header.byte_11, level.header.map_size);
        let names: Vec<&str> = level.players.iter().map(|player| player.name.as_str()).collect();
        assert_eq!(names, ["Player1", "Player2"]);
        assert_eq!(level.terrain.width(), level.header.map_size);
        assert_eq!(level.terrain.height(), level.header.map_size);
        assert!(
            level.aliases.is_sorted_by_key(|alias| alias.number),
            "level {index}"
        );
    }
    let sizes = tally(levels.iter().map(|level| level.header.map_size));
    assert_eq!(sizes.keys().copied().collect::<Vec<_>>(), MAP_SIZES);
}

#[test]
#[ignore = "needs OPENTANK_IMAGE"]
fn the_water_of_every_level_is_the_retail_one() {
    let levels = levels();
    for (index, level) in levels.iter().enumerate() {
        let on_map = |position: &level::GridPosition| {
            let point = u8::try_from(position.x).ok().zip(u8::try_from(position.y).ok());
            point.is_some_and(|(x, z)| level.terrain.point(x, z).is_some())
        };
        assert!(
            level.water.pools().all(|pool| pool.cells.iter().all(on_map)),
            "level {index}"
        );
    }
    let pools: Vec<&level::Pool> = levels.iter().flat_map(|level| level.water.pools()).collect();
    assert_eq!(pools.len(), 766);
    assert_eq!(pools.iter().filter(|pool| pool.beside != 0).count(), 22);
    assert!(pools.iter().all(|pool| (1..=24).contains(&pool.level)));
}

#[test]
#[ignore = "needs OPENTANK_IMAGE"]
fn the_object_arrays_of_every_level_are_the_retail_ones() {
    let levels = levels();
    for (index, level) in levels.iter().enumerate() {
        let [crane] = level.objects.cranes() else {
            panic!("level {index} has one crane");
        };
        let [x, _, z] = crane.position.map(|value| u8::try_from(value.floor()).ok());
        assert!(
            x.zip(z).is_some_and(|(x, z)| level.terrain.point(x, z).is_some()),
            "level {index}"
        );
        assert!(level.objects.creates_late_arrays());
        let parts: usize = level
            .objects
            .tanks()
            .iter()
            .map(|tank| usize::from(tank.part_count))
            .sum();
        assert_eq!(parts, level.objects.tank_parts().len(), "level {index}");
    }
    let used = Array::ALL.map(|array| {
        let has_records = |level: &&Level<'_>| !level.objects.array(array).is_empty();
        levels.iter().filter(has_records).count()
    });
    assert_eq!(used, LEVELS_USING_ARRAY);

    let sprites: Vec<&level::TerrainSprite> = levels
        .iter()
        .flat_map(|level| level.objects.terrain_sprites())
        .collect();
    assert_eq!(sprites.len(), 15_374);
    assert_eq!(
        tally(sprites.iter().map(|sprite| sprite.unused_4)),
        BTreeMap::from([(1, 15_116), (17, 258)])
    );
    assert!(
        sprites
            .iter()
            .all(|sprite| (16..=122).contains(&sprite.sprite_type))
    );
    assert_eq!(levels[0].objects.terrain_sprites().len(), 491);

    let machines: Vec<level::PartOMatic> = levels
        .iter()
        .flat_map(|level| level.objects.part_o_matics())
        .collect();
    assert_eq!(machines.len(), 31, "one on each level that has any");
    assert!(machines.iter().all(|machine| machine.owner.raw() == 0));
    assert_eq!(
        tally(machines.iter().map(|machine| machine.list_bits)),
        BTreeMap::from([(0, 1), (1, 30)]),
        "all but one start their list again"
    );
    let entries = machines.iter().flat_map(level::PartOMatic::list);
    assert_eq!(
        tally(entries.clone().map(|entry| entry.class)),
        BTreeMap::from([(0, 1_526), (20, 97)]),
        "parts and pickups"
    );
    let parts = entries.filter(|entry| entry.class == 0);
    assert_eq!(
        tally(parts.map(|entry| entry.kind)),
        BTreeMap::from([(0, 306), (1, 419), (2, 484), (3, 317)]),
        "wheels, engines, weapons and radars"
    );

    let loose = levels.iter().flat_map(|level| level.objects.loose_parts());
    assert_eq!(
        tally(loose.map(|loose| loose.part.kind())).len(),
        PartKind::ALL.len()
    );
}

#[test]
#[ignore = "needs OPENTANK_IMAGE"]
fn the_tank_types_and_triggers_of_every_level_are_the_retail_ones() {
    let levels = levels();
    let tank_types: Vec<&level::TankType> = levels.iter().flat_map(|level| &level.tank_types).collect();
    assert_eq!(tank_types.len(), 484);
    assert!(levels.iter().all(|level| level.tank_types.len() <= 37));
    let radar_last = |tank: &&level::TankType| matches!(tank.parts.last(), Some(Part::Radar(0 | 1)));
    assert!(tank_types.iter().all(radar_last));

    let triggers: Vec<&level::Trigger> = levels.iter().flat_map(|level| &level.triggers).collect();
    assert_eq!(triggers.len(), 5_165);
    assert_eq!(
        tally(triggers.iter().map(|trigger| trigger.mode)),
        BTreeMap::from([(Mode::All, 5_090), (Mode::Any, 75)])
    );
    let conditions: Vec<&level::Condition> =
        triggers.iter().flat_map(|trigger| &trigger.conditions).collect();
    assert_eq!(conditions.len(), 5_940);
    assert_eq!(
        conditions.iter().filter(|condition| condition.negated).count(),
        284
    );
    let condition_kinds = tally(conditions.iter().map(|condition| condition.kind));
    assert_eq!(condition_kinds.len(), 21);
    assert!(
        condition_kinds
            .keys()
            .all(|kind| !matches!(kind, TriggerCondition::Other(_))),
        "every condition on the disc has a name"
    );
    let actions = triggers
        .iter()
        .flat_map(|trigger| trigger.actions.iter().chain(&trigger.second_actions));
    let action_kinds = tally(actions.map(|action| action.kind));
    assert_eq!(action_kinds.len(), 48);
    assert!(
        action_kinds
            .keys()
            .all(|kind| !matches!(kind, TriggerAction::Other(_))),
        "every action on the disc has a name"
    );
    let with_second = triggers
        .iter()
        .filter(|trigger| !trigger.second_actions.is_empty());
    assert_eq!(with_second.count(), 11);
}
