//! Synthetic inputs for tests: temporary folders, packs, model items, trig tables and tile art,
//! and a subscriber that keeps what a test logs. Everything here is made up in code; none of it
//! is game data.

#[cfg(feature = "test-support")]
mod logs;
mod trig;

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use crate::kali::{Chunk, LevelNumber};
#[cfg(feature = "test-support")]
pub use logs::{Logged, logged};
pub use trig::{circle_trig_item, trig_item, trig_item_with};

/// A uniquely named folder under the system's temporary directory, removed on drop.
#[derive(Debug)]
pub struct TempDir(PathBuf);

impl TempDir {
    /// Makes the folder.
    ///
    /// # Panics
    ///
    /// When the folder cannot be created.
    #[must_use]
    pub fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!("opentank-test-{}-{n}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).expect("the temporary folder is created");
        Self(path)
    }

    /// The folder's path.
    #[must_use]
    pub fn path(&self) -> &Path {
        &self.0
    }

    /// Writes `bytes` to the file `name` in the folder and returns its path.
    ///
    /// # Panics
    ///
    /// When the file cannot be written.
    #[must_use]
    pub fn write(&self, name: &str, bytes: &[u8]) -> PathBuf {
        let path = self.0.join(name);
        std::fs::write(&path, bytes).expect("the file is written");
        path
    }
}

impl Default for TempDir {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Copies `bytes` into `out` at `at`.
///
/// # Panics
///
/// When `bytes` runs past the end of `out`.
pub fn put(out: &mut [u8], at: usize, bytes: &[u8]) {
    out[at..at + bytes.len()].copy_from_slice(bytes);
}

/// `value` as 4 little-endian bytes.
///
/// # Panics
///
/// When `value` does not fit 32 bits.
#[must_use]
pub fn le32(value: usize) -> [u8; 4] {
    u32::try_from(value)
        .expect("the value fits 32 bits")
        .to_le_bytes()
}

/// A KALI pack whose first chunks are `chunks`, each a list of items, and whose first levels are
/// `levels`. Empty chunks and levels make the counts up to the 37 and 40 a pack has.
///
/// # Panics
///
/// When a size does not fit 32 bits, or there are more chunks or levels than a pack has.
#[must_use]
pub fn kali(chunks: &[&[&[u8]]], levels: &[&[u8]]) -> Vec<u8> {
    const HEADER_BYTES: usize = 16;
    const ENTRY_BYTES: usize = 12;
    assert!(chunks.len() <= Chunk::COUNT && levels.len() <= LevelNumber::COUNT);
    let entries = Chunk::COUNT + LevelNumber::COUNT;
    let mut out = b"KALI".to_vec();
    out.extend(le32(Chunk::COUNT));
    out.extend(le32(LevelNumber::COUNT));
    out.extend(le32(entries * ENTRY_BYTES));
    out.resize(HEADER_BYTES + entries * ENTRY_BYTES, 0);
    let entry = |out: &mut Vec<u8>, index: usize, id: usize, size: usize| {
        let at = out.len();
        put(
            out,
            HEADER_BYTES + index * ENTRY_BYTES,
            &[le32(at), le32(id), le32(size)].concat(),
        );
    };
    for id in 0..Chunk::COUNT {
        let items = chunks.get(id).copied().unwrap_or_default();
        entry(&mut out, id, id, items.iter().map(|item| item.len()).sum());
        out.extend(le32(items.len()));
        for item in items {
            out.extend(le32(item.len()));
        }
        for item in items {
            out.extend_from_slice(item);
        }
    }
    for id in 0..LevelNumber::COUNT {
        let level = levels.get(id).copied().unwrap_or_default();
        entry(&mut out, Chunk::COUNT + id, id, level.len());
        out.extend_from_slice(level);
    }
    out
}

/// A mass table in which every object type weighs `weight`, in 16.16.
#[must_use]
pub fn mass_item(weight: i32) -> Vec<u8> {
    const TYPES: usize = 982;
    weight.to_le_bytes().repeat(TYPES)
}

/// A hit point table in which every object type has `hit_points`.
#[must_use]
pub fn hit_point_item(hit_points: i16) -> Vec<u8> {
    const TYPES: usize = 982;
    hit_points.to_le_bytes().repeat(TYPES)
}

/// An armour table in which every object type has armour class `class` and nothing taken
/// off its shares.
#[must_use]
pub fn armour_item(class: u8) -> Vec<u8> {
    const TYPES: usize = 982;
    let record = [0_u32, u32::from(class)].map(u32::to_le_bytes).concat();
    record.repeat(TYPES)
}

/// An era table that puts each wheel, engine and weapon in the set `set_of` gives its part
/// kind and number.
#[must_use]
pub fn eras_item(set_of: impl Fn(u8, u8) -> u8) -> Vec<u8> {
    const PARTS: [(u8, u8); 3] = [(0, 25), (1, 13), (2, 80)];
    let records = PARTS
        .into_iter()
        .flat_map(|(kind, count)| (0..count).map(move |number| (kind, number)))
        .flat_map(|(kind, number)| [kind, number, set_of(kind, number), 0]);
    records.chain([0; 4]).collect()
}

/// A weapon as a test describes it: the fields of a weapon record a weapon's step reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TestWeapon {
    /// The shortest and the longest range, in 16.16.
    pub ranges: (i32, i32),
    /// The aiming arc, the turning rate and the limit on the climb to a target.
    pub angles: [u16; 3],
    /// The flag bits.
    pub flags: u8,
    /// The sound sample, 100 for none, and its bank.
    pub sound: (u8, u8),
}

