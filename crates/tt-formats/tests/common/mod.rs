//! What the tests against a player's own image share: helpers for asserting counts and hashes of
//! what it parses to.

use std::collections::BTreeMap;

use tt_formats::StableHash;

/// How often each value occurs.
pub fn tally<T: Ord>(values: impl IntoIterator<Item = T>) -> BTreeMap<T, usize> {
    let mut counts = BTreeMap::new();
    for value in values {
        *counts.entry(value).or_default() += 1;
    }
    counts
}

/// Asserts that `value` has the stable hash `expected`, naming it `what` when it does not.
pub fn pin<T: StableHash + ?Sized>(what: &str, value: &T, expected: &str) {
    assert_eq!(value.stable_hash_hex(), expected, "{what}");
}
