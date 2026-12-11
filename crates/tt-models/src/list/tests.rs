use tt_formats::Parse as _;
use tt_formats::testutil::trig_item;
use tt_formats::trig::TrigTable;
use tt_maths::Matrix;

use super::*;
use crate::testutil::{flat, model, polygon, scene};

/// A list of polygons with these keys, each with its position as its shade row.
fn keyed(keys: &[i32]) -> PolygonList {
    let polygons = (0..).zip(keys).map(|(tag, key)| Polygon {
        key: *key,
        shade_row: tag,
        ..polygon(&[(0, 0), (0, 1), (1, 1)], 0)
    });
    PolygonList::holding(polygons.collect())
}

fn sorted(keys: &[i32]) -> Vec<(i32, u8)> {
    let mut list = keyed(keys);
    list.sort();
    list.polygons()
        .iter()
        .map(|polygon| (polygon.key(), polygon.shade_row()))
        .collect()
}

#[test]
fn the_lists_have_the_originals_capacities() {
    let capacities: Vec<usize> = ListNumber::ALL.into_iter().map(ListNumber::capacity).collect();
    assert_eq!(capacities, [1_024, 512, 6_144, 128]);
    assert_eq!(ListNumber::try_from(3), Ok(ListNumber::Sorted));
    assert!(ListNumber::try_from(0).is_err());
    assert!(ListNumber::try_from(5).is_err());
}

#[test]
fn a_sort_puts_the_lowest_key_first() {
    assert_eq!(sorted(&[]), []);
    assert_eq!(sorted(&[4]), [(4, 0)]);
    assert_eq!(sorted(&[5, -3]), [(-3, 1), (5, 0)]);
    let keys = [7, -2, 9, 0, i32::MIN, 3, i32::MAX, -8, 1, 6, -5, 2];
    let order: Vec<i32> = sorted(&keys).iter().map(|(key, _)| *key).collect();
    let mut expected = keys;
    expected.sort_unstable();
    assert_eq!(order, expected);
}

#[test]
fn equal_keys_come_out_as_the_shared_index_leaves_them() {
    // The first pass swaps the two 1s. Sorting the lower two entries leaves the shared index
    // on entry 1, so the upper part starts there, one entry early, and its pass swaps the 1s
    // back. A quicksort with an index of its own would leave them swapped.
    assert_eq!(sorted(&[0, 1, 1]), [(0, 0), (1, 1), (1, 2)]);
    assert_eq!(sorted(&[1, 1, 1, 1]), [(1, 2), (1, 0), (1, 1), (1, 3)]);
    assert_eq!(
        sorted(&[2, 1, 2, 1, 2, 1]),
        [(1, 3), (1, 1), (1, 5), (2, 0), (2, 2), (2, 4)]
    );
}

#[test]
fn a_full_list_drops_the_faces_not_yet_reached() {
    let square = [[0, 0, 0], [0, 10, 0], [10, 10, 0], [10, 0, 0]];
    let faces = (0..50).map(|colour| tt_formats::testutil::TestFace {
        colour,
        ..flat(0, &[0, 1, 2, 3])
    });
    let model = model(&square, faces.collect());
    let (scene, placement) = (scene(1), Placement::new(Matrix::IDENTITY));
    let mut list = PolygonList::new(ListNumber::Markers);
    for expected in [50, 100, 128, 128] {
        assert!(!list.is_full() || expected == 128);
        list.add(&scene, &placement, &model).unwrap();
        assert_eq!(list.polygons().len(), expected);
    }
    assert!(list.is_full());
    let colours: Vec<_> = list.polygons()[100..].iter().map(Polygon::paint).collect();
    let expected: Vec<_> = (22..50).rev().map(crate::polygon::Paint::Colour).collect();
    assert_eq!(colours, expected);
    list.clear();
    assert_eq!(list.polygons(), []);
}

#[test]
fn a_refused_model_leaves_the_list_alone() {
    let model = model(&[[0, 0, 0], [0, 10, 0], [10, 10, 0]], vec![flat(0, &[0, 1, 2])]);
    let mut list = keyed(&[3, 1]);
    let before = list.clone();
    let trig = TrigTable::parse(&trig_item()).unwrap();
    let chrome = Chrome {
        normals: &[[0; 3]; 2],
        faces: 1,
        page: 0,
        trig: &trig,
    };
    assert_eq!(
        list.add_chromed(&scene(1), &Placement::new(Matrix::IDENTITY), &model, chrome),
        Err(Unsupported::Retextured)
    );
    assert_eq!(list, before);
}
