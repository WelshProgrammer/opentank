use std::num::NonZeroU8;

use tt_formats::level::{Bounds, GridPosition};
use tt_formats::testutil::trig_item;
use tt_formats::trig::TrigTable;
use tt_formats::{Fixed, Parse as _};

use super::*;

fn points(list: &[(u16, u16)]) -> Vec<GridPosition> {
    list.iter().map(|(x, y)| GridPosition { x: *x, y: *y }).collect()
}

/// A pool of `liquid` at `level` with these edge and cell points and the box around them.
fn pool(liquid: Liquid, level: u8, edges: &[(u16, u16)], cells: &[(u16, u16)]) -> PoolRecord {
    let all = || edges.iter().chain(cells);
    let byte = |value: u16| u8::try_from(value).unwrap();
    PoolRecord {
        link: -1,
        level,
        beside: 0,
        bounds: Bounds {
            min_x: byte(all().map(|point| point.0).min().unwrap()),
            max_x: byte(all().map(|point| point.0).max().unwrap()),
            min_y: byte(all().map(|point| point.1).min().unwrap()),
            max_y: byte(all().map(|point| point.1).max().unwrap()),
        },
        liquid,
        edges: points(edges),
        cells: points(cells),
    }
}

/// The ring of points round a block of 4 by 4 whose first point is (`x`, `z`).
fn ring(x: u16, z: u16) -> Vec<(u16, u16)> {
    (0..4)
        .flat_map(|across| (0..4).map(move |along| (across, along)))
        .filter(|(across, along)| [0, 3].contains(across) || [0, 3].contains(along))
        .map(|(across, along)| (x + across, z + along))
        .collect()
}

/// The four points inside [`ring`].
fn middle(x: u16, z: u16) -> Vec<(u16, u16)> {
    vec![(x + 1, z + 1), (x + 2, z + 1), (x + 1, z + 2), (x + 2, z + 2)]
}

fn preset(angles: (i16, i16), periods: (u8, u8), amplitudes: (i32, i32)) -> WavePreset {
    WavePreset {
        x_angle: angles.0,
        z_angle: angles.1,
        x_speed: 15,
        z_speed: -20,
        x_period: NonZeroU8::new(periods.0).unwrap(),
        z_period: NonZeroU8::new(periods.1).unwrap(),
        x_amplitude: Fixed(amplitudes.0),
        z_amplitude: Fixed(amplitudes.1),
    }
}

fn presets() -> WavePresets {
    WavePresets::new([preset((0, 90), (2, 4), (4 * 65_536, 2 * 65_536)); WavePresets::COUNT])
}

fn trig() -> TrigTable {
    TrigTable::parse(&trig_item()).unwrap()
}

fn water(systems: Vec<Vec<PoolRecord>>) -> Water {
    Water {
        piece_count: 0,
        systems,
    }
}

fn shapes(pieces: &[Piece]) -> Vec<(u8, u8, u8, bool)> {
    pieces
        .iter()
        .map(|piece| (piece.x(), piece.z(), piece.shape().raw(), piece.starts_run()))
        .collect()
}

#[test]
fn a_ring_with_its_middle_gives_a_piece_for_each_square_and_triangles_at_the_corners() {
    let record = pool(Liquid::Water, 5, &ring(2, 3), &middle(2, 3));
    let pieces = pieces::of(&record);
    assert_eq!(
        shapes(&pieces),
        [
            (2, 3, 4, true),
            (3, 3, 5, false),
            (4, 3, 1, false),
            (2, 4, 5, true),
            (3, 4, 5, false),
            (4, 4, 5, false),
            (2, 5, 2, true),
            (3, 5, 5, false),
            (4, 5, 3, false),
        ]
    );
    let on_edge = |piece: &Piece| Corner::ALL.map(|corner| piece.is_on_edge(corner));
    assert_eq!(on_edge(&pieces[0]), [false, true, false, true], "c0 is left out");
    assert_eq!(on_edge(&pieces[1]), [true, true, false, false]);
    assert_eq!(on_edge(&pieces[4]), [false; 4]);
    assert_eq!(on_edge(&pieces[8]), [false, true, false, true]);
}

