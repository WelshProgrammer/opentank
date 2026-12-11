use tt_formats::level::MapPoint;
use tt_formats::tiles::Other;

use super::*;
use crate::record::PieceGround;
use crate::testutil::plain;

/// The height of a place above its square's top corner as `fx × x + fz × z + constant`, in
/// 32nds of a level.
type Expression = (i32, i32, i32);

/// A shape's four expressions and four slope codes, in quadrant order.
type Expected = ([Expression; 4], [u8; 4]);

/// The expressions and slope codes of shapes 0 to 8, written out term by term.
const WHOLE_EXPECTED: [Expected; 9] = [
    ([(0, 0, 0), (0, 0, 0), (0, 0, 0), (0, 0, 0)], [0, 0, 0, 0]),
    ([(1, 1, 0), (1, 1, 1), (1, 1, 2), (1, 1, 1)], [3, 3, 3, 3]),
    ([(1, 0, 0), (1, 0, 1), (1, 0, 1), (1, 0, 0)], [7, 7, 7, 7]),
    ([(1, -1, 0), (1, -1, 1), (1, -1, 0), (1, -1, -1)], [4, 4, 4, 4]),
    ([(0, -1, 0), (0, -1, 0), (0, -1, -1), (0, -1, -1)], [8, 8, 8, 8]),
    (
        [(-1, -1, 0), (-1, -1, -1), (-1, -1, -2), (-1, -1, -1)],
        [1, 1, 1, 1],
    ),
    ([(-1, 0, 0), (-1, 0, -1), (-1, 0, -1), (-1, 0, 0)], [5, 5, 5, 5]),
    ([(-1, 1, 0), (-1, 1, -1), (-1, 1, 0), (-1, 1, 1)], [2, 2, 2, 2]),
    ([(0, 1, 0), (0, 1, 0), (0, 1, 1), (0, 1, 1)], [6, 6, 6, 6]),
];

/// The expressions and slope codes of shapes 27 to 46.
const FOLDED_EXPECTED: [Expected; 20] = [
    ([(1, 0, 0), (0, -1, 32), (0, -1, 31), (1, 0, 0)], [7, 8, 8, 7]),
    ([(0, 1, 0), (-1, 0, 31), (-1, 0, 31), (0, 1, 1)], [6, 5, 5, 6]),
    ([(0, -1, 0), (1, 0, -31), (1, 0, -31), (0, -1, -1)], [8, 7, 7, 8]),
    ([(-1, 0, 0), (0, 1, -32), (0, 1, -31), (-1, 0, 0)], [5, 6, 6, 5]),
    ([(1, -1, 0), (1, -1, 1), (0, 0, 0), (0, 0, 0)], [4, 4, 0, 0]),
    ([(0, 0, 0), (0, 0, 0), (-1, 1, 0), (-1, 1, 1)], [0, 0, 2, 2]),
    ([(0, 0, 0), (0, 0, 0), (1, -1, 0), (1, -1, -1)], [0, 0, 4, 4]),
    ([(-1, 1, 0), (-1, 1, -1), (0, 0, 0), (0, 0, 0)], [2, 2, 0, 0]),
    ([(0, 0, 0), (1, 1, -31), (1, 1, -30), (0, 0, 0)], [0, 3, 3, 0]),
    ([(0, 1, 0), (0, 1, 0), (1, 0, 1), (1, 0, 0)], [6, 6, 7, 7]),
    ([(1, 1, 0), (0, 0, 32), (0, 0, 32), (1, 1, 1)], [3, 0, 0, 3]),
    ([(1, 0, 0), (1, 0, 1), (0, 1, 1), (0, 1, 1)], [7, 7, 6, 6]),
    (
        [(-1, -1, 0), (0, 0, -32), (0, 0, -32), (-1, -1, -1)],
        [1, 0, 0, 1],
    ),
    ([(-1, 0, 0), (-1, 0, -1), (0, -1, -1), (0, -1, -1)], [5, 5, 8, 8]),
    ([(0, 0, 0), (-1, -1, 31), (-1, -1, 30), (0, 0, 0)], [0, 1, 1, 0]),
    ([(0, -1, 0), (0, -1, 0), (-1, 0, -1), (-1, 0, 0)], [8, 8, 5, 5]),
    ([(-1, 1, 0), (-1, 1, -1), (1, -1, 0), (1, -1, -1)], [2, 2, 4, 4]),
    (
        [(-1, -1, 0), (1, 1, -63), (1, 1, -62), (-1, -1, -1)],
        [1, 3, 3, 1],
    ),
    ([(1, -1, 0), (1, -1, 1), (-1, 1, 0), (-1, 1, 1)], [4, 4, 2, 2]),
    ([(1, 1, 0), (-1, -1, 63), (-1, -1, 62), (1, 1, 1)], [3, 1, 1, 3]),
];

