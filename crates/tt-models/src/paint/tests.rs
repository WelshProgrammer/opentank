mod depth;

use tt_formats::Parse;
use tt_formats::model::{Face, Sides};
use tt_formats::shade::ShadeTable;

use super::*;
use crate::polygon::Texel;
use crate::testutil::{light_items, polygon, shade_items};

const SQUARE: [(i16, i16); 4] = [(1, 1), (1, 4), (4, 4), (4, 1)];
const TRIANGLE: [(i16, i16); 3] = [(1, 1), (1, 4), (4, 4)];

/// What a surface is cleared to before a see-through fill is drawn on it.
const UNDER: u8 = 9;

/// Entry `colour` of row `row` of the test shade array.
fn shade(row: u8, colour: u8) -> u8 {
    row.wrapping_add(colour)
}

/// The entry of test light table `table` at row `source` and column `under`.
fn light(table: u8, source: u8, under: u8) -> u8 {
    [7, 3, 5]
        .into_iter()
        .zip([table, source, under])
        .fold(0, |sum, (by, value)| sum.wrapping_add(value.wrapping_mul(by)))
}

/// Flags with fill routine `number` and tables `a` and `b`.
fn flags(number: u16, a: u16, b: u16) -> FaceFlags {
    FaceFlags::from_bits_retain(number | a << 9 | b << 13)
}

/// Draws `polygons` in order on `surface` with the test tables and two pages: the texels of
/// page 0 are their own column plus 100, and those of page 1 their own column.
fn paint(surface: &mut Surface, clip: Option<Clip>, polygons: &[Polygon]) -> Result<(), Error> {
    with_painter(|painter| {
        clip.map_or(painter, |clip| painter.within(clip))
            .draw_list(surface, &PolygonList::holding(polygons.to_vec()))
    })
}

