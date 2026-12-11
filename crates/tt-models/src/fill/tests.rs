use std::ops::Range;

use tt_formats::model::Sides;

use super::texture::{Page, Source};
use super::*;
use crate::polygon::Texel;

/// The surface as text, top row first: a dot for 0 and a hash for anything else.
fn picture(surface: &Surface) -> Vec<String> {
    surface
        .pixels()
        .chunks(usize::from(surface.width()))
        .map(|row| {
            row.iter()
                .map(|pixel| if *pixel == 0 { '.' } else { '#' })
                .collect()
        })
        .collect()
}

fn vertices(corners: &[(i16, i16)]) -> Vec<Vertex> {
    corners.iter().map(|(x, y)| Vertex { x: *x, y: *y }).collect()
}

fn sides(corners: &[(i16, i16)]) -> Sides {
    if corners.len() == 3 {
        Sides::Three
    } else {
        Sides::Four
    }
}

fn filled_within(
    bounds: Bounds,
    width: u16,
    height: u16,
    corners: &[(i16, i16)],
) -> Result<Vec<String>, Error> {
    let mut surface = Surface::new(width, height);
    let vertices = vertices(corners);
    let outline = Outline::new(&vertices)?;
    plain(&mut surface, &outline, sides(corners), bounds, |_, _, pixels| {
        pixels.fill(1);
    })?;
    Ok(picture(&surface))
}

fn filled(width: u16, height: u16, corners: &[(i16, i16)]) -> Result<Vec<String>, Error> {
    filled_within(Bounds::Whole, width, height, corners)
}

fn cut(x0: i16, y0: i16, x1: i16, y1: i16) -> Bounds {
    Bounds::Cut(Clip { x0, y0, x1, y1 })
}

/// A page whose texel at column u of row v is `texel(u, v)`.
fn page(texel: impl Fn(u8, u8) -> u8) -> Box<Page> {
    let texels: Vec<u8> = (0..=u8::MAX)
        .flat_map(|v| (0..=u8::MAX).map(move |u| (u, v)))
        .map(|(u, v)| texel(u, v))
        .collect();
    texels.try_into().expect("256 rows of 256")
}

/// A row of what a textured fill draws: the u and the v of each pixel, and `None` where it
/// draws nothing.
type Sampled = Vec<Option<(u8, u8)>>;

fn sampled(width: u16, height: u16, corners: &[(i16, i16, u8, u8)]) -> Vec<Sampled> {
    sampled_within(Bounds::Whole, width, height, corners)
}

/// The rows a textured fill draws within `bounds`, top row first.
fn sampled_within(bounds: Bounds, width: u16, height: u16, corners: &[(i16, i16, u8, u8)]) -> Vec<Sampled> {
    let positions: Vec<(i16, i16)> = corners.iter().map(|(x, y, ..)| (*x, *y)).collect();
    let vertices = vertices(&positions);
    let texels: Vec<Texel> = corners.iter().map(|(.., u, v)| Texel { u: *u, v: *v }).collect();
    let draw = |page: &Page| {
        let mut surface = Surface::new(width, height);
        surface.clear(255);
        let source = Source {
            page,
            texels: &texels,
        };
        let outline = Outline::new(&vertices).unwrap();
        textured(
            &mut surface,
            &outline,
            sides(&positions),
            bounds,
            &source,
            |_, _, pixel, texel| *pixel = texel,
        )
        .unwrap();
        surface
    };
    let covered = draw(&page(|_, _| 0));
    let (u, v) = (draw(&page(|u, _| u)), draw(&page(|_, v| v)));
    let pixels = covered.pixels().iter().zip(u.pixels().iter().zip(v.pixels()));
    pixels
        .map(|(covered, (u, v))| (*covered == 0).then_some((*u, *v)))
        .collect::<Vec<_>>()
        .chunks(usize::from(width))
        .map(<[_]>::to_vec)
        .collect()
}

#[test]
fn a_four_sided_polygon_stops_short_of_its_right_edge_and_its_top_row() {
    assert_eq!(
        filled(8, 6, &[(2, 1), (2, 5), (6, 5), (6, 1)]).unwrap(),
        [
            "........", "..####..", "..####..", "..####..", "..####..", "........"
        ]
    );
}

#[test]
fn a_triangle_fills_its_top_row_too() {
    assert_eq!(
        filled(8, 4, &[(1, 0), (1, 3), (5, 3)]).unwrap(),
        [".####...", ".###....", ".#......", "........"]
    );
}

#[test]
fn both_sides_move_to_their_next_edge_at_a_vertex() {
    assert_eq!(
        filled(9, 7, &[(4, 0), (1, 3), (4, 6), (7, 3)]).unwrap(),
        [
            ".........",
            "...##....",
            "..####...",
            ".######..",
            "..####...",
            "...##....",
            "........."
        ]
    );
}

