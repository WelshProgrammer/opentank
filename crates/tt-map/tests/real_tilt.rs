//! Rests a box on the ground of three levels of a player's own image of the retail CD and
//! checks the tilts against what `tanktics.exe` works out. The test is ignored
//! unless asked for, and takes the image from `OPENTANK_IMAGE`, the path of an `.mds`
//! descriptor or a `.cue` sheet:
//!
//! ```sh
//! OPENTANK_IMAGE=/path/to/TANKTICS.mds cargo test -p tt-map -- --ignored
//! ```
//!
//! Only counts and a hash of what was worked out are asserted; no game data lives here.

use sha2::{Digest as _, Sha256};
use tt_disc::testutil::real;
use tt_formats::Fixed;
use tt_formats::hash::hex;
use tt_formats::level::Terrain;
use tt_formats::trig::TrigTable;
use tt_map::{GroundBox, Map, Tilt};

/// The levels the boxes rest on, in pack order.
const LEVELS: [usize; 3] = [0, 7, 21];

/// The first centre along each axis, and the last a centre may be: 2 and 124 map points.
const FIRST: i32 = 131_072;
const LAST: i32 = 8_126_464;

/// The distance between centres along x and along z.
const X_STEP: usize = 150_000;
const Z_STEP: usize = 170_000;

/// The ends of the box about its centre, and its lowest y.
const X0: i32 = -45_000;
const X1: i32 = 52_000;
const Y0: i32 = -25_000;
const Z0: i32 = -50_000;
const Z1: i32 = 58_000;

/// How many tilts that makes: 54 centres along x by 48 along z on each level.
const TILTS: usize = 7_776;

/// How many of them have an angle that is not 0.
const TILTED: usize = 5_465;

/// The SHA-256 of the tilts `tanktics.exe` gives: the x angle and the z angle as 16 bits and y
/// as 32, little-endian. No slope among them is steeper than 1 in 1.
const TILT_HASH: &str = "9ec44e08366f9238257a560a102b707da1bea770a99f59de8d012217dd54a719";

#[test]
#[ignore = "needs OPENTANK_IMAGE"]
fn a_box_rests_on_the_ground_as_the_game_rests_it() {
    let trig: TrigTable = real::pack().read().expect("the trig tables parse");
    let levels = real::levels();
    let terrains: Vec<Terrain<'_>> = LEVELS.iter().map(|&level| levels[level].terrain).collect();
    let maps = Map::load_all(&terrains).expect("every level has a map");

    let (mut hash, mut count, mut tilted) = (Sha256::new(), 0, 0);
    for map in &maps {
        for x in (FIRST..=LAST).step_by(X_STEP) {
            for z in (FIRST..=LAST).step_by(Z_STEP) {
                let ground = GroundBox {
                    x0: Fixed(x + X0),
                    x1: Fixed(x + X1),
                    y0: Fixed(Y0),
                    z0: Fixed(z + Z0),
                    z1: Fixed(z + Z1),
                };
                let Tilt { x_angle, z_angle, y } = map.tilt(&trig, Fixed(x), Fixed(z), ground);
                hash.update(x_angle.to_le_bytes());
                hash.update(z_angle.to_le_bytes());
                hash.update(y.0.to_le_bytes());
                count += 1;
                tilted += usize::from((x_angle, z_angle) != (0, 0));
            }
        }
    }
    assert_eq!(count, TILTS);
    assert_eq!(tilted, TILTED);
    assert_eq!(hex(&hash.finalize()), TILT_HASH);
}