/// What `draw` gives with a painter of the test tables and the two pages [`paint`] draws
/// with.
fn with_painter<T>(draw: impl FnOnce(Painter<'_>) -> T) -> T {
    let (shades, lights) = (shade_items(), light_items());
    let shades = ShadeArray::new(std::array::from_fn(|table| {
        ShadeTable::parse(&shades[table]).unwrap()
    }));
    let lights = std::array::from_fn(|table| LightTable::parse(&lights[table]).unwrap());
    let texels = [100, 0].map(|base: usize| {
        (0..256 * 256)
            .map(|at| (at % 256 + base).to_le_bytes()[0])
            .collect::<Vec<u8>>()
    });
    let pages = [&texels[0], &texels[1]].map(|texels| TexturePage::parse(texels).unwrap());
    draw(Painter::new(shades, lights, &pages))
}

/// Draws `polygons` on a 6 × 6 surface cleared to `under` and gives its rows from the top.
fn drawn_over(under: u8, polygons: &[Polygon]) -> Result<Vec<Vec<u8>>, Error> {
    let mut surface = Surface::new(6, 6);
    surface.clear(under);
    paint(&mut surface, None, polygons)?;
    Ok(surface.pixels().chunks(6).map(<[u8]>::to_vec).collect())
}

fn drawn(polygons: &[Polygon]) -> Result<Vec<Vec<u8>>, Error> {
    drawn_over(0, polygons)
}

/// A polygon with these vertices whose texture runs one texel a pixel from (`u`, 0) at its
/// first vertex.
fn textured_from(u: u8, vertices: &[(i16, i16)], page: u16) -> Polygon {
    let mut texels = [Texel::default(); Face::MAX_CORNERS];
    let (left, bottom) = vertices[0];
    for (texel, (x, y)) in texels.iter_mut().zip(vertices) {
        *texel = Texel {
            u: u + u8::try_from(x - left).unwrap(),
            v: u8::try_from(y - bottom).unwrap(),
        };
    }
    Polygon {
        flags: FaceFlags::TEXTURED,
        paint: Paint::Texture { page, texels },
        ..polygon(vertices, 0)
    }
}

fn textured(page: u16) -> Polygon {
    textured_from(0, &SQUARE, page)
}

#[test]
fn the_low_four_bits_of_the_flags_pick_the_fill() {
    let routine = |bits: u16| Routine::of(FaceFlags::from_bits_retain(bits));
    for number in [0, 1, 3, 4, 5, 7, 12, 13, 15] {
        assert_eq!(routine(number), Routine::PLAIN, "number {number}");
    }
    assert_eq!(routine(2), Routine::texture(Blend::Shaded));
    assert_eq!(routine(6), Routine::texture(Blend::ShadedKeyed));
    assert_eq!(routine(8), Routine::colour(Blend::Mixed));
    assert_eq!(routine(9), Routine::colour(Blend::ShadedMixed));
    assert_eq!(routine(10), Routine::texture(Blend::Mixed));
    assert_eq!(routine(11), Routine::texture(Blend::ShadedMixed));
    assert_eq!(routine(14), Routine::texture(Blend::MixedKeyed));
}

#[test]
fn bits_5_and_8_turn_on_bit_1_of_the_number_and_no_other_bit_changes_it() {
    let routine = |bits: u16| Routine::of(FaceFlags::from_bits_retain(bits));
    for bit in [5, 8] {
        let with_bit = |number: u16| routine(number + (1 << bit));
        assert_eq!(with_bit(0), routine(2), "bit {bit}");
        assert_eq!(with_bit(4), routine(6), "bit {bit}");
        assert_eq!(with_bit(8), routine(10), "bit {bit}");
        assert_eq!(with_bit(9), routine(11), "bit {bit}");
        assert_eq!(with_bit(12), routine(14), "bit {bit}");
        assert_eq!(with_bit(1), Routine::PLAIN, "bit {bit}");
    }
    for bit in [4, 6, 7, 9, 10, 11, 12, 13, 14, 15] {
        for number in 0..16 {
            assert_eq!(routine(number + (1 << bit)), routine(number), "bit {bit}");
        }
    }
}

#[test]
fn bits_9_to_11_and_13_to_15_number_the_two_tables() {
    let numbers = |bits: u16| {
        let flags = FaceFlags::from_bits_retain(bits);
        (
            table_number(flags, FaceFlags::TABLE_A),
            table_number(flags, FaceFlags::TABLE_B),
        )
    };
    assert_eq!(numbers(8_201), (0, 1));
    assert_eq!(numbers(16_393), (0, 2));
    assert_eq!(numbers(24_584), (0, 3));
    assert_eq!(numbers(32_777), (0, 4));
    assert_eq!(numbers(0b0001_1111_1111), (0, 0));
    assert_eq!(numbers(1 << 12), (0, 0));
    assert_eq!(numbers(5 << 9 | 7 << 13), (5, 7));
    assert_eq!(numbers(u16::MAX), (7, 7));
}

#[test]
fn a_plain_polygon_is_its_colour_through_its_shade_row() {
    let square = Polygon {
        shade_row: 40,
        ..polygon(&SQUARE, 7)
    };
    let rows = drawn(&[square]).unwrap();
    assert_eq!(rows[0], [0; 6]);
    assert_eq!(rows[1], [0; 6]);
    for row in &rows[2..5] {
        assert_eq!(row, &[0, 47, 47, 47, 0, 0]);
    }
    assert_eq!(rows[5], [0; 6]);
}

#[test]
fn a_textured_polygon_is_its_texels_through_its_shade_row() {
    let square = Polygon {
        shade_row: 3,
        ..textured(0)
    };
    let rows = drawn(&[square]).unwrap();
    for row in &rows[2..5] {
        assert_eq!(row, &[0, 103, 104, 105, 0, 0]);
    }
    let keeps_texel_0 = Polygon {
        shade_row: 3,
        ..textured(1)
    };
    assert_eq!(
        drawn_over(UNDER, &[keeps_texel_0]).unwrap()[2],
        [9, 3, 4, 5, 9, 9]
    );
}

#[test]
fn number_6_is_the_textured_fill_that_passes_over_texel_0_and_steps_on() {
    let square = Polygon {
        shade_row: 3,
        flags: flags(6, 0, 0),
        ..textured(1)
    };
    let rows = drawn_over(UNDER, &[square]).unwrap();
    for row in &rows[2..5] {
        assert_eq!(row, &[9, 9, 4, 5, 9, 9]);
    }
    let no_texel_0 = Polygon {
        shade_row: 3,
        flags: flags(6, 0, 0),
        ..textured(0)
    };
    assert_eq!(
        drawn_over(UNDER, &[no_texel_0]).unwrap()[2],
        [9, 103, 104, 105, 9, 9]
    );
}

#[test]
fn number_8_mixes_the_colour_with_what_is_under_it_whatever_the_shade_row() {
    for shade_row in [0, 40, 250] {
        let square = Polygon {
            shade_row,
            flags: flags(8, 0, 2),
            ..polygon(&SQUARE, 7)
        };
        let rows = drawn_over(UNDER, &[square]).unwrap();
        let mixed = light(2, 7, UNDER);
        assert_eq!(rows[1], [9; 6]);
        for row in &rows[2..5] {
            assert_eq!(row, &[9, mixed, mixed, mixed, 9, 9], "shade row {shade_row}");
        }
    }
}

#[test]
fn number_9_mixes_the_shaded_colour_with_what_is_under_it() {
    let square = Polygon {
        shade_row: 40,
        flags: flags(9, 0, 3),
        ..polygon(&SQUARE, 7)
    };
    let mixed = light(3, shade(40, 7), UNDER);
    assert_eq!(
        drawn_over(UNDER, &[square]).unwrap()[2],
        [9, mixed, mixed, mixed, 9, 9]
    );
    let triangle = Polygon {
        shade_row: 40,
        flags: flags(9, 0, 3),
        ..polygon(&TRIANGLE, 7)
    };
    let rows = drawn_over(UNDER, &[triangle]).unwrap();
    assert_eq!(rows[1], [9, mixed, mixed, mixed, 9, 9]);
    assert_eq!(rows[3], [9, mixed, 9, 9, 9, 9]);
    assert_eq!(rows[4], [9; 6]);
}

#[test]
fn number_10_mixes_the_texel_with_what_is_under_it_whatever_the_shade_row() {
    for shade_row in [0, 3, 250] {
        let square = Polygon {
            shade_row,
            flags: flags(10, 0, 1),
            ..textured(1)
        };
        let mixed = [0, 1, 2].map(|texel| light(1, texel, UNDER));
        assert_eq!(
            drawn_over(UNDER, &[square]).unwrap()[2],
            [9, mixed[0], mixed[1], mixed[2], 9, 9],
            "shade row {shade_row}"
        );
    }
}

#[test]
fn number_11_mixes_the_shaded_texel_with_what_is_under_it() {
    let square = Polygon {
        shade_row: 3,
        flags: flags(11, 0, 4),
        ..textured(0)
    };
    let mixed = [100, 101, 102].map(|texel| light(4, shade(3, texel), UNDER));
    let rows = drawn_over(UNDER, &[square]).unwrap();
    for row in &rows[2..5] {
        assert_eq!(row, &[9, mixed[0], mixed[1], mixed[2], 9, 9]);
    }
}

#[test]
fn a_triangle_with_number_11_reads_its_own_shade_row() {
    let triangle = |shade_row| Polygon {
        shade_row,
        flags: flags(11, 0, 4),
        ..textured_from(0, &TRIANGLE, 0)
    };
    let mixed = |shade_row, texel| light(4, shade(shade_row, texel), UNDER);
    let rows = drawn_over(UNDER, &[triangle(3)]).unwrap();
    assert_eq!(rows[1], [9; 6]);
    assert_eq!(rows[2], [9, mixed(3, 100), mixed(3, 101), 9, 9, 9]);
    assert_eq!(rows[4], [9; 6]);
    let rows = drawn_over(UNDER, &[triangle(0)]).unwrap();
    assert_eq!(rows[2], [9, mixed(0, 100), mixed(0, 101), 9, 9, 9]);
    assert_ne!(mixed(0, 100), mixed(3, 100));
}

#[test]
fn number_14_mixes_the_texel_and_passes_over_texel_0_whatever_the_shade_row() {
    for shade_row in [0, 3, 250] {
        let square = Polygon {
            shade_row,
            flags: flags(14, 0, 2),
            ..textured(1)
        };
        let mixed = [1, 2].map(|texel| light(2, texel, UNDER));
        let rows = drawn_over(UNDER, &[square]).unwrap();
        for row in &rows[2..5] {
            assert_eq!(row, &[9, 9, mixed[0], mixed[1], 9, 9], "shade row {shade_row}");
        }
    }
}

#[test]
fn a_see_through_fill_reads_the_index_under_each_pixel() {
    let mut surface = patterned(6, |x, y| u8::try_from(10 * y + x).unwrap());
    let square = Polygon {
        flags: flags(8, 0, 2),
        ..polygon(&SQUARE, 7)
    };
    paint(&mut surface, None, &[square, square]).unwrap();
    let twice = |under| light(2, 7, light(2, 7, under));
    assert_eq!(
        surface.pixels()[18..24],
        [30, twice(31), twice(32), twice(33), 34, 35]
    );
}

#[test]
fn table_a_may_be_a_light_table_with_all_256_rows() {
    let square = Polygon {
        shade_row: 250,
        flags: flags(0, 2, 0),
        ..polygon(&SQUARE, 7)
    };
    let lit = light(2, 250, 7);
    assert_eq!(drawn(&[square]).unwrap()[2], [0, lit, lit, lit, 0, 0]);
}

#[test]
fn table_b_may_be_the_shade_array_up_to_its_last_row() {
    let square = |colour| Polygon {
        shade_row: 250,
        flags: flags(8, 0, 0),
        ..polygon(&SQUARE, colour)
    };
    let mixed = shade(223, UNDER);
    assert_eq!(
        drawn_over(UNDER, &[square(223)]).unwrap()[2],
        [9, mixed, mixed, mixed, 9, 9]
    );
    assert_eq!(drawn_over(UNDER, &[square(224)]), Err(Error::ShadeRow(224)));

    let through_a = Polygon {
        shade_row: 220,
        flags: flags(9, 0, 0),
        ..polygon(&SQUARE, 4)
    };
    assert_eq!(drawn_over(UNDER, &[through_a]), Err(Error::ShadeRow(224)));
}

#[test]
fn a_texel_past_the_shade_array_as_table_b_is_refused_before_anything_is_drawn() {
    let square = |u| Polygon {
        flags: flags(10, 0, 0),
        ..textured_from(u, &SQUARE, 0)
    };
    let mixed = [221, 222, 223].map(|texel| shade(texel, UNDER));
    assert_eq!(
        drawn_over(UNDER, &[square(121)]).unwrap()[2],
        [9, mixed[0], mixed[1], mixed[2], 9, 9]
    );
    let mut surface = Surface::new(6, 6);
    surface.clear(UNDER);
    assert_eq!(
        paint(&mut surface, None, &[square(122)]),
        Err(Error::ShadeRow(224))
    );
    assert_eq!(surface.pixels(), [UNDER; 36]);
}

#[test]
fn a_table_number_past_the_fifth_is_refused() {
    for number in 5..8 {
        let refused = Err(Error::Table { number, count: 5 });
        for routine in [0, 2, 9, 11] {
            let (in_a, in_b) = (flags(routine, number, 1), flags(routine, 1, number));
            let square = |flags| {
                let square = if Routine::of(flags).reads == Reads::Texture {
                    textured(0)
                } else {
                    polygon(&SQUARE, 7)
                };
                Polygon { flags, ..square }
            };
            assert_eq!(drawn(&[square(in_a)]), refused, "table A, routine {routine}");
            assert_eq!(drawn(&[square(in_b)]), refused, "table B, routine {routine}");
        }
    }
    assert!(
        drawn(&[Polygon {
            flags: flags(9, 4, 4),
            ..polygon(&SQUARE, 7)
        }])
        .is_ok()
    );
}

#[test]
fn later_polygons_cover_earlier_ones() {
    let rows = drawn(&[polygon(&SQUARE, 7), polygon(&[(2, 1), (2, 3), (5, 3), (5, 1)], 9)]).unwrap();
    assert_eq!(rows[2], [0, 7, 7, 7, 0, 0]);
    assert_eq!(rows[3], [0, 7, 9, 9, 9, 0]);
    assert_eq!(rows[4], [0, 7, 9, 9, 9, 0]);
}

#[test]
fn what_the_original_cannot_draw_is_refused() {
    let plain = polygon(&SQUARE, 7);
    let fill = |flags| Err(Error::Unsupported(Unsupported::Fill(flags)));
    for number in [2, 6, 10, 11, 14] {
        let reads_texture = flags(number, 0, 1);
        let mismatched = Polygon {
            flags: reads_texture,
            ..plain
        };
        assert_eq!(drawn(&[mismatched]), fill(reads_texture), "number {number}");
    }
    for number in [0, 3, 8, 9, 15] {
        let reads_colour = flags(number, 0, 1);
        let mismatched = Polygon {
            flags: reads_colour,
            ..textured(0)
        };
        assert_eq!(drawn(&[mismatched]), fill(reads_colour), "number {number}");
    }

    assert_eq!(
        drawn(&[polygon(&[(1, 2), (3, 2), (5, 2)], 7)]),
        Err(Error::Level(2))
    );
    let dark = Polygon {
        shade_row: 224,
        ..plain
    };
    assert_eq!(drawn(&[dark]), Err(Error::ShadeRow(224)));
    assert_eq!(drawn(&[textured(2)]), Err(Error::Page { page: 2, count: 2 }));
}

#[test]
fn a_record_that_bit_4_makes_a_picture_needs_a_page() {
    let flags = FaceFlags::PICTURE;
    let picture = Polygon {
        flags,
        ..polygon(&SQUARE, 7)
    };
    assert_eq!(
        drawn(&[picture]),
        Err(Error::Unsupported(Unsupported::Fill(flags)))
    );
}

#[test]
fn a_polygon_partly_off_the_surface_needs_a_clipping_rectangle() {
    let clipped = Err(Error::Unsupported(Unsupported::Clipped));
    assert_eq!(drawn(&[polygon(&[(1, 1), (1, 4), (6, 4), (6, 1)], 7)]), clipped);
    assert_eq!(drawn(&[polygon(&[(-1, 1), (-1, 4), (4, 4), (4, 1)], 7)]), clipped);
    assert_eq!(drawn(&[polygon(&[(1, 1), (1, 6), (4, 6), (4, 1)], 7)]), clipped);
    assert_eq!(drawn(&[polygon(&[(1, -1), (1, 4), (4, 4), (4, 1)], 7)]), clipped);
    assert!(drawn(&[polygon(&[(0, 0), (0, 5), (5, 5), (5, 0)], 7)]).is_ok());
}

#[test]
fn a_polygon_at_or_beyond_an_edge_draws_nothing() {
    let blank = Ok(vec![vec![0; 6]; 6]);
    assert_eq!(drawn(&[polygon(&[(-9, 1), (-9, 4), (0, 4), (0, 1)], 7)]), blank);
    assert_eq!(drawn(&[polygon(&[(5, 1), (5, 4), (40, 4), (40, 1)], 7)]), blank);
    assert_eq!(drawn(&[polygon(&[(1, -7), (1, 0), (4, 0), (4, -7)], 7)]), blank);
    assert_eq!(drawn(&[polygon(&[(1, 5), (1, 30), (4, 30), (4, 5)], 7)]), blank);
}

#[test]
fn a_refused_polygon_stops_the_list_with_the_earlier_ones_drawn() {
    let mut surface = Surface::new(6, 6);
    let list = [polygon(&SQUARE, 7), textured(2), polygon(&SQUARE, 9)];
    assert_eq!(
        paint(&mut surface, None, &list),
        Err(Error::Page { page: 2, count: 2 })
    );
    assert_eq!(surface.pixels()[6 * 2..6 * 3], [0, 7, 7, 7, 0, 0]);
}

/// The index of the pixel at column `x` of row `y`, counted from the top, of the surface the
/// rectangle tests draw over.
fn pattern(x: u16, y: u16) -> u8 {
    (5 * x + 3 * y + 1).to_le_bytes()[0]
}

/// A square surface of `side` pixels whose pixel at column `x` of row `y`, counted from the
/// top, is `index(x, y)`.
fn patterned(side: u16, index: fn(u16, u16) -> u8) -> Surface {
    let mut surface = Surface::new(side, side);
    let places = (0..side).flat_map(|y| (0..side).map(move |x| (x, y)));
    for (pixel, (x, y)) in surface.pixels_mut().iter_mut().zip(places) {
        *pixel = index(x, y);
    }
    surface
}

/// A polygon of 3 or 4 `sides` that covers most of a 16 × 16 surface, drawn with routine
/// `number` through shade row 5 and light table 2. Its texture has texel 0 down its left edge.
fn wide(number: u16, sides: Sides) -> Polygon {
    let corners: &[(i16, i16)] = match sides {
        Sides::Three => &[(2, 1), (1, 13), (14, 8)],
        Sides::Four => &[(2, 1), (1, 12), (13, 14), (14, 3)],
    };
    let flags = flags(number, 0, 2);
    let mut texels = [Texel::default(); Face::MAX_CORNERS];
    for (texel, (u, v)) in texels.iter_mut().zip([(0, 0), (0, 60), (70, 60), (70, 0)]) {
        *texel = Texel { u, v };
    }
    let paint = match Routine::of(flags).reads {
        Reads::Colour => Paint::Colour(7),
        Reads::Texture => Paint::Texture { page: 1, texels },
    };
    Polygon {
        shade_row: 5,
        flags,
        paint,
        ..polygon(corners, 0)
    }
}

/// The 16 × 16 patterned surface with `polygon` drawn on it.
fn over_the_pattern(clip: Option<Clip>, polygon: Polygon) -> Vec<u8> {
    let mut surface = patterned(16, pattern);
    paint(&mut surface, clip, &[polygon]).unwrap();
    surface.pixels().to_vec()
}

#[test]
fn a_cut_polygon_is_the_whole_one_inside_the_rectangle_and_nothing_outside_it() {
    let clip = Clip {
        x0: 5,
        y0: 4,
        x1: 10,
        y1: 9,
    };
    let places = || (0..16_u16).flat_map(|y| (0..16_u16).map(move |x| (x, y)));
    for sides in [Sides::Three, Sides::Four] {
        for number in 0..16 {
            let whole = over_the_pattern(None, wide(number, sides));
            let cut = over_the_pattern(Some(clip), wide(number, sides));
            let mut changed = 0;
            for ((x, y), (whole, cut)) in places().zip(whole.iter().zip(&cut)) {
                let inside = (5..=10).contains(&x) && (6..=11).contains(&y);
                let expected = if inside { *whole } else { pattern(x, y) };
                assert_eq!(
                    *cut, expected,
                    "number {number}, {sides:?}, column {x} of row {y}"
                );
                changed += usize::from(*cut != pattern(x, y));
            }
            assert!(
                changed > 20,
                "number {number}, {sides:?}: {changed} pixels changed"
            );
        }
    }
}

#[test]
fn a_rectangle_that_covers_the_surface_cuts_nothing() {
    let all = Clip {
        x0: 0,
        y0: 0,
        x1: 15,
        y1: 15,
    };
    let beyond = Clip {
        x0: -40,
        y0: -40,
        x1: 400,
        y1: 400,
    };
    for sides in [Sides::Three, Sides::Four] {
        for number in [0, 2, 6, 8, 9, 10, 11, 14] {
            let whole = over_the_pattern(None, wide(number, sides));
            assert_eq!(over_the_pattern(Some(all), wide(number, sides)), whole);
            assert_eq!(over_the_pattern(Some(beyond), wide(number, sides)), whole);
        }
    }
}

#[test]
fn a_rectangle_wholly_outside_the_polygon_leaves_the_surface_alone() {
    let untouched = patterned(16, pattern);
    let rectangles = [
        (0, 0, 15, 0),
        (0, 15, 15, 15),
        (0, 0, 0, 15),
        (15, 0, 15, 15),
        (20, 20, 30, 30),
        (-9, -9, -1, -1),
        (10, 9, 5, 4),
    ];
    for (x0, y0, x1, y1) in rectangles {
        let clip = Clip { x0, y0, x1, y1 };
        for sides in [Sides::Three, Sides::Four] {
            for number in [0, 2, 6, 8, 9, 10, 11, 14] {
                assert_eq!(
                    over_the_pattern(Some(clip), wide(number, sides)),
                    untouched.pixels(),
                    "number {number}, {sides:?}, {clip:?}"
                );
            }
        }
    }
}

#[test]
fn with_a_rectangle_a_polygon_partly_off_the_surface_is_cut_to_it() {
    let all = Clip {
        x0: -50,
        y0: -50,
        x1: 50,
        y1: 50,
    };
    let rows = |polygon| {
        let mut surface = Surface::new(6, 6);
        paint(&mut surface, Some(all), &[polygon]).unwrap();
        surface.pixels().chunks(6).map(<[u8]>::to_vec).collect::<Vec<_>>()
    };
    let off_the_left = rows(polygon(&[(-2, 1), (-2, 4), (3, 4), (3, 1)], 7));
    assert_eq!(off_the_left[1], [0; 6]);
    assert_eq!(off_the_left[2], [7, 7, 7, 0, 0, 0]);
    let off_the_right_and_top = rows(polygon(&[(4, 3), (4, 9), (9, 9), (9, 3)], 7));
    assert_eq!(off_the_right_and_top[0], [0, 0, 0, 0, 7, 7]);
    assert_eq!(off_the_right_and_top[2], [0, 0, 0, 0, 7, 7]);
    assert_eq!(off_the_right_and_top[3], [0; 6]);
    let beyond_the_edge = rows(polygon(&[(5, 1), (5, 4), (40, 4), (40, 1)], 7));
    assert_eq!(beyond_the_edge[2], [0, 0, 0, 0, 0, 7]);

    let mut texture = textured_from(0, &[(-2, 1), (-2, 4), (3, 4), (3, 1)], 0);
    texture.shade_row = 3;
    assert_eq!(rows(texture)[2], [105, 106, 107, 0, 0, 0]);
}