/// A weapon table in which weapon `number` is what `of` gives it.
#[must_use]
pub fn weapon_item(of: impl Fn(u8) -> TestWeapon) -> Vec<u8> {
    const WEAPONS: u8 = 80;
    let record = |number: u8| {
        let weapon = of(number);
        let mut bytes = Vec::with_capacity(24);
        bytes.extend(weapon.ranges.0.to_le_bytes());
        bytes.extend(weapon.ranges.1.to_le_bytes());
        bytes.extend(weapon.angles.iter().flat_map(|angle| angle.to_le_bytes()));
        bytes.extend([0; 7]);
        bytes.extend([weapon.flags, weapon.sound.0, weapon.sound.1]);
        bytes
    };
    (0..WEAPONS).flat_map(record).collect()
}

/// A fire envelope table in which weapon `number` has the steps `of` gives it, each
/// whether the weapon fires and how long the step lasts. At most 22 steps are kept.
#[must_use]
pub fn fire_envelope_item(of: impl Fn(u8) -> Vec<(bool, u8)>) -> Vec<u8> {
    const WEAPONS: u8 = 80;
    const STEPS: usize = 22;
    let record = |number: u8| {
        let steps = of(number);
        let count = steps.len().min(STEPS);
        let mut bytes: Vec<u8> = steps
            .iter()
            .take(STEPS)
            .flat_map(|&(firing, length)| [u8::from(firing), length])
            .collect();
        bytes.resize(2 * STEPS, 0);
        bytes.extend([u8::try_from(count).unwrap_or(u8::MAX), 0, 0, 0]);
        bytes
    };
    (0..WEAPONS).flat_map(record).collect()
}

/// A projectile table in which projectile `number` has the step limit, the blast radius
/// and the seven damage values `of` gives it.
#[must_use]
pub fn projectile_item(of: impl Fn(u8) -> (i32, i32, [i16; 7])) -> Vec<u8> {
    const PROJECTILES: u8 = 61;
    let record = |number: u8| {
        let (step_limit, blast_radius, damage) = of(number);
        let mut bytes = Vec::with_capacity(24);
        bytes.extend(step_limit.to_le_bytes());
        bytes.extend(blast_radius.to_le_bytes());
        bytes.extend(damage.iter().flat_map(|value| value.to_le_bytes()));
        bytes.extend([0; 2]);
        bytes
    };
    (0..PROJECTILES).flat_map(record).collect()
}

/// A surface table in which every surface takes the share `drag` of a velocity and gives
/// back the share `give_back` of a landing, each of 65,536.
#[must_use]
pub fn surface_item(drag: i32, give_back: i32) -> Vec<u8> {
    const SURFACES: usize = 7;
    [drag.to_le_bytes(), give_back.to_le_bytes()]
        .concat()
        .repeat(SURFACES)
}

/// One face of a [`TestModel`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TestFace {
    /// The colour byte.
    pub colour: u8,
    /// The flags, as the record holds them.
    pub flags: u16,
    /// The texture page.
    pub page: u16,
    /// The face's normal.
    pub normal: [i16; 3],
    /// Three or four corners: a vertex index, then u and v.
    pub corners: Vec<(u16, u8, u8)>,
}

/// One model of a [`model_item`].
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TestModel {
    /// The mask for the faces' flags.
    pub flag_mask: u16,
    /// The vertices, x, y and z each.
    pub vertices: Vec<[i16; 3]>,
    /// The faces.
    pub faces: Vec<TestFace>,
}

