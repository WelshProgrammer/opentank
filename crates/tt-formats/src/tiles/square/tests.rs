use super::*;
use crate::tiles::VARIANT_BYTES;

/// A variant whose byte at `offset` is `offset + seed`, cut to a byte.
fn variant(seed: usize) -> Vec<u8> {
    (0..VARIANT_BYTES)
        .map(|offset| u8::try_from((offset + seed) % 256).unwrap())
        .collect()
}

#[test]
fn the_piece_shapes_fill_a_piece() {
    let bytes: Vec<usize> = (0..PIECE_SHAPES).map(shape_bytes).collect();
    assert_eq!(bytes, [216, 144, 72, 183, 150, 177, 111, 105, 138]);
    assert_eq!(bytes.iter().sum::<usize>(), PIECE_BYTES);
    assert_eq!(SHAPE_OFFSETS, [0, 216, 360, 432, 615, 765, 942, 1053, 1158]);
    let rows: Vec<usize> = UPPER_LEFT.iter().map(|rows| rows.len()).collect();
    assert_eq!(rows, [18, 12, 6, 18, 18, 15, 12, 9, 12]);
    for rows in UPPER_LEFT {
        assert!(rows.iter().all(|&(x, length)| length > 0 && x + length <= 24));
    }
}

fn four_variants() -> [Vec<u8>; 4] {
    [variant(0), variant(50), variant(100), variant(150)]
}

fn cut(variants: &[Vec<u8>; 4], shape: u8) -> Square<'_> {
    let borrowed = variants
        .each_ref()
        .map(|variant| <&Variant>::try_from(variant.as_slice()).unwrap());
    Square::cut(borrowed, SquareShape::try_from(shape).unwrap())
}

fn covered(square: &Square<'_>) -> usize {
    square.pixels().iter().flatten().count()
}

#[test]
fn no_two_pieces_of_any_shape_share_a_pixel() {
    let variants = four_variants();
    for shape in 0..47 {
        let square = cut(&variants, shape);
        let in_spans: usize = square.spans().iter().map(|span| span.pixels.len()).sum();
        assert_eq!(covered(&square), in_spans, "shape {shape}");
        assert_eq!(
            square.pixels().len(),
            SQUARE_WIDTH * square.height(),
            "shape {shape}"
        );
        let recipe = recipe_of(SquareShape::try_from(shape).unwrap());
        let expected: usize = recipe
            .pieces
            .iter()
            .map(|&(piece, _)| shape_bytes(usize::from(piece)))
            .sum();
        assert_eq!(in_spans, expected, "shape {shape}");
    }
    assert!(SquareShape::try_from(47).is_err());
}

#[test]
fn the_squares_cover_what_the_drawing_routines_cover() {
    let variants = four_variants();
    let flat = cut(&variants, 0);
    assert_eq!((covered(&flat), flat.height()), (576, 24));
    assert_eq!(covered(&cut(&variants, 1)), 288);
    assert_eq!(covered(&cut(&variants, 5)), 864);
    for shape in 0..9 {
        let plain = cut(&variants, shape);
        assert_eq!(cut(&variants, shape + 9), plain);
        assert_eq!(cut(&variants, shape + 18), plain);
    }

    let pixels = flat.pixels();
    let row = |y: usize| -> Vec<usize> {
        (0..SQUARE_WIDTH)
            .filter(|x| pixels[y * SQUARE_WIDTH + x].is_some())
            .collect()
    };
    assert_eq!(row(0), [23, 24]);
    assert_eq!(row(11), (1..47).collect::<Vec<_>>());
    assert_eq!(row(12), (1..47).collect::<Vec<_>>());
    assert_eq!(row(23), [23, 24]);
}

#[test]
fn each_piece_reads_its_own_part_of_its_own_variant() {
    let variants = four_variants();
    let square = cut(&variants, 3);
    let spans = square.spans();
    let rows = [18, 12, 18, 12];
    let shapes = [4, 8, 4, 8];
    let first_rows = [0, 0, 6, 12];
    let mut at = 0;
    for piece in 0..4 {
        let offset = piece * PIECE_BYTES + SHAPE_OFFSETS[shapes[piece]];
        let piece_spans = &spans[at..at + rows[piece]];
        at += rows[piece];
        assert_eq!(piece_spans[0].y, first_rows[piece], "piece {piece}");
        assert_eq!(
            piece_spans[rows[piece] - 1].y,
            first_rows[piece] + rows[piece] - 1
        );
        let stored: Vec<u8> = piece_spans.iter().flat_map(|span| span.pixels).copied().collect();
        assert_eq!(
            stored[..],
            variants[piece][offset..offset + stored.len()],
            "piece {piece}"
        );
        let left = piece == 0 || piece == 3;
        for span in piece_spans {
            let end = span.x + span.pixels.len();
            assert!(
                if left {
                    end <= 24
                } else {
                    span.x >= 24 && end <= 48
                },
                "piece {piece}"
            );
        }
    }
    assert_eq!(at, spans.len());

    assert_eq!((spans[0].x, spans[0].pixels.len()), (23, 1));
    assert_eq!((spans[18].x, spans[18].pixels.len()), (24, 2));
    let lower_right = &spans[30];
    assert_eq!(
        (lower_right.x, lower_right.y, lower_right.pixels.len()),
        (44, 6, 3)
    );
    let lower_left = &spans[48];
    assert_eq!((lower_left.x, lower_left.y, lower_left.pixels.len()), (22, 12, 2));
}