#[test]
fn one_corner_on_the_edge_gives_two_triangles_and_the_second_starts_a_run() {
    let record = pool(
        Liquid::Mud,
        1,
        &[(0, 0)],
        &[(1, 0), (1, 1), (0, 1), (2, 0), (2, 1)],
    );
    assert_eq!(
        shapes(&pieces::of(&record)),
        [(0, 0, 3, true), (0, 0, 4, true), (1, 0, 5, false)]
    );
}

#[test]
fn three_corners_give_their_triangle_unless_all_three_are_on_the_edge() {
    let cells = pool(Liquid::Mud, 1, &[(5, 5)], &[(6, 5), (6, 6)]);
    assert_eq!(shapes(&pieces::of(&cells)), [(5, 5, 2, true)]);
    let edges = pool(Liquid::Mud, 1, &[(5, 5), (6, 5), (6, 6)], &[]);
    assert_eq!(pieces::of(&edges), []);
    let all_four = pool(Liquid::Mud, 1, &[(5, 5), (6, 5), (6, 6), (5, 6)], &[]);
    assert_eq!(pieces::of(&all_four), []);
    let two = pool(Liquid::Mud, 1, &[(5, 5)], &[(6, 5)]);
    assert_eq!(pieces::of(&two), []);
    let gap = pool(
        Liquid::Mud,
        1,
        &[],
        &[(0, 0), (1, 0), (1, 1), (3, 0), (4, 0), (4, 1), (3, 1)],
    );
    assert_eq!(
        shapes(&pieces::of(&gap)),
        [(0, 0, 2, true), (3, 0, 5, true)],
        "the square between them has two corners"
    );
}

#[test]
fn a_pool_has_the_pixel_and_reach_of_its_box_and_only_first_pools_are_kept() {
    let first = pool(Liquid::Water, 5, &ring(0, 0), &middle(0, 0));
    let inner = pool(Liquid::Water, 4, &[(1, 1)], &[(2, 1), (2, 2)]);
    let other = pool(Liquid::Acid, 2, &ring(4, 4), &[]);
    let liquids = Liquids::new(
        &water(vec![vec![first, inner], vec![], vec![other]]),
        8,
        &presets(),
        &trig(),
    );
    let [pool, acid] = liquids.pools() else {
        panic!("two pools");
    };
    assert_eq!(pool.pixel(), (168, 192));
    assert_eq!(pool.reach(), (72, 36));
    assert_eq!(
        (pool.level(), pool.liquid(), pool.shade_row()),
        (5, Liquid::Water, 24)
    );
    assert_eq!(pool.pieces().len(), 9);
    assert_eq!(acid.pieces().len(), 0);
    assert_eq!(acid.pixel(), (168, 6 * 22 + 186 - 12));

    let wet = |x, z| liquids.at(x, z).map(|wet| (wet.system, wet.level, wet.on_edge));
    assert_eq!(wet(0, 0), Some((0, 5, true)));
    assert_eq!(wet(1, 2), Some((0, 5, false)));
    assert_eq!(wet(4, 4), Some((1, 2, true)));
    assert_eq!(wet(5, 5), None);
    assert_eq!(wet(8, 0), None);
    assert_eq!(liquids.at(7, 4).map(|wet| wet.liquid), Some(Liquid::Acid));
}

