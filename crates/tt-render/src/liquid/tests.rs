use std::num::NonZeroU8;

use tt_formats::level::{Bounds, GridPosition, Pool as PoolRecord, Water};
use tt_formats::testutil::trig_item;
use tt_formats::trig::TrigTable;
use tt_formats::waves::{WavePreset, WavePresets, still};
use tt_models::{Light, ListNumber, Matrix, Paint};

use super::*;

/// The view that puts point (4, 4) of a map 9 points a side in the middle of the picture.
const VIEW: ScreenPoint = ScreenPoint {
    x: 192 - 320,
    y: 282 - 240,
};

/// A view whose depth is a point's z, so the key of the middle of a square is its z.
fn scene() -> Scene {
    Scene {
        view: Matrix::new([[0; 4], [0; 4], [0, 0, Fixed::ONE.0, 0]]),
        light: Light::GAME,
        ambient: 0,
    }
}

/// A pool of `liquid` at level 2 over the squares from point (2, 3) to point (5, 6): a ring
/// of edge points round four cells.
fn pool(liquid: Liquid) -> PoolRecord {
    let block = || (2..6_u16).flat_map(|x| (3..7_u16).map(move |y| GridPosition { x, y }));
    let inside = |point: &GridPosition| (3..5).contains(&point.x) && (4..6).contains(&point.y);
    PoolRecord {
        link: -1,
        level: 2,
        beside: 0,
        bounds: Bounds {
            min_x: 2,
            max_x: 5,
            min_y: 3,
            max_y: 6,
        },
        liquid,
        edges: block().filter(|point| !inside(point)).collect(),
        cells: block().filter(inside).collect(),
    }
}

/// Presets whose heights at (x, z) are 1, 3, 1, 3 along z for an even x and −1, 1, −1, 1
/// for an odd one, on the triangle wave of the test sine table.
fn waves() -> WavePresets {
    let preset = WavePreset {
        x_angle: 0,
        z_angle: 90,
        x_speed: 0,
        z_speed: 0,
        x_period: NonZeroU8::new(2).unwrap(),
        z_period: NonZeroU8::new(4).unwrap(),
        x_amplitude: Fixed(4 * Fixed::ONE.0),
        z_amplitude: Fixed(2 * Fixed::ONE.0),
    };
    WavePresets::new([preset; WavePresets::COUNT])
}

fn liquids(pools: Vec<PoolRecord>, presets: &WavePresets) -> Liquids {
    let water = Water {
        piece_count: 0,
        systems: pools.into_iter().map(|pool| vec![pool]).collect(),
    };
    let trig = TrigTable::parse(&trig_item()).unwrap();
    Liquids::new(&water, 9, presets, &trig)
}

