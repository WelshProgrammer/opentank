use tt_formats::Parse as _;
use tt_formats::era::Era;
use tt_formats::level::Terrain;
use tt_formats::testutil::{TileByte, tile_art};
use tt_formats::tiles::{PIECE_BYTES, TileArt};

use super::*;

/// Band floors that put two heights in each of the first three bands.
const FLOORS: [u8; 5] = [0, 2, 4, 8, 14];

/// The byte every pixel of a piece has: 1 + 16 × set + 4 × piece + variant.
fn tile_byte(set: usize, piece: usize, variant: usize) -> u8 {
    u8::try_from(1 + 16 * set + 4 * piece + variant).unwrap()
}

/// Tile art whose pieces each have one byte of their own, the same in every era.
fn art_item() -> Vec<u8> {
    tile_art(
        |TileByte {
             set, variant, offset, ..
         }| tile_byte(set, offset / PIECE_BYTES, variant),
    )
}

/// The map of a grid with the height `at(x, z)` at each point, before blending.
fn map(width: u8, height: u8, at: impl Fn(u8, u8) -> u8) -> Map {
    let points: Vec<u8> = (0..width)
        .flat_map(|x| (0..height).map(move |z| (x, z)))
        .map(|(x, z)| at(x, z))
        .collect();
    Map::plain(&Terrain::new(width, height, &points, FLOORS).unwrap()).unwrap()
}

/// The view that puts the corner of `record`'s square at `column` and `row` of the surface.
fn view_putting(record: &PointRecord, column: i16, row: i16) -> ScreenPoint {
    let screen = record.screen();
    ScreenPoint {
        x: 48 + screen.x - column,
        y: 36 + screen.y - row,
    }
}

fn pixel(surface: &Surface, column: usize, row: usize) -> u8 {
    surface.pixels()[row * usize::from(surface.width()) + column]
}

fn drawn_pixels(surface: &Surface) -> usize {
    surface.pixels().iter().filter(|pixel| **pixel != 0).count()
}

#[test]
fn a_flat_square_is_a_diamond_of_four_pieces_at_its_corner() {
    let item = art_item();
    let art = TileArt::parse(&item).unwrap();
    let map = map(2, 2, |_, _| 0);
    let record = map.record(0, 0);
    assert_eq!(record.screen(), ScreenPoint { x: 0, y: 186 });
    let mut surface = Surface::game();
    let view = view_putting(&record, 100, 50);

    assert!(draw_square(&mut surface, art.era(Era::StoneAge), &record, view));
    assert_eq!(drawn_pixels(&surface), 576);
    let [upper_left, upper_right, lower_right, lower_left] = [0, 1, 2, 3].map(|piece| tile_byte(0, piece, 0));
    assert_eq!(pixel(&surface, 123, 50), upper_left);
    assert_eq!(pixel(&surface, 124, 50), upper_right);
    assert_eq!(pixel(&surface, 122, 50), 0);
    assert_eq!(pixel(&surface, 125, 50), 0);
    assert_eq!(pixel(&surface, 101, 61), upper_left);
    assert_eq!(pixel(&surface, 146, 61), upper_right);
    assert_eq!(pixel(&surface, 101, 62), lower_left);
    assert_eq!(pixel(&surface, 146, 62), lower_right);
    assert_eq!(pixel(&surface, 123, 73), lower_left);
    assert_eq!(pixel(&surface, 124, 73), lower_right);
    let (rows, _) = surface.pixels().as_chunks::<736>();
    let used: Vec<usize> = (0..rows.len())
        .filter(|row| rows[*row].iter().any(|pixel| *pixel != 0))
        .collect();
    assert!(used.iter().copied().eq(50..74));
}

#[test]
fn each_piece_comes_from_the_set_of_its_band() {
    let item = art_item();
    let art = TileArt::parse(&item).unwrap();
    for (height, set) in [(0, 0), (2, 3), (4, 6), (8, 9), (14, 12)] {
        let map = map(2, 2, |_, _| height);
        let record = map.record(0, 0);
        let mut surface = Surface::game();
        assert!(draw_square(
            &mut surface,
            art.era(Era::Future),
            &record,
            view_putting(&record, 48, 36)
        ));
        assert_eq!(pixel(&surface, 71, 36), tile_byte(set, 0, 0), "height {height}");
        assert_eq!(pixel(&surface, 72, 59), tile_byte(set, 2, 0), "height {height}");
    }
}

#[test]
fn a_square_with_a_piece_that_has_no_tile_leaves_the_surface_as_it_was() {
    let item = art_item();
    let art = TileArt::parse(&item).unwrap();
    let map = map(3, 3, |_, _| 0);
    let no_square = map.record(2, 0);
    let mut surface = Surface::game();
    surface.clear(9);
    let view = view_putting(&no_square, 300, 200);
    assert!(!draw_square(
        &mut surface,
        art.era(Era::StoneAge),
        &no_square,
        view
    ));
    assert!(surface.pixels().iter().all(|pixel| *pixel == 9));
}