#[test]
fn waves_die_away_a_stage_at_a_time_and_the_frames_go_round_twelve() {
    let record = pool(Liquid::Water, 5, &ring(0, 0), &middle(0, 0));
    let mut liquids = Liquids::new(&water(vec![vec![record]]), 8, &presets(), &trig());
    let animation = |liquids: &Liquids| {
        let pool = &liquids.pools()[0];
        (pool.frame(), pool.stage(), pool.preset())
    };
    assert_eq!(animation(&liquids), (2, 8, 11));
    let mut frames = Vec::new();
    let mut stages = Vec::new();
    for step in 1..=170 {
        liquids.step(&trig());
        let (frame, stage, preset) = animation(&liquids);
        assert_eq!(stage, preset, "step {step}");
        frames.push(frame);
        if stages.last().is_none_or(|(_, last)| *last != stage) {
            stages.push((step, stage));
        }
    }
    assert_eq!(frames[..13], [3, 4, 5, 6, 7, 10, 11, 12, 13, 14, 15, 2, 3]);
    assert_eq!(
        stages,
        [
            (1, 7),
            (22, 6),
            (43, 5),
            (64, 4),
            (85, 3),
            (106, 2),
            (127, 1),
            (148, 0)
        ]
    );
    let [first, ..] = liquids.presets();
    assert_eq!((first.x_angle, first.z_angle), (170 * 15, 90 - 170 * 20));
    assert_eq!(liquids.heights(0), Some(&WaveTable::new(first, &trig())));
    assert_eq!(liquids.heights(12), None);
}

#[test]
fn a_stage_lasts_as_long_as_its_liquid_says() {
    let steps = Liquid::ALL.map(Pool::stage_steps);
    assert_eq!(steps, [100, 20, 80, 100, 80, 100, 100]);
    let record = pool(Liquid::Slime, 5, &ring(0, 0), &middle(0, 0));
    let mut liquids = Liquids::new(&water(vec![vec![record]]), 8, &presets(), &trig());
    for _ in 0..81 {
        liquids.step(&trig());
    }
    assert_eq!(liquids.pools()[0].stage(), 7);
    liquids.step(&trig());
    assert_eq!(liquids.pools()[0].stage(), 6);
}

#[test]
fn quicksand_goes_to_frame_2_and_lies_flat() {
    let record = pool(Liquid::Quicksand, 5, &ring(0, 0), &middle(0, 0));
    let mut liquids = Liquids::new(&water(vec![vec![record]]), 8, &presets(), &trig());
    let pool = &liquids.pools()[0];
    assert_eq!((pool.frame(), pool.stage(), pool.preset()), (15, 0, 0));
    for _ in 0..300 {
        liquids.step(&trig());
        let pool = &liquids.pools()[0];
        assert_eq!((pool.frame(), pool.stage(), pool.preset()), (2, 0, 0));
    }
}

#[test]
fn a_stage_of_quicksand_has_a_preset_and_a_frame_rate_of_its_own() {
    let record = pool(Liquid::Quicksand, 5, &ring(0, 0), &middle(0, 0));
    let mut pool = Pool::new(&record, 8);
    pool.stage = 8;
    let mut seen = Vec::new();
    for _ in 0..8 {
        pool.stage_wait = 0;
        pool.frame_wait = 0;
        pool.frame = 5;
        pool.step();
        seen.push((
            pool.stage,
            pool.preset,
            pool.frame_rate,
            pool.frame,
            pool.frame_wait,
        ));
    }
    assert_eq!(
        seen,
        [
            (7, 9, 1, 6, 1),
            (6, 8, 2, 6, 2),
            (5, 7, 3, 6, 3),
            (4, 6, 5, 6, 5),
            (3, 5, 10, 6, 10),
            (2, 4, 15, 6, 15),
            (1, 3, 20, 6, 20),
            (0, 0, 255, 2, 255),
        ]
    );
    pool.step();
    assert_eq!(
        (pool.frame, pool.frame_wait),
        (2, 255),
        "a wait of 255 stops the frames"
    );
    pool.frame_wait = 2;
    pool.step();
    pool.step();
    assert_eq!((pool.frame, pool.frame_wait), (2, 0));
    pool.step();
    assert_eq!((pool.frame, pool.frame_wait), (3, 255));
}