fn page(liquids: &[Liquid]) -> LiquidPage {
    let base = vec![7; 65_536];
    let items: Vec<Vec<u8>> = liquids
        .iter()
        .map(|liquid| vec![100 + liquid.raw(); 16_384])
        .collect();
    let strips: Vec<(Liquid, LiquidTexture<'_>)> = liquids
        .iter()
        .zip(&items)
        .map(|(liquid, item)| (*liquid, LiquidTexture::parse(item).unwrap()))
        .collect();
    LiquidPage::new(&TexturePage::parse(&base).unwrap(), &strips).unwrap()
}

fn placed(liquids: &Liquids, page: &LiquidPage, view: ScreenPoint) -> Vec<Polygon> {
    let scene = scene();
    let placing = Placing {
        scene: &scene,
        page,
        page_number: 31,
        side: 9,
        view,
        panel: false,
        grown: (0, 0),
    };
    let mut list = PolygonList::new(ListNumber::Under);
    let added = add(&mut list, &placing, liquids, &mut Noted::default());
    assert_eq!(added, list.polygons().len());
    list.polygons().to_vec()
}

fn corners(polygon: &Polygon) -> Vec<(i16, i16)> {
    polygon
        .vertices()
        .iter()
        .map(|vertex| (vertex.x, vertex.y))
        .collect()
}

fn texels(polygon: &Polygon) -> Vec<(u8, u8)> {
    let Paint::Texture { page, texels } = polygon.paint() else {
        panic!("a piece is textured");
    };
    assert_eq!(page, 31);
    texels[..polygon.vertices().len()]
        .iter()
        .map(|texel| (texel.u, texel.v))
        .collect()
}

#[test]
fn the_strips_are_stacked_in_the_order_given_over_the_base_page() {
    let page = page(&[Liquid::Lava, Liquid::Acid, Liquid::Quicksand]);
    let rows = Liquid::ALL.map(|liquid| page.strip_row(liquid));
    assert_eq!(rows, [Some(0), None, None, Some(64), None, None, Some(128)]);
    let pixels = page.page().0.pixels();
    let row = |row: usize| pixels[row * 256 + 255];
    assert_eq!(
        [
            row(0),
            row(63),
            row(64),
            row(127),
            row(128),
            row(191),
            row(192),
            row(255)
        ],
        [100, 100, 103, 103, 106, 106, 7, 7]
    );
    let five = [
        Liquid::Lava,
        Liquid::Water,
        Liquid::Mud,
        Liquid::Acid,
        Liquid::Slime,
    ];
    let item = vec![0; 16_384];
    let strips = five.map(|liquid| (liquid, LiquidTexture::parse(&item).unwrap()));
    let base = vec![7; 65_536];
    assert_eq!(
        LiquidPage::new(&TexturePage::parse(&base).unwrap(), &strips),
        Err(Error::Liquids(5))
    );
}

#[test]
fn a_piece_is_its_square_at_the_pools_level_with_the_texels_of_the_pools_frame() {
    let liquids = liquids(vec![pool(Liquid::Water)], &still());
    let polygons = placed(&liquids, &page(&[Liquid::Lava, Liquid::Water]), VIEW);
    assert_eq!(polygons.len(), 9);
    // The square (3, 4): its middle is pixel (296, 228) of the picture.
    let whole = &polygons[4];
    assert_eq!(corners(whole), [(344, 300), (368, 288), (344, 276), (320, 288)]);
    assert_eq!(
        texels(whole),
        [(80, 64), (95, 64), (95, 79), (80, 79)],
        "frame 2 of the second strip"
    );
    assert_eq!((whole.shade_row(), whole.flags().bits()), (24, 66));
    // The square (2, 3) is the triangle without its first corner: c2, c3, c1.
    let triangle = &polygons[0];
    assert_eq!(corners(triangle), [(344, 300), (320, 312), (368, 312)]);
    assert_eq!(texels(triangle), [(79, 95), (64, 95), (79, 80)]);
    let keys: Vec<i32> = polygons.iter().map(Polygon::key).collect();
    assert_eq!(keys, [3, 40, 77, 4, 41, 78, 5, 42, 79]);
}

#[test]
fn a_corner_off_the_edge_is_lifted_by_the_wave_and_the_frame_moves_the_texels() {
    let mut liquids = liquids(vec![pool(Liquid::Acid)], &waves());
    let page = page(&[Liquid::Acid]);
    let polygons = placed(&liquids, &page, VIEW);
    assert_eq!(
        corners(&polygons[4]),
        [(344, 299), (368, 289), (344, 279), (320, 289)]
    );
    assert_eq!(
        corners(&polygons[1]),
        [(368, 312), (392, 300), (368, 289), (344, 299)],
        "the two corners on the edge stay level"
    );
    assert_eq!(polygons[4].flags().bits(), 8_202);

    let trig = TrigTable::parse(&trig_item()).unwrap();
    for _ in 0..6 {
        liquids.step(&trig);
    }
    assert_eq!(liquids.pools()[0].frame(), 10);
    let polygons = placed(&liquids, &page, VIEW);
    assert_eq!(
        texels(&polygons[4]),
        [(80, 32), (95, 32), (95, 47), (80, 47)],
        "frame 10 is 320 texels along, cut to a byte, on the second row"
    );
}

#[test]
fn pools_are_taken_from_the_last_and_pieces_out_of_view_are_left_out() {
    let liquids = liquids(vec![pool(Liquid::Water), pool(Liquid::Mud)], &still());
    let page = page(&[Liquid::Water, Liquid::Mud]);
    let polygons = placed(&liquids, &page, VIEW);
    assert_eq!(polygons.len(), 18);
    assert_eq!(texels(&polygons[4])[0].1, 64, "the mud comes first");
    assert_eq!(texels(&polygons[13])[0].1, 0);

    // Square (3, 4) is at pixel (168, 264) of the map's plane, and its row lies 656 columns
    // from the left of this view: out. The squares to its left in rows 4 and 5 are in.
    let far_left = ScreenPoint { x: 168 - 656, y: 0 };
    let polygons = placed(&liquids, &page, far_left);
    let keys: Vec<i32> = polygons
        .iter()
        .take(polygons.len() / 2)
        .map(Polygon::key)
        .collect();
    assert_eq!(
        keys,
        [4, 5, 42],
        "the piece after one out of view takes a key of its own"
    );

    let away = ScreenPoint { x: 168 + 97, y: 0 };
    assert_eq!(placed(&liquids, &page, away), []);
}

#[test]
fn acid_lists_the_box_of_each_piece_and_the_uncovered_half_of_shapes_3_and_4() {
    let middle = (100, 200);
    let (x, r) = (148, 236);
    let boxes = [
        Shape::WithoutC1,
        Shape::WithoutC3,
        Shape::WithoutC2,
        Shape::WithoutC0,
        Shape::Whole,
    ]
    .map(|shape| acid_box(shape, middle));
    assert_eq!(
        boxes,
        [
            [x, r + 12, x - 24, r - 12],
            [x + 24, r + 12, x, r - 12],
            [x + 24, r + 12, x - 24, r],
            [x + 24, r, x - 24, r - 12],
            [x + 24, r + 12, x - 24, r - 12],
        ]
    );
}

#[test]
fn a_pool_is_in_view_by_its_reach_from_8_pixels_inside_the_picture() {
    let liquids = liquids(vec![pool(Liquid::Quicksand)], &waves());
    let page = page(&[Liquid::Quicksand]);
    let scene = scene();
    let pool = &liquids.pools()[0];
    let ((px, py), (rx, ry)) = (pool.pixel(), pool.reach());
    let shows = |dx: i32, dy: i32, panel: bool| {
        let view = ScreenPoint {
            x: i16::try_from(px - dx).unwrap(),
            y: i16::try_from(py - dy).unwrap(),
        };
        let placing = Placing {
            scene: &scene,
            page: &page,
            page_number: 31,
            side: 9,
            view,
            panel,
            grown: (0, 0),
        };
        placing.shows(pool)
    };
    assert!(rx > 0 && ry > 0);
    assert!(shows(8 - rx, 240, false) && !shows(7 - rx, 240, false));
    assert!(shows(168 - rx, 240, true) && !shows(167 - rx, 240, true));
    assert!(shows(320, 472 + ry, false) && !shows(320, 473 + ry, false));
    assert!(shows(632 + rx, 240, false) && !shows(633 + rx, 240, false));
}