#[test]
fn the_view_position_is_the_place_the_first_pixel_of_the_picture_shows() {
    let item = art_item();
    let art = TileArt::parse(&item).unwrap();
    let map = map(2, 2, |_, _| 31);
    assert_eq!(map.record(0, 0).screen(), ScreenPoint { x: 0, y: 0 });
    let draw = |view: ScreenPoint| {
        let mut surface = Surface::game();
        assert_eq!(draw_ground(&mut surface, art.era(Era::StoneAge), &map, view), 1);
        surface
    };

    let at_the_corner = draw(ScreenPoint { x: 0, y: 0 });
    assert_ne!(pixel(&at_the_corner, 48 + 23, 36), 0);
    let moved = draw(ScreenPoint { x: -200, y: -100 });
    assert_ne!(pixel(&moved, 48 + 200 + 23, 36 + 100), 0);
    let shifted: Vec<u8> = (0..552 * 736)
        .map(|at: usize| at.checked_sub(100 * 736 + 200))
        .map(|from| from.map_or(0, |from| at_the_corner.pixels()[from]))
        .collect();
    assert_eq!(moved.pixels(), shifted);
}

#[test]
fn a_square_is_drawn_when_its_corner_is_within_the_columns_and_rows_of_the_map_loop() {
    let item = art_item();
    let art = TileArt::parse(&item).unwrap();
    let map = map(2, 2, |_, _| 0);
    let record = map.record(0, 0);
    let squares = |column: i16, row: i16| {
        let mut surface = Surface::game();
        let drawn = draw_ground(
            &mut surface,
            art.era(Era::StoneAge),
            &map,
            view_putting(&record, column, row),
        );
        assert_eq!(drawn_pixels(&surface), drawn * 576, "corner at {column}, {row}");
        drawn
    };
    assert_eq!(squares(0, 1), 1);
    assert_eq!(squares(687, 516), 1);
    assert_eq!(squares(-1, 1), 0);
    assert_eq!(squares(0, 0), 0);
    assert_eq!(squares(688, 516), 0);
    assert_eq!(squares(687, 517), 0);
    assert_eq!(squares(-3_000, 200), 0);
    assert_eq!(squares(300, 3_000), 0);
}

#[test]
fn the_squares_of_sloping_ground_fit_together_with_no_pixel_shared() {
    let item = art_item();
    let art = TileArt::parse(&item).unwrap();
    let tiles = art.era(Era::Medieval);
    let map = map(9, 9, |x, z| x.min(z).min(8 - x).min(8 - z));
    let mut surface = Surface::game();
    let view = ScreenPoint { x: -100, y: 0 };
    assert_eq!(draw_ground(&mut surface, tiles, &map, view), 64);

    let mut shapes = std::collections::BTreeSet::new();
    let mut pixels = 0;
    for x in map.square_columns() {
        for z in map.square_rows() {
            let record = map.record(x, z);
            let variants =
                Piece::ALL.map(|piece| tiles.variant(record.ground(piece), record.other(piece)).unwrap());
            pixels += Square::cut(variants, record.shape())
                .spans()
                .iter()
                .map(|span| span.pixels.len())
                .sum::<usize>();
            shapes.insert(record.shape().get());
        }
    }
    assert!(shapes.len() >= 8, "{shapes:?}");
    assert_eq!(drawn_pixels(&surface), pixels);
}

#[test]
fn rows_and_columns_past_a_small_surface_are_left_out() {
    let item = art_item();
    let art = TileArt::parse(&item).unwrap();
    let tiles = art.era(Era::StoneAge);
    let map = map(2, 2, |_, _| 0);
    let record = map.record(0, 0);
    let mut whole = Surface::game();
    draw_square(&mut whole, tiles, &record, view_putting(&record, 100, 100));

    for (column, row) in [
        (-10, -5),
        (30, 20),
        (-47, 39),
        (59, -23),
        (-48, 0),
        (0, -24),
        (60, 0),
        (0, 40),
    ] {
        let mut small = Surface::new(60, 40);
        assert!(draw_square(
            &mut small,
            tiles,
            &record,
            view_putting(&record, column, row)
        ));
        for y in 0..40 {
            for x in 0..60 {
                let (from_x, from_y) = (100 + x - i32::from(column), 100 + y - i32::from(row));
                let expected = pixel(
                    &whole,
                    usize::try_from(from_x).unwrap(),
                    usize::try_from(from_y).unwrap(),
                );
                let found = pixel(&small, usize::try_from(x).unwrap(), usize::try_from(y).unwrap());
                assert_eq!(
                    found, expected,
                    "pixel {x}, {y} with the corner at {column}, {row}"
                );
            }
        }
    }
}
