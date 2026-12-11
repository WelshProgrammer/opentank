//! Draws the ground of three levels of a player's own image of the retail CD and compares the
//! pictures with what the map loop of `tanktics.exe` draws. The tests are ignored unless
//! asked for, and take the image from `OPENTANK_IMAGE`, the path of an `.mds`
//! descriptor or a `.cue` sheet:
//!
//! ```sh
//! OPENTANK_IMAGE=/path/to/TANKTICS.mds cargo test -p tt-render -- --ignored
//! ```
//!
//! Only counts and hashes of what was drawn are asserted; no game data lives here.

use sha2::{Digest as _, Sha256};
use tt_disc::testutil::real;
use tt_formats::hash::hex;
use tt_formats::level::Level;
use tt_formats::tiles::TileArt;
use tt_map::{Map, ScreenPoint};
use tt_models::Surface;
use tt_random::Random;
use tt_render::{draw_ground, picture};

/// The view that shows the middle of a map of 127 points a side.
const MIDDLE: ScreenPoint = ScreenPoint { x: 2_704, y: 1_365 };

/// A view with the top edge of the map in it and empty surface above.
const TOP_EDGE: ScreenPoint = ScreenPoint { x: 2_704, y: 0 };

/// A view that no square of a map of 127 points a side reaches.
const EMPTY: ScreenPoint = ScreenPoint { x: 0, y: 0 };

/// One picture: the level in pack order, the view position, how many squares are drawn here,
/// and the SHA-256 of the 640 by 480 picture the game's own loop leaves on a surface cleared to
/// 0.
const PICTURES: [(usize, ScreenPoint, usize, &str); 7] = [
    (
        0,
        MIDDLE,
        602,
        "c158cea358862630b8f2be26c9f84d83230fb79abde250c81acdb4dedeef3684",
    ),
    (
        0,
        TOP_EDGE,
        282,
        "3e7dfb4960ecce723bbf57824953a19823e8b94d0ec48badc2bf95f237d4e653",
    ),
    (
        0,
        EMPTY,
        0,
        "7818f5542a0404157573be6cffc0e0c8e68ce3c0f5d17d07ccdd9313fb700baf",
    ),
    (
        7,
        MIDDLE,
        697,
        "2752fc5afb0814ec2b05ef44017cc0f301e9a2eee0137f6409aae8624a5407eb",
    ),
    (
        7,
        TOP_EDGE,
        337,
        "af622c9b9b5c6adb608ae513b66775ddfe3c9b3eb3a1a802ae1e0a689032f7ad",
    ),
    (
        23,
        MIDDLE,
        603,
        "883fb81fe7a353d75d461cbd8dee89647f8260739a47548351cf7879c79b7d37",
    ),
    (
        23,
        TOP_EDGE,
        346,
        "0125edc8b889f6d58833388bb613c563060cc86bce562a564457be6aa861ae33",
    ),
];

/// The squares drawn and the picture's hash for one level and view.
fn drawn(level: &Level<'_>, art: &TileArt<'_>, view: ScreenPoint) -> (usize, String) {
    let map = Map::load(&level.terrain, &mut Random::new(Random::LEVEL_SEED)).expect("the level has a map");
    let mut surface = Surface::game();
    let squares = draw_ground(&mut surface, art.era(level.header.era), &map, view);
    let mut pixels = Vec::new();
    picture::copy(&surface, &mut pixels);
    (squares, hex(&Sha256::digest(&pixels)))
}

#[test]
#[ignore = "needs OPENTANK_IMAGE"]
fn the_ground_is_drawn_as_the_game_draws_it() {
    let levels = real::levels();
    let art: TileArt<'_> = real::pack().read().expect("the tile art parses");
    for (level, view, squares, picture) in PICTURES {
        let found = drawn(&levels[level], &art, view);
        assert_eq!(found, (squares, picture.to_owned()), "level {level} at {view:?}");
    }
}