#[test]
fn a_wave_table_adds_the_two_waves_and_halves_the_sum() {
    let trig = TrigTable::parse(&trig_item()).unwrap();
    let table = WaveTable::new(&preset((0, 90), (2, 4), (4 * 65_536, 2 * 65_536)), &trig);
    let rows: Vec<Vec<i32>> = (0..2).map(|x| (0..4).map(|z| table.at(x, z)).collect()).collect();
    assert_eq!(rows, [[1, 3, 1, 3], [-1, 1, -1, 1]]);
    assert_eq!(table.at(2, 4), 1, "the table repeats at its periods");
    assert_eq!(table.at(7, 9), 1);

    let flat = WaveTable::new(&preset((77, -30), (1, 1), (0, 0)), &trig);
    assert_eq!(flat.at(5, 5), 0);
}

#[test]
fn a_waves_height_takes_the_sine_tables_entry_for_its_degrees() {
    let trig = TrigTable::parse(&trig_item()).unwrap();
    let height = |degrees, amplitude| waves_height(&trig, degrees, amplitude);
    assert_eq!(height(90, 4 * 65_536), 4);
    assert_eq!(height(90, 163_840), 2, "2.5 rows, rounded towards 0");
    assert_eq!(height(270, 163_840), -2);
    assert_eq!(height(450, 4 * 65_536), 4, "the entry is kept to 12 bits");
    assert_eq!(height(-90, 4 * 65_536), -3, "entry 3,071: one less than −1,024");
    assert_eq!(height(45, 4 * 65_536), 2);
    assert_eq!(
        height(1, 64 * 65_536),
        0,
        "entry 11 of 4,096: 704 of 65,536, times 64"
    );
    assert_eq!(height(2, 64 * 65_536), 1, "entry 22");
}

fn waves_height(trig: &TrigTable, degrees: i32, amplitude: i32) -> i32 {
    waves::height(trig, degrees, Fixed(amplitude))
}

#[test]
fn stirring_raises_the_stage_to_8_at_most_and_starts_its_waits() {
    let quicksand = pool(Liquid::Quicksand, 5, &ring(0, 0), &middle(0, 0));
    let water_pool = pool(Liquid::Water, 5, &ring(4, 4), &middle(4, 4));
    let mut liquids = Liquids::new(
        &water(vec![vec![quicksand], vec![water_pool]]),
        8,
        &presets(),
        &trig(),
    );
    liquids.raise(1, 1, 3);
    let pool = &liquids.pools()[0];
    assert_eq!(
        (
            pool.stage,
            pool.preset,
            pool.frame_rate,
            pool.frame_wait,
            pool.stage_wait
        ),
        (3, 5, 10, 10, 100),
        "stage 3 of quicksand: preset 5, a new frame every 10"
    );
    liquids.raise(1, 1, 7);
    assert_eq!(liquids.pools()[0].stage, 8);
    liquids.pools[1].stage = 0;
    liquids.raise(5, 5, 1);
    let pool = &liquids.pools()[1];
    assert_eq!(
        (pool.stage, pool.preset, pool.frame_rate, pool.stage_wait),
        (1, 1, 0, 20)
    );
    let before = liquids.pools().to_vec();
    liquids.raise(7, 0, 3);
    assert_eq!(liquids.pools().to_vec(), before, "a dry point stirs nothing");
}

#[test]
fn a_player_is_shut_out_of_a_system_once() {
    let quicksand = pool(Liquid::Quicksand, 5, &ring(0, 0), &middle(0, 0));
    let mut liquids = Liquids::new(&water(vec![vec![quicksand]]), 8, &presets(), &trig());
    assert!(liquids.shut(0, Player::new(1)));
    assert!(!liquids.shut(0, Player::new(1)), "the bit was set");
    assert!(liquids.shut(0, Player::new(3)));
    assert_eq!(liquids.pools()[0].shut_out(), 0b1010);
    assert!(
        liquids.shut(0, Player::new(4)),
        "past the low four bits nothing is set, so it runs again"
    );
    assert!(!liquids.shut(1, Player::new(0)), "no such system");
}
