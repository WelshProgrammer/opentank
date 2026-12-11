use tt_formats::StableHash;
use tt_formats::level::Terrain;

use super::*;
use crate::testutil::{FLOORS, plain, points};

/// A grid with a hill in one corner and a hollow in the other.
fn hill(x: u8, z: u8) -> u8 {
    10 + (4 - x.min(4)).min(4 - z.min(4)) - (x.max(5) - 5).min(z.max(5) - 5)
}

/// A grid that climbs in steps along x.
fn steps(x: u8, _: u8) -> u8 {
    x / 2
}

fn loaded(width: u8, height: u8, at: impl Fn(u8, u8) -> u8, random: &mut Random) -> Map {
    let points = points(width, height, at);
    Map::load(&Terrain::new(width, height, &points, FLOORS).unwrap(), random).unwrap()
}

#[test]
fn the_record_of_a_point_is_at_x_times_128_plus_z() {
    let map = plain(3, 4, |x, _| x).unwrap();
    assert_eq!((map.width(), map.height()), (3, 4));
    assert_eq!(map.records.len(), 128 * 128);
    for (x, z) in [(0, 0), (0, 3), (2, 1), (2, 3)] {
        let record = map.records[x * 128 + z];
        assert_eq!(usize::from(record.height()), x);
        assert_eq!(record, map.record(x, z));
    }
}

#[test]
fn a_stored_point_has_its_height_twice_and_bytes_7_to_9_reset() {
    let map = plain(2, 2, |x, z| 20 + x + z).unwrap();
    assert_eq!(map.record(1, 1).bytes()[4..10], [22, 22, 0, 0, 255, 0]);
}

#[test]
fn a_point_outside_the_grid_has_a_record_of_zeros() {
    let map = plain(3, 3, |_, _| 9).unwrap();
    let zeros = PointRecord::default();
    assert_eq!(zeros.bytes(), [0; 16]);
    assert_eq!(map.record(3, 0), zeros);
    assert_eq!(map.record(0, 3), zeros);
    assert_eq!(map.record(127, 127), zeros);
    assert_eq!(map.record(128, 0), zeros);
    assert_eq!(map.record(0, 128), zeros);
    assert_eq!(map.record(usize::MAX, usize::MAX), zeros);
    assert!(map.records[3 * 128..].iter().all(|record| *record == zeros));
}

#[test]
fn a_grid_has_one_square_fewer_than_points_each_way() {
    let map = plain(5, 3, |_, _| 0).unwrap();
    assert_eq!((map.square_columns(), map.square_rows()), (0..4, 0..2));
    for (width, height) in [(0, 0), (1, 1), (1, 5), (5, 1)] {
        let map = loaded(width, height, |_, _| 3, &mut Random::new(0));
        assert!(map.square_columns().is_empty() || map.square_rows().is_empty());
        assert!(
            map.records
                .iter()
                .all(|record| record.bytes()[10..] == [0; 6] && record.shape().get() == 0)
        );
    }
}

#[test]
fn a_map_of_the_full_128_points_a_side_fits_the_array() {
    let wave = |along: u8| (along / 8 % 8).min(8 - along / 8 % 8);
    let map = loaded(
        128,
        128,
        |x, z| wave(x) + wave(z),
        &mut Random::new(Random::LEVEL_SEED),
    );
    assert_eq!(map.record(127, 127).height(), 2);
    assert_eq!(map.record(36, 20).height(), 6);
    assert_eq!((map.square_columns(), map.square_rows()), (0..127, 0..127));
}

#[test]
fn a_map_is_the_same_whatever_was_built_before_it() {
    let seeded = || Random::new(Random::LEVEL_SEED);
    let hill_first = loaded(10, 10, hill, &mut seeded());
    let steps_first = loaded(12, 7, steps, &mut seeded());
    let steps_second = loaded(12, 7, steps, &mut seeded());
    let hill_second = loaded(10, 10, hill, &mut seeded());
    assert_ne!(hill_first, steps_first);
    assert_eq!(hill_first, hill_second);
    assert_eq!(steps_first, steps_second);
    assert_eq!(hill_first.stable_hash(), hill_second.stable_hash());
    assert_eq!(hill_first.records.to_vec(), hill_second.records.to_vec());
}

#[test]
fn loading_is_the_plain_map_then_blending() {
    let points = points(10, 10, hill);
    let terrain = Terrain::new(10, 10, &points, FLOORS).unwrap();
    let mut by_hand = Map::plain(&terrain).unwrap();
    let plain = by_hand.clone();
    by_hand.blend(&mut Random::new(Random::LEVEL_SEED));
    let loaded = Map::load(&terrain, &mut Random::new(Random::LEVEL_SEED)).unwrap();
    assert_eq!(loaded, by_hand);
    assert_ne!(loaded, plain);
}

#[test]
fn maps_built_together_are_the_maps_built_one_by_one() {
    let grids = [points(10, 10, hill), points(12, 7, steps), points(10, 10, hill)];
    let sizes = [(10, 10), (12, 7), (10, 10)];
    let terrains: Vec<Terrain<'_>> = grids
        .iter()
        .zip(sizes)
        .map(|(points, (width, height))| Terrain::new(width, height, points, FLOORS).unwrap())
        .collect();
    let together = Map::load_all(&terrains).unwrap();
    let seeded = || Random::new(Random::LEVEL_SEED);
    assert_eq!(together[0], loaded(10, 10, hill, &mut seeded()));
    assert_eq!(together[1], loaded(12, 7, steps, &mut seeded()));
    assert_eq!(together[2], together[0]);

    let steep = points(3, 3, |x, _| x * 2);
    let with_a_bad_one = [
        terrains[0],
        Terrain::new(3, 3, &steep, FLOORS).unwrap(),
        terrains[1],
    ];
    let (position, error) = Map::load_all(&with_a_bad_one).unwrap_err();
    assert_eq!((position, error.x, error.z), (1, 0, 0));
}