/// A model item holding `models`, laid out as the retail ones are. Face `k` of a model takes
/// the model's normal `k`.
///
/// # Panics
///
/// When a count does not fit its field or a face has more than four corners.
#[must_use]
pub fn model_item(models: &[TestModel]) -> Vec<u8> {
    const HEADER_BYTES: usize = 8;
    const OFFSET_BYTES: usize = 4;
    const RECORD_BYTES: usize = 14;
    const POINT_BYTES: usize = 6;
    const FACE_BYTES: usize = 25;
    const CORNERS: usize = 4;
    let le16 = |value: usize| {
        u16::try_from(value)
            .expect("the value fits 16 bits")
            .to_le_bytes()
    };
    let points: usize = models
        .iter()
        .map(|model| model.vertices.len() + model.faces.len())
        .sum();
    let faces: usize = models.iter().map(|model| model.faces.len()).sum();
    let records_at = HEADER_BYTES + models.len() * OFFSET_BYTES;
    let mut points_at = records_at + models.len() * RECORD_BYTES;
    let mut lists_at = points_at + points * POINT_BYTES;
    let mut faces_at = lists_at + faces * OFFSET_BYTES;

    let mut out = b"3DE0".to_vec();
    out.extend(le32(models.len()));
    out.extend((0..models.len()).flat_map(|model| le32(records_at + model * RECORD_BYTES)));
    let (mut point_part, mut list_part, mut face_part) = (Vec::new(), Vec::new(), Vec::new());
    for model in models {
        let point_count = model.vertices.len() + model.faces.len();
        out.extend(model.flag_mask.to_le_bytes());
        out.extend(le16(model.faces.len()));
        out.extend(le16(point_count));
        out.extend(le32(points_at));
        out.extend(le32(lists_at));
        points_at += point_count * POINT_BYTES;
        lists_at += model.faces.len() * OFFSET_BYTES;
        let normals = model.faces.iter().map(|face| &face.normal);
        point_part.extend(
            model
                .vertices
                .iter()
                .chain(normals)
                .flatten()
                .flat_map(|value| value.to_le_bytes()),
        );
        for (number, face) in model.faces.iter().enumerate() {
            assert!(face.corners.len() <= CORNERS);
            list_part.extend(le32(faces_at));
            faces_at += FACE_BYTES;
            let corner = |at: usize| face.corners.get(at).copied().unwrap_or_default();
            face_part.push(face.colour);
            face_part.extend(face.flags.to_le_bytes());
            face_part.extend(le16(face.corners.len()));
            face_part.extend(face.page.to_le_bytes());
            face_part.extend(le16(model.vertices.len() + number));
            face_part.extend((0..CORNERS).flat_map(|at| corner(at).0.to_le_bytes()));
            face_part.extend((0..CORNERS).flat_map(|at| [corner(at).1, corner(at).2]));
        }
    }
    [out, point_part, list_part, face_part].concat()
}

/// Where a byte of synthetic tile art is: its era, its tile set, its variant within the set
/// and its offset within the variant's 5,184 bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TileByte {
    /// The era, 0 to 3.
    pub era: usize,
    /// The tile set, 0 to 12.
    pub set: usize,
    /// The variant within the set.
    pub variant: usize,
    /// The offset within the variant.
    pub offset: usize,
}

/// An IFF chunk: its four-letter name, the length of `data` and `data`, which must be of even
/// length.
fn iff_chunk(id: [u8; 4], data: &[u8]) -> Vec<u8> {
    assert_eq!(data.len() % 2, 0, "chunks of even length only");
    let length = u32::try_from(data.len()).expect("the chunk's length fits 32 bits");
    [&id, &length.to_be_bytes(), data].concat()
}

/// A tile art item of four eras. Each era has 13 tile sets, with two variants in sets 0, 3, 6,
/// 9 and 12 and four in the others, and a palette whose colour `i` has `i % 64` for each of
/// its three components. Every byte of every variant is what `byte` gives for its place.
///
/// # Panics
///
/// When a chunk's length does not fit 32 bits.
#[must_use]
pub fn tile_art(byte: impl Fn(TileByte) -> u8) -> Vec<u8> {
    const SETS: usize = 13;
    const VARIANT_BYTES: usize = 5184;
    let form = |chunks: Vec<u8>| iff_chunk(*b"FORM", &[b"CDAT".as_slice(), &chunks].concat());
    let wrapped = |id: [u8; 4], data: &[u8]| iff_chunk(id, &iff_chunk(*b"BODY", data));
    let palette: Vec<u8> = (0..=u8::MAX).flat_map(|colour| [colour % 64; 3]).collect();
    let eras = [*b"STON", *b"MEDI", *b"MODN", *b"FUTU"]
        .into_iter()
        .enumerate()
        .flat_map(|(era, id)| {
            let mut chunks = Vec::new();
            for set in 0..SETS {
                let variants = if set % 3 == 0 { 2 } else { 4 };
                let body: Vec<u8> = (0..variants)
                    .flat_map(|variant| (0..VARIANT_BYTES).map(move |offset| (variant, offset)))
                    .map(|(variant, offset)| {
                        byte(TileByte {
                            era,
                            set,
                            variant,
                            offset,
                        })
                    })
                    .collect();
                chunks.extend(wrapped(*b"TILE", &body));
            }
            chunks.extend(wrapped(*b"CPAL", &palette));
            wrapped(id, &form(chunks))
        })
        .collect();
    form(eras)
}
