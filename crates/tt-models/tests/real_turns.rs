//! Builds turn matrices with the sine table of a player's own image of the retail CD and
//! compares their hash with that of the products of the three turns. The test is ignored
//! unless asked for, and takes the image from `OPENTANK_IMAGE`, the path of an `.mds`
//! descriptor or a `.cue` sheet:
//!
//! ```sh
//! OPENTANK_IMAGE=/path/to/TANKTICS.mds cargo test -p tt-models -- --ignored
//! ```
//!
//! Only a count and a hash of what was built are asserted; no game data lives here.

use sha2::{Digest as _, Sha256};
use tt_disc::testutil::real;
use tt_formats::hash::hex;
use tt_formats::trig::TrigTable;
use tt_models::{Turn, TurnOrder};

/// The angles each of x, y and z takes.
const ANGLES: [i16; 12] = [
    0, 1, 7, 100, 1_024, 2_048, 3_000, 4_095, 4_096, -5, -1_024, 12_345,
];

/// How many matrices that makes: seven orders, with and without the inverse flag.
const MATRICES: usize = 24_192;

/// The SHA-256 of the matrices, twelve 32-bit values each: every one the product of its three
/// turns. They differ from what `tanktics.exe` builds for the 120 inputs where
/// the original's short cuts for `TurnOrder::Zxy` change the matrix.
const PRODUCTS: &str = "c0c4b4311e67b442cd11b4241b027fbfeb49094e3622b1cbe48de0658ecdfc9f";

#[test]
#[ignore = "needs OPENTANK_IMAGE"]
fn every_turn_order_builds_the_product_of_its_turns() {
    let trig: TrigTable = real::pack().read().expect("the trig tables parse");
    let (mut hash, mut count) = (Sha256::new(), 0);
    for order in TurnOrder::ALL {
        for inverse in [false, true] {
            for x in ANGLES {
                for y in ANGLES {
                    for z in ANGLES {
                        let turn = Turn { order, x, y, z };
                        let matrix = if inverse {
                            turn.inverse(&trig)
                        } else {
                            turn.matrix(&trig)
                        };
                        for value in matrix.rows().as_flattened() {
                            hash.update(value.to_le_bytes());
                        }
                        count += 1;
                    }
                }
            }
        }
    }
    assert_eq!(count, MATRICES);
    assert_eq!(hex(&hash.finalize()), PRODUCTS);
}