/// The shapes whose surface comes from the upper left piece in `Quadrant::LowZ` and
/// `Quadrant::HighX`.
const BYTE_10_IN_QUADRANTS_0_AND_1: [u8; 10] = [27, 28, 29, 30, 35, 37, 39, 41, 44, 46];

fn expected(shape: u8) -> Expected {
    match shape {
        0..=26 => WHOLE_EXPECTED[usize::from(shape % 9)],
        _ => FOLDED_EXPECTED[usize::from(shape - 27)],
    }
}

/// The quadrant of a place by the routine's eight tests, tried in order.
fn quadrant_by_the_tests(fx: u8, fz: u8) -> u8 {
    let sum = fx + fz;
    if fx == fz && sum > 30 {
        1
    } else if fx == fz {
        3
    } else if sum == 31 && fx > fz {
        0
    } else if sum == 31 {
        2
    } else if fz < fx && sum < 31 {
        0
    } else if fz < fx {
        1
    } else if sum < 31 {
        3
    } else {
        2
    }
}

/// A record of a shape and a height, with band 1 in its upper left piece and band 3 in its
/// lower right one.
fn record(shape: u8, height: u8) -> PointRecord {
    let mut record = PointRecord::default();
    record.store(MapPoint::new(height).unwrap());
    record.set_shape(SquareShape::new(shape).unwrap());
    let piece = |band: u8| PieceGround {
        terrain: band * 4 + 1,
        other: Other::PLAIN,
    };
    record.set_piece(Piece::UpperLeft, piece(1));
    record.set_piece(Piece::UpperRight, piece(0));
    record.set_piece(Piece::LowerRight, piece(3));
    record.set_piece(Piece::LowerLeft, piece(2));
    record
}

fn every_place() -> impl Iterator<Item = (u8, u8)> {
    (0..32).flat_map(|fx| (0..32).map(move |fz| (fx, fz)))
}

#[test]
fn a_place_falls_in_the_quadrant_the_eight_tests_give() {
    for (fx, fz) in every_place() {
        assert_eq!(
            Quadrant::of(fx, fz).raw(),
            quadrant_by_the_tests(fx, fz),
            "{fx}, {fz}"
        );
    }
    assert_eq!(every_place().count(), 1024);
    assert_eq!(Quadrant::of(31, 0), Quadrant::LowZ);
    assert_eq!(Quadrant::of(31, 31), Quadrant::HighX);
    assert_eq!(Quadrant::of(0, 31), Quadrant::HighZ);
    assert_eq!(Quadrant::of(0, 0), Quadrant::LowX);
    assert_eq!(Quadrant::of(15, 15), Quadrant::LowX);
    assert_eq!(Quadrant::of(16, 16), Quadrant::HighX);
    assert_eq!(Quadrant::of(16, 15), Quadrant::LowZ);
    assert_eq!(Quadrant::of(15, 16), Quadrant::HighZ);
}

#[test]
fn every_shape_gives_its_height_and_slope_at_every_place() {
    for shape in SquareShape::all().map(SquareShape::get) {
        let (expressions, slopes) = expected(shape);
        for height in [0, 1, 17, 31] {
            let record = record(shape, height);
            for (fx, fz) in every_place() {
                let quadrant = usize::from(quadrant_by_the_tests(fx, fz));
                let (x_term, z_term, constant) = expressions[quadrant];
                let parts = i64::from(height) * 32
                    + i64::from(x_term * i32::from(fx) + z_term * i32::from(fz) + constant);
                let exact = parts * 12_612;
                let rounded_down = (exact - exact.rem_euclid(32)) / 32;
                let ground = record.ground_at(fx, fz);
                let place = format!("shape {shape}, height {height}, place {fx}, {fz}");
                assert_eq!(i64::from(ground.height.0), rounded_down, "{place}");
                assert_eq!(ground.slope.raw(), slopes[quadrant], "{place}");
            }
        }
    }
}