#[test]
fn a_polygon_wound_the_other_way_has_its_sides_crossed_and_no_pixels() {
    let empty = vec!["......"; 6];
    assert_eq!(filled(6, 6, &[(1, 1), (4, 1), (4, 4), (1, 4)]).unwrap(), empty);
    assert_eq!(
        filled(6, 6, &[(1, 1), (1, 4), (4, 4), (4, 1)]).unwrap()[2],
        ".###.."
    );
}

#[test]
fn a_side_that_turns_downwards_keeps_that_edges_slope() {
    let corners = [(1, 0), (1, 3), (0, 0), (6, 1)];
    assert_eq!(
        filled(16, 4, &corners).unwrap(),
        [
            "................",
            ".###########....",
            ".#####..........",
            "................"
        ]
    );
    assert_eq!(
        filled(8, 4, &corners),
        Err(Error::OffSurface {
            row: 2,
            end: 12,
            width: 8
        })
    );
}

#[test]
fn a_polygon_on_one_row_is_refused() {
    assert_eq!(
        filled(8, 8, &[(1, 3), (5, 3), (2, 3), (7, 3)]),
        Err(Error::Level(3))
    );
    assert_eq!(filled(8, 8, &[(1, 0), (5, 0), (2, 0)]), Err(Error::Level(0)));
}

#[test]
fn a_four_sided_texture_steps_between_the_two_sides() {
    let drawn = sampled(
        5,
        5,
        &[(0, 0, 10, 20), (0, 4, 10, 24), (4, 4, 14, 24), (4, 0, 14, 20)],
    );
    assert_eq!(drawn[0], [None; 5]);
    for (row, v) in drawn[1..].iter().zip([23, 22, 21, 20]) {
        assert_eq!(
            row,
            &[Some((10, v)), Some((11, v)), Some((12, v)), Some((13, v)), None]
        );
    }
}

#[test]
fn a_textured_triangle_leaves_its_top_row_out_and_starts_a_half_in() {
    let drawn = sampled(5, 5, &[(0, 0, 0, 0), (0, 4, 0, 4), (4, 4, 4, 4)]);
    assert_eq!(
        drawn,
        [
            [None; 5],
            [Some((0, 3)), Some((1, 3)), Some((2, 3)), None, None],
            [Some((0, 2)), Some((1, 2)), None, None, None],
            [Some((0, 1)), None, None, None, None],
            [None; 5],
        ]
    );
}

#[test]
fn a_run_past_the_surface_is_refused_before_anything_is_drawn() {
    let corners = vertices(&[(1, 0), (1, 3), (0, 0), (6, 1)]);
    let texels = [Texel::default(); 4];
    let page = page(|_, _| 1);
    let source = Source {
        page: &page,
        texels: &texels,
    };
    let mut surface = Surface::new(8, 4);
    let outline = Outline::new(&corners).unwrap();
    let whole = Bounds::Whole;
    assert!(matches!(
        textured(
            &mut surface,
            &outline,
            Sides::Four,
            whole,
            &source,
            |_, _, pixel, _| {
                *pixel = 1;
            }
        ),
        Err(Error::OffSurface { row: 2, .. })
    ));
    assert!(
        plain(&mut surface, &outline, Sides::Four, whole, |_, _, pixels| pixels
            .fill(1))
        .is_err()
    );
    assert_eq!(surface.pixels(), [0; 32]);
}

/// A run from the 16 bits `left` to the 16 bits `right` on row 5.
fn run(left: u16, right: u16) -> Run {
    Run { y: 5, left, right }
}

fn span(length: i32, skip: usize, columns: Range<usize>) -> Span {
    Span {
        y: 5,
        length,
        skip,
        columns,
    }
}

#[test]
fn a_whole_row_runs_from_its_left_column_to_one_short_of_its_right() {
    assert_eq!(Bounds::Whole.span(run(3, 9), 20), Some(span(6, 0, 3..9)));
    assert_eq!(Bounds::Whole.span(run(3, 3), 20), None);
    assert_eq!(Bounds::Whole.span(run(9, 3), 20), None);
    assert_eq!(
        Bounds::Whole.span(run(3, 65_535), 20),
        Some(span(65_532, 0, 3..65_535))
    );
    assert_eq!(Bounds::Whole.span(run(65_535, 3), 20), None);
}

