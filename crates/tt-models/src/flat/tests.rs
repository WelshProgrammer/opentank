use tt_formats::Fixed;
use tt_formats::Parse as _;
use tt_formats::pictures::{PictureNumber, PictureTable, text};
use tt_formats::shade::{LIGHT_TABLES, LightTable, ShadeTable};
use tt_maths::Matrix;

use super::*;
use crate::list::{ListNumber, PolygonList};
use crate::paint::Painter;
use crate::shade::ShadeArray;
use crate::testutil::{light_items, scene, shade_items};

/// What the test surface is cleared to.
const UNDER: u8 = 9;

/// The side of the test surface.
const SIDE: u16 = 16;

/// A view that holds every place the list tests put a picture.
const VIEW: Clip = Clip {
    x0: 0,
    y0: -100,
    x1: 700,
    y1: 551,
};

/// The texel of the test page at column `u` of row `v`: 0 where the two are equal, and
/// otherwise the column in the low four bits and the row in the high four.
fn texel(u: u8, v: u8) -> u8 {
    if u == v { 0 } else { u % 16 + 16 * (v % 16) }
}

/// The record of a picture with these flags whose rectangle runs from `from` to `to`, both
/// as a column and a row of page 0, with its middle at `middle`.
fn picture(flags: FaceFlags, middle: (i16, i16), from: (u8, u8), to: (u8, u8)) -> Polygon {
    let mut vertices = [Vertex::default(); Face::MAX_CORNERS];
    vertices[0] = Vertex {
        x: middle.0,
        y: middle.1,
    };
    let mut texels = [Texel::default(); Face::MAX_CORNERS];
    texels[0] = Texel { u: from.0, v: from.1 };
    texels[1] = Texel { u: to.0, v: to.1 };
    Polygon {
        key: 0,
        shade_row: 0,
        flags: FaceFlags::PICTURE | flags,
        sides: Sides::Four,
        vertices,
        paint: Paint::Texture { page: 0, texels },
        depth: Depth::Key,
    }
}