#[test]
fn every_shape_takes_its_surface_from_the_upper_left_or_lower_right_piece() {
    for shape in SquareShape::all().map(SquareShape::get) {
        let record = record(shape, 4);
        let upper_left_quadrants = if BYTE_10_IN_QUADRANTS_0_AND_1.contains(&shape) {
            [0, 1]
        } else {
            [0, 3]
        };
        for (fx, fz) in every_place() {
            let band = if upper_left_quadrants.contains(&quadrant_by_the_tests(fx, fz)) {
                1
            } else {
                3
            };
            let surface = record.ground_at(fx, fz).surface.map(SurfaceNumber::get);
            assert_eq!(surface, Some(band), "shape {shape}, place {fx}, {fz}");
        }
    }
}

#[test]
fn a_slope_code_is_the_slope_of_its_whole_shape() {
    let shape_of_code = [0, 5, 7, 1, 3, 6, 8, 2, 4];
    for (slope, shape) in Slope::ALL.into_iter().zip(shape_of_code) {
        let facets = facets(SquareShape::new(shape).unwrap());
        assert!(facets.iter().all(|facet| facet.slope == slope), "{slope:?}");
        let (x_rise, z_rise) = slope.rise();
        let (x_term, z_term, _) = expected(shape).0[0];
        assert_eq!((x_rise, z_rise), (x_term, z_term), "{slope:?}");
    }
}

#[test]
fn shapes_9_to_26_repeat_shapes_0_to_8() {
    for shape in 9..27 {
        for (fx, fz) in every_place() {
            assert_eq!(
                record(shape, 6).ground_at(fx, fz),
                record(shape % 9, 6).ground_at(fx, fz)
            );
        }
    }
}

#[test]
fn a_height_below_zero_rounds_down() {
    let fall = record(5, 0).ground_at(1, 0);
    assert_eq!(fall.height, Fixed(-395));
    assert_eq!(fall.slope, Slope::FallsXFallsZ);
    assert_eq!(record(0, 1).ground_at(9, 9).height, HEIGHT_UNIT);
    assert_eq!(record(1, 0).ground_at(1, 0).height, Fixed(394));
}

#[test]
fn a_band_past_the_last_surface_is_no_surface() {
    let mut record = record(0, 0);
    record.set_piece(
        Piece::UpperLeft,
        PieceGround {
            terrain: 6 * 4,
            other: Other::PLAIN,
        },
    );
    assert_eq!(record.ground_at(0, 0).surface.map(SurfaceNumber::get), Some(6));
    record.set_piece(
        Piece::UpperLeft,
        PieceGround {
            terrain: 7 * 4,
            other: Other::PLAIN,
        },
    );
    assert_eq!(record.ground_at(0, 0).surface, None);
}

#[test]
fn steps_past_the_last_are_the_last() {
    assert_eq!(record(1, 3).ground_at(32, 200), record(1, 3).ground_at(31, 31));
}

/// A position `x` and `z` whole points in, plus 65,536ths.
fn position(x: i32, x_fraction: i32, z: i32, z_fraction: i32) -> (Fixed, Fixed) {
    (
        Fixed(x * Fixed::ONE.0 + x_fraction),
        Fixed(z * Fixed::ONE.0 + z_fraction),
    )
}

#[test]
fn a_position_reads_its_square_at_the_top_5_bits_of_its_fractions() {
    let map = plain(4, 5, |x, z| 3 + x + z).unwrap();
    let at = |(x, z): (Fixed, Fixed)| map.ground_at(x, z);
    assert_eq!(at(position(2, 0, 1, 0)), map.record(2, 1).ground_at(0, 0));
    assert_eq!(at(position(2, 0, 1, 0)).height, Fixed(6 * 12_612 + 394));
    assert_eq!(
        at(position(1, 2048 * 7, 3, 2048 * 30)),
        map.record(1, 3).ground_at(7, 30)
    );
    assert_eq!(
        at(position(1, 2048 * 7 + 2047, 3, 2048 * 30 + 2047)),
        map.record(1, 3).ground_at(7, 30)
    );
    assert_eq!(
        at(position(1, 2048 * 8, 3, 2048 * 31)),
        map.record(1, 3).ground_at(8, 31)
    );
    assert_eq!(
        at(position(0, 65_535, 0, 65_535)),
        map.record(0, 0).ground_at(31, 31)
    );
}