#[test]
fn a_cut_row_keeps_the_columns_and_rows_of_the_rectangle_with_both_ends() {
    let bounds = cut(4, 5, 7, 5);
    assert_eq!(bounds.span(run(3, 9), 20), Some(span(6, 1, 4..8)));
    assert_eq!(bounds.span(run(5, 7), 20), Some(span(2, 0, 5..7)));
    assert_eq!(bounds.span(run(7, 12), 20), Some(span(5, 0, 7..8)));
    assert_eq!(bounds.span(run(0, 5), 20), Some(span(5, 4, 4..5)));
    assert_eq!(bounds.span(run(0, 4), 20), None);
    assert_eq!(bounds.span(run(8, 12), 20), None);
    assert_eq!(bounds.span(run(6, 6), 20), None);
    assert_eq!(bounds.span(run(7, 5), 20), None);
    assert_eq!(cut(4, 6, 7, 9).span(run(3, 9), 20), None);
    assert_eq!(cut(4, 0, 7, 4).span(run(3, 9), 20), None);
    assert_eq!(cut(4, 0, 7, 9).span(run(3, 9), 20), Some(span(6, 1, 4..8)));
    assert_eq!(cut(7, 5, 4, 5).span(run(3, 9), 20), None);
    assert_eq!(cut(4, 6, 7, 5).span(run(3, 9), 20), None);
}

#[test]
fn a_cut_row_reads_its_columns_as_signed_and_stays_on_the_surface() {
    let all = cut(i16::MIN, 0, i16::MAX, 9);
    let minus_3 = (-3_i16).cast_unsigned();
    assert_eq!(all.span(run(minus_3, 9), 20), Some(span(12, 3, 0..9)));
    assert_eq!(all.span(run(minus_3, 0), 20), None);
    assert_eq!(all.span(run(15, 40), 20), Some(span(25, 0, 15..20)));
    assert_eq!(all.span(run(20, 40), 20), None);
    assert_eq!(all.span(run(9, minus_3), 20), None);
    assert_eq!(
        all.span(run(i16::MIN.cast_unsigned(), 32_767), 20),
        Some(span(65_535, 32_768, 0..20))
    );
}

#[test]
fn a_cut_polygon_is_the_whole_one_inside_the_rectangle() {
    let diamond = [(4, 0), (1, 3), (4, 6), (7, 3)];
    assert_eq!(
        filled_within(cut(3, 2, 5, 4), 9, 7, &diamond).unwrap(),
        [
            ".........",
            ".........",
            "...###...",
            "...###...",
            "...###...",
            ".........",
            "........."
        ]
    );
    assert_eq!(
        filled_within(cut(0, 0, 8, 6), 9, 7, &diamond),
        filled(9, 7, &diamond)
    );
    let triangle = [(1, 0), (1, 3), (5, 3)];
    assert_eq!(
        filled_within(cut(2, 3, 9, 9), 8, 4, &triangle).unwrap(),
        ["..###...", "........", "........", "........"]
    );
    assert_eq!(
        filled_within(cut(0, 0, 1, 2), 8, 4, &triangle).unwrap(),
        ["........", ".#......", ".#......", "........"]
    );
}

#[test]
fn a_cut_polygon_that_leaves_the_surface_is_cut_at_its_edges() {
    let corners = [(1, 0), (1, 3), (0, 0), (6, 1)];
    assert_eq!(
        filled_within(cut(0, 0, 100, 100), 8, 4, &corners).unwrap(),
        ["........", ".#######", ".#####..", "........"]
    );
    let off_the_left = [(-3, 1), (-3, 3), (2, 3), (2, 1)];
    assert_eq!(
        filled_within(cut(-9, 0, 100, 100), 6, 4, &off_the_left).unwrap(),
        ["......", "##....", "##....", "......"]
    );
    let off_the_top_and_bottom = [(1, -2), (1, 9), (3, 9), (3, -2)];
    assert_eq!(
        filled_within(cut(0, -9, 100, 100), 6, 4, &off_the_top_and_bottom).unwrap(),
        [".##...", ".##...", ".##...", ".##..."]
    );
}

#[test]
fn a_cut_texture_takes_the_texels_of_the_whole_row() {
    let four = [(0, 0, 10, 20), (0, 8, 10, 90), (9, 8, 200, 90), (9, 0, 200, 20)];
    let three = [(0, 0, 0, 0), (0, 9, 0, 250), (9, 9, 130, 250)];
    for corners in [&four[..], &three[..]] {
        let whole = sampled(10, 10, corners);
        let within = sampled_within(cut(2, 3, 6, 8), 10, 10, corners);
        let mut kept = 0;
        for (y, (whole, within)) in whole.iter().zip(&within).enumerate() {
            for (x, (whole, within)) in whole.iter().zip(within).enumerate() {
                let inside = (2..=6).contains(&x) && (1..=6).contains(&y);
                assert_eq!(*within, whole.filter(|_| inside), "column {x} of row {y}");
                kept += usize::from(within.is_some());
            }
        }
        assert!(kept > 6, "{kept} pixels");
    }
}