/// Draws `polygon` on a surface cleared to [`UNDER`] and gives its rows from the top.
fn drawn(clip: Option<Clip>, polygon: &Polygon) -> Result<Vec<Vec<u8>>, Error> {
    let (shades, lights) = (shade_items(), light_items());
    let shades = ShadeArray::new(std::array::from_fn(|table| {
        ShadeTable::parse(&shades[table]).unwrap()
    }));
    let lights: [LightTable<'_>; LIGHT_TABLES] =
        std::array::from_fn(|table| LightTable::parse(&lights[table]).unwrap());
    let texels: Vec<u8> = (0..=u8::MAX)
        .flat_map(|v| (0..=u8::MAX).map(move |u| texel(u, v)))
        .collect();
    let pages = [TexturePage::parse(&texels).unwrap()];
    let painter = Painter::new(shades, lights, &pages);
    let mut surface = Surface::new(SIDE, SIDE);
    surface.clear(UNDER);
    clip.map_or(painter, |clip| painter.within(clip))
        .draw(&mut surface, polygon)?;
    Ok(surface
        .pixels()
        .chunks(usize::from(SIDE))
        .map(<[u8]>::to_vec)
        .collect())
}

/// The pixels of `rows` that are not [`UNDER`], as (column, row from the bottom, index).
fn marks(rows: &[Vec<u8>]) -> Vec<(usize, usize, u8)> {
    let mut marks = Vec::new();
    for (from_top, row) in rows.iter().enumerate() {
        for (column, pixel) in row.iter().enumerate().filter(|(_, pixel)| **pixel != UNDER) {
            marks.push((column, rows.len() - 1 - from_top, *pixel));
        }
    }
    marks.sort_unstable();
    marks
}

#[test]
fn a_picture_is_copied_about_its_middle_with_its_last_row_lowest() {
    let rows = drawn(None, &picture(FaceFlags::empty(), (8, 8), (2, 3), (5, 5))).unwrap();
    let mut expected = Vec::new();
    for (column, u) in (6..10).zip(2..6) {
        for (row, v) in (7..10).zip([5, 4, 3]) {
            if u != v {
                expected.push((column, row, texel(u, v)));
            }
        }
    }
    expected.sort_unstable();
    assert_eq!(marks(&rows), expected);
    assert_eq!(expected.len(), 4 * 3 - 3, "a texel of 0 leaves its pixel alone");
}

#[test]
fn an_odd_side_puts_its_extra_pixel_right_of_and_above_the_middle() {
    let rows = drawn(None, &picture(FaceFlags::empty(), (8, 8), (1, 12), (5, 12))).unwrap();
    let columns: Vec<usize> = marks(&rows).iter().map(|(column, ..)| *column).collect();
    assert_eq!(columns, [6, 7, 8, 9, 10]);
    assert!(marks(&rows).iter().all(|(_, row, _)| *row == 8));

    let one = drawn(None, &picture(FaceFlags::empty(), (3, 4), (7, 2), (7, 2))).unwrap();
    assert_eq!(marks(&one), [(3, 4, texel(7, 2))]);
}

#[test]
fn a_rectangle_keeps_the_pixels_inside_it_and_their_own_texels() {
    let whole = picture(FaceFlags::empty(), (8, 8), (2, 3), (5, 5));
    let clip = Clip {
        x0: 7,
        y0: 8,
        x1: 8,
        y1: 20,
    };
    let rows = drawn(Some(clip), &whole).unwrap();
    assert_eq!(
        marks(&rows),
        [(7, 8, texel(3, 4)), (8, 9, texel(4, 3))],
        "the texels at (3, 3) and (4, 4) are 0"
    );

    let outside = Clip {
        x0: 10,
        y0: 0,
        x1: 15,
        y1: 15,
    };
    assert_eq!(marks(&drawn(Some(outside), &whole).unwrap()), []);
    let backwards = Clip { x0: 9, x1: 6, ..clip };
    assert_eq!(marks(&drawn(Some(backwards), &whole).unwrap()), []);
}

#[test]
fn a_rectangle_cuts_a_picture_that_hangs_off_the_surface() {
    let everything = Clip {
        x0: -100,
        y0: -100,
        x1: 100,
        y1: 100,
    };
    let corner = picture(FaceFlags::empty(), (0, 15), (2, 6), (5, 8));
    let rows = drawn(Some(everything), &corner).unwrap();
    assert_eq!(
        marks(&rows),
        [
            (0, 14, texel(4, 8)),
            (0, 15, texel(4, 7)),
            (1, 14, texel(5, 8)),
            (1, 15, texel(5, 7)),
        ]
    );
    assert_eq!(
        drawn(None, &corner),
        Err(Error::Unsupported(Unsupported::Clipped))
    );
    let away = picture(FaceFlags::empty(), (40, 8), (2, 6), (5, 8));
    assert_eq!(marks(&drawn(None, &away).unwrap()), []);
}

#[test]
fn a_side_that_is_not_positive_as_a_signed_byte_draws_nothing() {
    let wide = picture(FaceFlags::empty(), (8, 8), (0, 1), (128, 1));
    assert_eq!(marks(&drawn(None, &wide).unwrap()), []);
    let tall = picture(FaceFlags::empty(), (8, 8), (1, 0), (1, 200));
    assert_eq!(marks(&drawn(None, &tall).unwrap()), []);
    let backwards = picture(FaceFlags::empty(), (8, 8), (5, 1), (4, 1));
    assert_eq!(marks(&drawn(None, &backwards).unwrap()), []);
    let widest = picture(FaceFlags::empty(), (8, 8), (0, 1), (127, 1));
    let everything = Clip {
        x0: 0,
        y0: 0,
        x1: 15,
        y1: 15,
    };
    assert_eq!(marks(&drawn(Some(everything), &widest).unwrap()).len(), 16);
}

#[test]
fn a_blended_picture_goes_through_table_b_with_what_is_under_it() {
    let table_b = |number: u16| FaceFlags::from_bits_retain(number << 13);
    let through = |table: u8, source: u8| {
        [7, 3, 5]
            .into_iter()
            .zip([table, source, UNDER])
            .fold(0_u8, |sum, (by, value)| sum.wrapping_add(value.wrapping_mul(by)))
    };
    let blended = picture(FaceFlags::BLENDED | table_b(2), (8, 8), (2, 3), (3, 3));
    assert_eq!(
        marks(&drawn(None, &blended).unwrap()),
        [(7, 8, through(2, texel(2, 3)))],
        "the texel of 0 beside it is passed over"
    );

    let through_shades = picture(FaceFlags::BLENDED, (8, 8), (2, 1), (2, 1));
    assert_eq!(
        marks(&drawn(None, &through_shades).unwrap()),
        [(8, 8, texel(2, 1).wrapping_add(UNDER))],
        "row t of the shade array at column d"
    );
    let past_the_array = picture(FaceFlags::BLENDED, (8, 8), (1, 14), (2, 14));
    assert_eq!(drawn(None, &past_the_array), Err(Error::ShadeRow(texel(1, 14))));
    let no_table = picture(FaceFlags::BLENDED | table_b(5), (8, 8), (2, 1), (2, 1));
    assert_eq!(drawn(None, &no_table), Err(Error::Table { number: 5, count: 5 }));
}

#[test]
fn the_flags_pick_one_of_four_routines() {
    let of = |flags: u16| Routine::of(FaceFlags::from_bits_retain(flags));
    assert_eq!([18, 19].map(of), [Routine::Copy; 2]);
    assert_eq!([4_112, 4_114].map(of), [Routine::Displace; 2]);
    assert_eq!([26, 8_218, 16_410, 24_602].map(of), [Routine::Blend; 4]);
    assert_eq!(
        [27, 16_393, 24_585, 32_777].map(of),
        [Routine::ShadedBlend; 4],
        "bit 0 with bit 3, whatever bit 12 is"
    );
    assert_eq!(of(4_123), Routine::ShadedBlend);

    let colour = Polygon {
        paint: Paint::Colour(7),
        ..picture(FaceFlags::empty(), (8, 8), (2, 3), (5, 5))
    };
    assert!(drawn(None, &colour).is_err(), "a picture with no texture");
}

#[test]
fn a_shaded_blend_takes_its_texel_through_table_a_at_the_shade_row_first() {
    let tables = |a: u16, b: u16| FaceFlags::from_bits_retain(a << 9 | b << 13);
    let light = |table: u8, row: u8, column: u8| {
        [7, 3, 5]
            .into_iter()
            .zip([table, row, column])
            .fold(0_u8, |sum, (by, value)| sum.wrapping_add(value.wrapping_mul(by)))
    };
    let shaded = |a: u16, b: u16, shade_row: u8| Polygon {
        shade_row,
        ..picture(
            FaceFlags::BLENDED | FaceFlags::SHADED | tables(a, b),
            (8, 8),
            (2, 3),
            (3, 3),
        )
    };
    let source = texel(2, 3);
    assert_eq!(
        marks(&drawn(None, &shaded(0, 3, 5)).unwrap()),
        [(7, 8, light(3, source + 5, UNDER))],
        "row 5 of the shade array, then table B 3; the texel of 0 beside it is passed over"
    );
    assert_eq!(
        marks(&drawn(None, &shaded(1, 2, 5)).unwrap()),
        [(7, 8, light(2, light(1, 5, source), UNDER))],
        "table A may be a light table too"
    );
    assert_eq!(drawn(None, &shaded(0, 3, 230)), Err(Error::ShadeRow(230)));
    assert_eq!(
        drawn(None, &shaded(0, 0, 180)),
        Err(Error::ShadeRow(source + 180)),
        "the shade array as table B has no row for what table A gives"
    );
}

/// A surface of [`SIDE`] a side whose pixel at column `c` of row `r` from the top is
/// `r` × 16 + `c`.
fn numbered() -> Surface {
    let mut surface = Surface::new(SIDE, SIDE);
    for (at, pixel) in surface.pixels_mut().iter_mut().enumerate() {
        *pixel = u8::try_from(at).unwrap();
    }
    surface
}

/// A page of zeros with `words` in it, each as (column, row, word).
fn page_of(words: &[(u8, u8, i16)]) -> Box<[u8; TexturePage::SIZE * TexturePage::SIZE]> {
    let zeros = vec![0; TexturePage::SIZE * TexturePage::SIZE].into_boxed_slice();
    let mut page: Box<[u8; TexturePage::SIZE * TexturePage::SIZE]> = zeros.try_into().unwrap();
    for (u, v, word) in words {
        let at = usize::from(*v) * TexturePage::SIZE + usize::from(*u);
        let [low, high] = word.to_le_bytes();
        page[at] = low;
        page[(at + 1) % page.len()] = high;
    }
    page
}

/// The pixels that [`displace`] changed on a [`numbered`] surface, as (column, row from the
/// top, value).
fn moved(
    clip: Option<Clip>,
    page: &[u8; TexturePage::SIZE * TexturePage::SIZE],
    from: (u8, u8),
    to: (u8, u8),
) -> Vec<(usize, usize, u8)> {
    let mut surface = numbered();
    let texels = [Texel { u: from.0, v: from.1 }, Texel { u: to.0, v: to.1 }];
    displace(&mut surface, clip, page, Vertex { x: 8, y: 8 }, texels).unwrap();
    let side = usize::from(SIDE);
    let pixels = surface.pixels().iter().enumerate();
    pixels
        .filter(|(at, pixel)| usize::from(**pixel) != *at)
        .map(|(at, pixel)| (at % side, at / side, *pixel))
        .collect()
}

#[test]
fn the_heat_haze_copies_each_pixel_of_the_left_half_from_where_its_word_points() {
    let page = page_of(&[
        (10, 21, 1),
        (12, 21, 16),
        (14, 21, -17),
        (16, 21, 0),
        (10, 20, 16),
        (18, 21, 5),
    ]);
    assert_eq!(
        moved(None, &page, (10, 20), (17, 21)),
        [(4, 7, 132), (4, 8, 133), (5, 8, 149), (6, 8, 117)],
        "eight columns from 4, of which the first four change; the word of a pixel is two \
         columns on from the one before; the row above reads the row below as it was"
    );
}

#[test]
fn the_heat_haze_cut_on_the_left_starts_one_byte_on_for_each_column_cut() {
    let page = page_of(&[(10, 21, 1), (11, 21, 2), (13, 21, 3)]);
    let clip = Clip {
        x0: 5,
        y0: 7,
        x1: 15,
        y1: 7,
    };
    assert_eq!(
        moved(Some(clip), &page, (10, 20), (17, 21)),
        [(5, 8, 135), (6, 8, 137)],
        "seven columns are left from 5, so three change, with the words at 11, 13 and 15"
    );
}

#[test]
fn the_heat_haze_draws_nothing_with_one_column_left_and_leaves_a_pixel_whose_word_leads_off_the_surface() {
    let page = page_of(&[(10, 21, 1), (10, 20, -32_768), (12, 20, 32_767), (14, 20, -1)]);
    let one_column = Clip {
        x0: 4,
        y0: 0,
        x1: 4,
        y1: 15,
    };
    assert_eq!(moved(Some(one_column), &page, (10, 20), (17, 21)), []);
    assert_eq!(
        moved(None, &page, (10, 20), (17, 21)),
        [(6, 7, 117), (4, 8, 133)],
        "the two words that lead off the surface change nothing"
    );
}

#[test]
fn a_word_of_the_heat_haze_at_the_end_of_a_row_takes_its_high_byte_from_the_next_row() {
    let mut page = page_of(&[]);
    page[20 * TexturePage::SIZE + 255] = 254;
    page[21 * TexturePage::SIZE] = 255;
    assert_eq!(
        moved(None, &page, (255, 20), (6, 20)),
        [(4, 7, 114)],
        "the word is -2: the byte after column 255 of row 20 is the first of row 21"
    );
    let mut last = page_of(&[]);
    last[TexturePage::SIZE * TexturePage::SIZE - 1] = 3;
    assert_eq!(
        moved(None, &last, (255, 255), (6, 255)),
        [(4, 7, 119)],
        "the word at the page's last byte has a high byte of 0"
    );
}

#[test]
fn the_heat_haze_moves_by_the_same_rows_and_columns_on_a_wider_surface() {
    let width = Surface::GAME_WIDTH + 70;
    let mut surface = Surface::new(width, SIDE);
    let value =
        |at: usize| u8::try_from(at / usize::from(width) * 16 + at % usize::from(width) % 16).unwrap();
    for (at, pixel) in surface.pixels_mut().iter_mut().enumerate() {
        *pixel = value(at);
    }
    let row = i16::try_from(Surface::GAME_WIDTH).unwrap();
    let page = page_of(&[(10, 21, row + 1), (12, 21, -row - 1), (14, 21, 2 * row - 3)]);
    let texels = [Texel { u: 10, v: 20 }, Texel { u: 17, v: 21 }];
    displace(&mut surface, None, &page, Vertex { x: 8, y: 8 }, texels).unwrap();
    let changed: Vec<_> = surface
        .pixels()
        .iter()
        .enumerate()
        .filter(|(at, pixel)| **pixel != value(*at))
        .map(|(at, pixel)| (at % usize::from(width), at / usize::from(width), *pixel))
        .collect();
    assert_eq!(
        changed,
        [(4, 8, 149), (5, 8, 116), (6, 8, 163)],
        "a row down and a column right, a row up and a column left, and two rows down and \
         three columns left"
    );
}

#[test]
fn a_picture_goes_onto_a_list_as_one_record_keyed_by_its_position() {
    let item = text(|_| 2, |number| [u16::from(number), 40, 6, 9]);
    let table = PictureTable::parse(&item).unwrap();
    let plain = table.get(PictureNumber::new(100).unwrap());
    let blended = table.get(PictureNumber::new(8).unwrap());
    let at = Vertex { x: 300, y: -4 };
    let placed = |depth: i32| Placement {
        first_page: 7,
        flags: FaceFlags::from_bits_retain(1 << 13),
        ..Placement::new(Matrix::IDENTITY.with_translation([5 * Fixed::ONE.0, 9 * Fixed::ONE.0, depth]))
    };
    let mut list = PolygonList::new(ListNumber::Markers);
    assert_eq!(
        list.add_picture(&scene(1), &placed(3 * Fixed::ONE.0), plain, at, VIEW),
        Ok(true)
    );
    assert_eq!(
        list.add_picture(&scene(1), &placed(-1), blended, at, VIEW),
        Ok(true)
    );
    let [first, second] = list.polygons() else {
        panic!("two records");
    };
    assert_eq!(
        first.key(),
        768,
        "the test view makes 256 of depth of each unit of z"
    );
    assert_eq!(second.key(), -1);
    assert_eq!((first.shade_row(), second.shade_row()), (0, 0));
    assert_eq!(first.flags().bits(), 18 + 8_192);
    assert_eq!(second.flags().bits(), 26 + 8_192);
    assert_eq!(first.vertices[0], at);
    assert_eq!(
        first.paint(),
        Paint::Texture {
            page: 9,
            texels: [
                Texel { u: 100, v: 40 },
                Texel { u: 105, v: 48 },
                Texel::default(),
                Texel::default()
            ],
        }
    );

    let cut = Placement {
        cut: Some(tt_formats::Fixed::ZERO),
        ..placed(0)
    };
    assert_eq!(
        list.add_picture(&scene(1), &cut, plain, at, VIEW),
        Err(Unsupported::CutAtHeight)
    );
    for _ in 0..200 {
        list.add_picture(&scene(1), &placed(0), plain, at, VIEW).unwrap();
    }
    assert_eq!(list.polygons().len(), ListNumber::Markers.capacity());
}

#[test]
fn a_pictures_key_adds_three_float_terms_to_the_views_depth() {
    let view = Matrix::new([[0; 4], [0; 4], [2_455_440, 2_014_720, 2_455_440, -70_000]]);
    let scene = Scene { view, ..scene(1) };
    assert_eq!(
        scene.point_key([0, 0, 0]),
        -2,
        "−70,000 in whole units, rounded down"
    );
    assert_eq!(
        scene.point_key([Fixed::ONE.0, 0, 0]),
        36,
        "2,455,440 − 70,000 is 36.4 units"
    );
    assert_eq!(scene.point_key([Fixed::ONE.0, Fixed::ONE.0, Fixed::ONE.0]), 104);
    assert_eq!(
        scene.point_key([-Fixed::ONE.0, -Fixed::ONE.0, -Fixed::ONE.0]),
        -107
    );
    // 2,455,440 × 3 / 65,536 is 112.4 and rounds to 112; 2,014,720 × 3 / 65,536 is 92.2.
    assert_eq!(
        scene.point_key([3, 3, 3]),
        (112 + 92 + 112 - 70_000_i32).div_euclid(Fixed::ONE.0)
    );
    let far = Scene {
        view: Matrix::new([[0; 4], [0; 4], [0, 0, 100_000_001, 0]]),
        ..scene
    };
    assert_eq!(
        far.point_key([0, 0, 3 * Fixed::ONE.0]),
        4_577,
        "the float keeps 24 bits of 300,000,003"
    );
}

#[test]
fn the_shade_row_is_written_only_with_bit_0_of_the_added_flags() {
    let item = text(|_| 0, |_| [0, 0, 6, 9]);
    let table = PictureTable::parse(&item).unwrap();
    let plain = table.get(PictureNumber::new(100).unwrap());
    let placement = |flags: FaceFlags| Placement {
        flags,
        first_shade_row: 64,
        ambient: 3,
        ..Placement::new(Matrix::IDENTITY)
    };
    let scene = Scene {
        ambient: 16,
        ..scene(1)
    };
    let at = Vertex { x: 8, y: 8 };
    assert_eq!(
        record_of(&scene, &placement(FaceFlags::SHADED), Shown::whole(plain), at).shade_row(),
        83
    );
    assert_eq!(
        record_of(&scene, &placement(FaceFlags::BLENDED), Shown::whole(plain), at).shade_row(),
        0
    );
}

#[test]
fn a_picture_wholly_outside_the_view_is_dropped() {
    let item = text(
        |_| 0,
        |number| if number == 0 { [0, 0, 7, 5] } else { [0, 0, 8, 6] },
    );
    let table = PictureTable::parse(&item).unwrap();
    let even = table.get(PictureNumber::new(1).unwrap()).rectangle();
    let odd = table.get(PictureNumber::new(0).unwrap()).rectangle();
    // Columns 48 to 687 and rows 36 to 515 from the top of the game's surface.
    let view = Clip {
        x0: 48,
        y0: 36,
        x1: 687,
        y1: 515,
    };
    let kept = |rectangle, column: i16, row: i16| {
        let at = Vertex {
            x: column,
            y: 552 - row,
        };
        in_view(rectangle, at, view)
    };
    // 8 by 6 covers columns sx − 4 to sx + 3 and rows sy − 3 to sy + 2.
    assert!(kept(even, 300, 300));
    assert!(kept(even, 45, 300), "its last column is 48");
    assert!(!kept(even, 44, 300));
    assert!(kept(even, 691, 300), "its first column is 687");
    assert!(!kept(even, 692, 300));
    assert!(kept(even, 300, 34), "its last row is 36");
    assert!(!kept(even, 300, 33));
    assert!(kept(even, 300, 518), "its first row is 515");
    assert!(!kept(even, 300, 519));
    // 7 by 5 is tested as columns sx − 3 to sx + 2 and rows sy − 2 to sy + 1.
    assert!(kept(odd, 46, 35));
    assert!(!kept(odd, 45, 35));
    assert!(!kept(odd, 46, 34));
    assert!(kept(odd, 690, 517));
    assert!(!kept(odd, 691, 517));
    assert!(!kept(odd, 690, 518));

    let picture = table.get(PictureNumber::new(1).unwrap());
    let mut list = PolygonList::new(ListNumber::Markers);
    let outside = Vertex { x: 44, y: 252 };
    assert_eq!(
        list.add_picture(
            &scene(1),
            &Placement::new(Matrix::IDENTITY),
            picture,
            outside,
            view
        ),
        Ok(false)
    );
    assert_eq!(list.polygons(), []);
}
