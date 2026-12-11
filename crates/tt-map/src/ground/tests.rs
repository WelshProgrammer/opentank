use tt_formats::level::Terrain;

use super::*;
use crate::testutil::{FLOORS, plain, points};

fn band(number: u8) -> Band {
    Band::new(number).unwrap()
}

/// The band and `other` number of each piece of a square, which a plain square has four of
/// alike.
fn square(map: &Map, x: usize, z: usize) -> (Option<Band>, Other) {
    let record = map.at(x, z);
    let pieces = Piece::ALL.map(|piece| (record.ground(piece), record.other(piece)));
    assert!(pieces.iter().all(|piece| *piece == pieces[0]), "{pieces:?}");
    let (ground, other) = pieces[0];
    assert_eq!(ground.variant(), 0);
    (ground.band(), other)
}

#[test]
fn a_height_takes_the_last_band_whose_floor_it_reaches() {
    let bands = |floors: &[u8; 5], heights: &[u8]| -> Vec<u8> {
        heights
            .iter()
            .map(|height| band_of(*floors, *height).get())
            .collect()
    };
    assert_eq!(
        bands(&FLOORS, &[0, 1, 2, 3, 4, 7, 8, 13, 14, 31]),
        [0, 0, 1, 1, 2, 2, 3, 3, 4, 4]
    );
    assert_eq!(bands(&[0, 0, 4, 4, 4], &[0, 3, 4, 31]), [1, 1, 4, 4]);
    assert_eq!(bands(&[31, 31, 31, 31, 31], &[30, 31]), [0, 4]);
}

#[test]
fn a_height_below_every_floor_is_band_0() {
    let floors = [3, 5, 9, 12, 20];
    assert_eq!(band_of(floors, 0), band(0));
    assert_eq!(band_of(floors, 2), band(0));
    assert_eq!(band_of(floors, 3), band(0));
    assert_eq!(band_of(floors, 5), band(1));
}

#[test]
fn a_square_takes_the_band_of_its_corners_average_rounded_down() {
    let map = plain(3, 2, |x, z| if (x, z) == (0, 0) { 1 } else { x.max(1) + 1 }).unwrap();
    assert_eq!(square(&map, 0, 0), (Some(band(0)), Other::PLAIN));
    assert_eq!(square(&map, 1, 0), (Some(band(1)), Other::PLAIN));
}

#[test]
fn band_4_is_plain_with_an_other_of_5_and_the_rest_with_2() {
    let points = points(6, 2, |x, _| x.min(4));
    let map = Map::plain(&Terrain::new(6, 2, &points, [0, 1, 2, 3, 4]).unwrap()).unwrap();
    assert_eq!(square(&map, 0, 0), (Some(band(0)), Other::PLAIN));
    assert_eq!(square(&map, 1, 0), (Some(band(1)), Other::PLAIN));
    assert_eq!(square(&map, 2, 0), (Some(band(2)), Other::PLAIN));
    assert_eq!(square(&map, 3, 0), (Some(band(3)), Other::PLAIN));
    assert_eq!(square(&map, 4, 0), (Some(band(4)), Other::TOP_PLAIN));
    assert!(is_plain(Other::PLAIN) && is_plain(Other::TOP_PLAIN));
    assert!((0..16).filter(|other| is_plain(Other::new(*other))).eq([2, 5]));
}

#[test]
fn the_last_column_and_row_keep_a_terrain_value_and_an_other_of_0() {
    let map = plain(3, 3, |_, _| 20).unwrap();
    assert_eq!(square(&map, 1, 1), (Some(band(4)), Other::TOP_PLAIN));
    for i in 0..3 {
        assert_eq!(square(&map, 2, i), (Some(band(0)), Other::default()));
        assert_eq!(square(&map, i, 2), (Some(band(0)), Other::default()));
    }
}

#[test]
fn the_floors_come_from_the_terrain() {
    let points = points(2, 2, |_, _| 6);
    let low = Terrain::new(2, 2, &points, [0, 2, 4, 8, 14]).unwrap();
    let high = Terrain::new(2, 2, &points, [0, 1, 2, 3, 6]).unwrap();
    assert_eq!(
        square(&Map::plain(&low).unwrap(), 0, 0),
        (Some(band(2)), Other::PLAIN)
    );
    assert_eq!(
        square(&Map::plain(&high).unwrap(), 0, 0),
        (Some(band(4)), Other::TOP_PLAIN)
    );
}