#[test]
fn a_position_is_clamped_to_the_level() {
    let map = plain(4, 5, |x, z| 3 + x + z).unwrap();
    let at = |(x, z): (Fixed, Fixed)| map.ground_at(x, z);
    assert_eq!(at(position(-3, 100, 2, 0)), map.record(0, 2).ground_at(0, 0));
    assert_eq!(at(position(1, 0, -1, 40_000)), map.record(1, 0).ground_at(0, 0));
    assert_eq!(
        map.ground_at(Fixed(i32::MIN), Fixed(i32::MIN)),
        map.record(0, 0).ground_at(0, 0)
    );
    assert_eq!(
        at(position(3, 65_535, 4, 65_535)),
        map.record(3, 4).ground_at(31, 31)
    );
}

#[test]
fn a_position_on_the_far_limit_stands_on_flat_ground_at_height_0() {
    let zero = GroundAt {
        height: Fixed::ZERO,
        slope: Slope::Flat,
        surface: Some(SurfaceNumber::FIRST),
    };
    let map = plain(4, 5, |x, z| 3 + x + z).unwrap();
    assert_eq!(map.ground_at(Fixed(4 * 65_536), Fixed(65_536)), zero);
    assert_eq!(map.ground_at(Fixed(65_536), Fixed(5 * 65_536)), zero);
    assert_eq!(map.ground_at(Fixed(i32::MAX), Fixed(i32::MAX)), zero);

    let full = plain(128, 128, |_, _| 9).unwrap();
    assert_eq!(full.ground_at(Fixed(128 * 65_536), Fixed(0)), zero);
    assert_eq!(full.ground_at(Fixed(0), Fixed(128 * 65_536)), zero);
    assert_eq!(
        full.ground_at(Fixed(127 * 65_536), Fixed(127 * 65_536)).height,
        Fixed(9 * 12_612)
    );
}

#[test]
fn the_shadow_rule_moves_half_of_one_diagonal_to_the_low_x_quadrant() {
    for fx in 0..32_u8 {
        for fz in 0..32_u8 {
            let moved = fx < fz && fx + fz == 31;
            let expected = if moved {
                Quadrant::LowX
            } else {
                Quadrant::of(fx, fz)
            };
            assert_eq!(Quadrant::under_shadow(fx, fz), expected, "({fx}, {fz})");
            assert!(!moved || Quadrant::of(fx, fz) == Quadrant::HighZ, "({fx}, {fz})");
        }
    }
}

#[test]
fn the_band_at_a_position_splits_its_square_along_a_diagonal_by_its_shape() {
    let mut map = Map::blank(4, 4);
    *map.at_mut(1, 2) = record(0, 0);
    *map.at_mut(2, 2) = record(27, 0);
    let band = |x: i32, fx: i32, fz: i32| {
        let (x, z) = position(x, fx * 2048, 2, fz * 2048);
        map.band_at(x, z)
    };
    assert_eq!(
        [band(1, 0, 0), band(1, 15, 16), band(1, 16, 16), band(1, 31, 31)],
        [1, 1, 3, 3]
    );
    assert_eq!(band(1, 20, 2), 1, "toward z = 0 and x = 1 the corner's half");
    assert_eq!(
        [band(2, 0, 0), band(2, 15, 15), band(2, 16, 16), band(2, 3, 4)],
        [3, 3, 1, 3]
    );
    assert_eq!(band(2, 30, 2), 1, "the other diagonal");
    let off = |x: i32, z: i32| map.band_at(Fixed(x), Fixed(z));
    assert_eq!(
        [off(-1, 0), off(0, -1), off(4 * 65_536, 0), off(0, 4 * 65_536)],
        [127; 4]
    );
    assert_eq!(off(4 * 65_536 - 1, 0), 0, "the last column is on the map");
}
