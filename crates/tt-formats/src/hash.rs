//! A hash of parsed data that is the same on every machine, for pinning what a reader makes of
//! a file without keeping the file's contents.

use std::hash::{Hash, Hasher};

use sha2::{Digest as _, Sha256};

/// A SHA-256 digest.
pub type Digest = [u8; 32];

/// Parsed data with a hash that does not depend on the machine it is worked out on.
///
/// The hash covers every field in declaration order, so it changes when a type gains, loses or
/// reorders a field. It is a fingerprint for tests and caches within one version of this crate
/// built with the pinned toolchain: the bytes hashed are the ones the standard library's `Hash`
/// implementations write, which for a slice of integers are its bytes in memory, so the value
/// holds for little-endian targets.
pub trait StableHash {
    /// The SHA-256 of the value's fields.
    fn stable_hash(&self) -> Digest;

    /// [`StableHash::stable_hash`] as lower-case hex.
    fn stable_hash_hex(&self) -> String {
        hex(&self.stable_hash())
    }
}

impl<T: Hash + ?Sized> StableHash for T {
    fn stable_hash(&self) -> Digest {
        let mut hasher = StableHasher(Sha256::new());
        self.hash(&mut hasher);
        hasher.0.finalize().into()
    }
}

/// `bytes` as lower-case hex.
#[must_use]
pub fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write as _;

    const DIGITS_PER_BYTE: usize = 2;

    bytes.iter().fold(
        String::with_capacity(bytes.len() * DIGITS_PER_BYTE),
        |mut hex, byte| {
            let _ = write!(hex, "{byte:02x}");
            hex
        },
    )
}

/// Feeds what a `Hash` implementation writes to SHA-256, with pointer-sized integers widened to
/// 64 bits so a 32-bit machine and a 64-bit machine hash alike.
struct StableHasher(Sha256);

impl Hasher for StableHasher {
    /// The first eight bytes of the digest so far. [`StableHash::stable_hash`] gives all 32.
    fn finish(&self) -> u64 {
        let digest: Digest = self.0.clone().finalize().into();
        let (first, _) = digest.split_first_chunk().unwrap_or((&[0; 8], &[]));
        u64::from_le_bytes(*first)
    }

    fn write(&mut self, bytes: &[u8]) {
        self.0.update(bytes);
    }

    fn write_usize(&mut self, value: usize) {
        self.write_u64(value as u64);
    }

    fn write_isize(&mut self, value: isize) {
        self.write_i64(value as i64);
    }

    fn write_u16(&mut self, value: u16) {
        self.write(&value.to_le_bytes());
    }

    fn write_u32(&mut self, value: u32) {
        self.write(&value.to_le_bytes());
    }

    fn write_u64(&mut self, value: u64) {
        self.write(&value.to_le_bytes());
    }

    fn write_i16(&mut self, value: i16) {
        self.write(&value.to_le_bytes());
    }

    fn write_i32(&mut self, value: i32) {
        self.write(&value.to_le_bytes());
    }

    fn write_i64(&mut self, value: i64) {
        self.write(&value.to_le_bytes());
    }

    fn write_u128(&mut self, value: u128) {
        self.write(&value.to_le_bytes());
    }

    fn write_i128(&mut self, value: i128) {
        self.write(&value.to_le_bytes());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Hash)]
    struct Sample {
        name: &'static str,
        sizes: Vec<usize>,
        signed: i16,
    }

    #[test]
    fn equal_values_hash_alike_and_any_field_changes_the_hash() {
        let sample = |signed| Sample {
            name: "sample",
            sizes: vec![1, 2, 3],
            signed,
        };
        assert_eq!(sample(-1).stable_hash(), sample(-1).stable_hash());
        assert_ne!(sample(-1).stable_hash(), sample(1).stable_hash());
        assert_eq!(sample(-1).stable_hash_hex().len(), 64);
    }

    #[test]
    fn the_hash_is_pinned() {
        assert_eq!(
            [1_u8, 2, 3].stable_hash_hex(),
            "265540042a8cde29ccc2ba937d5b4dd770b6d9efd2a7a8a07545d22a960b6d7c"
        );
    }
}
