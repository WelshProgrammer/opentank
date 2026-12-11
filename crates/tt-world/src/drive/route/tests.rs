use super::*;

const SIZE: (u8, u8) = (12, 12);
const EXACT: Ring = Ring {
    nearest: 0,
    farthest: 0,
};

fn table(shut: &[Square]) -> StepTable {
    StepTable::new(SIZE, |square| shut.contains(&square), &[])
}

fn way(shut: &[Square], start: Square, target: Square, ring: Ring) -> Option<Way> {
    search(
        table(shut),
        (start, target),
        ring,
        |_| false,
        &mut Random::new(Random::LEVEL_SEED),
    )
}

fn points(shut: &[Square], start: Square, target: Square) -> Vec<Square> {
    way(shut, start, target, EXACT).map_or_else(Vec::new, |way| way.points)
}

#[test]
fn the_directions_turn_from_minus_z_through_plus_x() {
    let from = (5, 5);
    let to = [(5, 2), (9, 1), (6, 5), (6, 9), (5, 6), (0, 6), (4, 5), (4, 4)];
    assert_eq!(to.map(|to| direction(from, to)), [0, 1, 2, 3, 4, 5, 6, 7]);
    assert_eq!(direction(from, from), 0);
}

#[test]
fn over_open_ground_the_way_runs_straight_and_then_on_the_diagonal() {
    assert_eq!(
        points(&[], (3, 3), (7, 3)),
        [(3, 3), (4, 3), (5, 3), (6, 3), (7, 3)]
    );
    assert_eq!(points(&[], (3, 3), (6, 6)), [(3, 3), (4, 4), (5, 5), (6, 6)]);
    assert_eq!(points(&[], (8, 8), (6, 5)), [(8, 8), (8, 7), (7, 6), (6, 5)]);
    assert_eq!(points(&[], (4, 4), (4, 4)), [(4, 4)]);
}

#[test]
fn the_block_of_2_by_2_goes_round_what_is_shut() {
    let wall: Vec<Square> = (0..8).map(|z| (5, z)).collect();
    let found = points(&wall, (3, 3), (8, 3));
    assert_eq!(found.first(), Some(&(3, 3)));
    assert_eq!(found.last(), Some(&(8, 3)));
    let filled = table(&wall);
    for pair in found.windows(2) {
        let (across, along) = (pair[1].0.abs_diff(pair[0].0), pair[1].1.abs_diff(pair[0].1));
        assert!(across <= 1 && along <= 1 && across + along > 0, "{pair:?}");
        assert!(!filled.blocked(pair[1]), "{:?} is in the wall", pair[1]);
    }
    assert!(
        found.iter().any(|(_, z)| *z >= 9),
        "the block needs two squares past the wall"
    );
    assert_eq!(found.len(), 16);
}

#[test]
fn a_square_within_the_ring_ends_the_way_and_becomes_its_end() {
    let ring = Ring {
        nearest: 0,
        farthest: 4 * 65_536,
    };
    let found = way(&[], (2, 5), (9, 5), ring).unwrap();
    assert_eq!(found.end, (7, 5));
    assert_eq!(found.points.last(), Some(&(7, 5)));
    let band = Ring {
        nearest: 9 * 65_536,
        farthest: 9 * 65_536,
    };
    assert_eq!(way(&[], (8, 5), (9, 5), band).unwrap().end, (6, 5));
    assert!(band.holds((6, 5), (9, 5)) && !band.holds((7, 5), (9, 5)));
}

#[test]
fn a_target_walled_in_and_ends_that_both_fail_give_no_way() {
    let ring: Vec<Square> = (5..=9)
        .flat_map(|at| [(at, 5), (at, 9), (5, at), (9, at)])
        .collect();
    assert_eq!(way(&ring, (2, 2), (7, 7), EXACT), None);
    let everywhere = StepTable::new(SIZE, |_| true, &[]);
    let mut random = Random::new(Random::LEVEL_SEED);
    let found = search(everywhere, ((2, 2), (7, 7)), EXACT, |_| false, &mut random);
    assert_eq!(found, None);
}

#[test]
fn an_end_the_tank_cannot_stand_at_moves_to_the_next_square_where_it_can() {
    let shut = [(3, 2)];
    let filled = table(&shut);
    assert!(filled.blocked((3, 3)) && filled.blocked((4, 2)) && !filled.blocked((5, 3)));
    let found = way(&shut, (2, 6), (3, 3), EXACT).unwrap();
    assert_eq!(found.end, (3, 4), "z is tried before x");
    let found = way(&shut, (2, 6), (0, 0), EXACT).unwrap();
    assert_eq!(found.end, (1, 1), "a target's coordinates are raised to 1");
}

#[test]
fn the_tanks_own_block_and_the_target_square_are_opened() {
    let own = [(4, 4)];
    let filled = table(&own);
    assert!(
        [(4, 4), (4, 5), (5, 4), (5, 5)]
            .iter()
            .all(|square| filled.blocked(*square))
    );
    assert_eq!(points(&own, (4, 4), (7, 4)), [(4, 4), (5, 4), (6, 4), (7, 4)]);
    assert_eq!(
        points(&[(7, 4)], (4, 4), (7, 4)).last(),
        Some(&(7, 4)),
        "whatever it holds"
    );
    let also = StepTable::new(SIZE, |_| false, &[(6, 3)]);
    assert!(also.blocked((6, 4)) && also.blocked((7, 4)));
}

#[test]
fn moves_keep_two_squares_inside_the_map() {
    assert_eq!(points(&[], (3, 3), (1, 3)), [(3, 3), (2, 3), (1, 3)]);
    assert_eq!(way(&[], (3, 3), (0, 3), EXACT).map(|way| way.end), Some((1, 3)));
    assert_eq!(points(&[], (7, 3), (9, 3)), [(7, 3), (8, 3), (9, 3)]);
    assert_eq!(points(&[], (7, 3), (10, 3)).len(), 4);
    assert_eq!(way(&[], (7, 3), (11, 3), EXACT), None);
}

#[test]
fn a_record_asks_from_the_tanks_nearest_corner() {
    let mut route = Route::default();
    route.way.push((1, 1));
    route.ask(
        (3 * 65_536 + 32_768, 5 * 65_536 + 32_767),
        (9 * 65_536 + 65_535, 2 * 65_536),
        true,
    );
    assert_eq!((route.start, route.target), ((4, 5), (9, 2)));
    assert_eq!(route.flags, RouteFlags::ASKED | RouteFlags::FORGETS_SHUT);
    assert_eq!(route.way, []);
}

#[test]
fn one_search_runs_a_step_and_the_records_take_turns() {
    let mut routes = Routes::default();
    for number in [2, 5, 7].map(TankNumber::new) {
        routes.record_mut(number).unwrap().flags = RouteFlags::ASKED;
    }
    routes.record_mut(TankNumber::new(5)).unwrap().flags |= RouteFlags::KEPT_OUT;
    routes
        .record_mut(TankNumber::new(7))
        .unwrap()
        .also_shut
        .push((1, 1));
    let found = Way {
        points: vec![(1, 1), (2, 2)],
        start: (1, 1),
        end: (2, 2),
    };
    assert_eq!(routes.step(|_, _| Some(found.clone())), Some(TankNumber::new(2)));
    let first = routes.record(TankNumber::new(2)).unwrap();
    assert_eq!(first.flags, RouteFlags::ENDED | RouteFlags::FOUND);
    assert_eq!((first.way.as_slice(), first.target), (&found.points[..], (2, 2)));
    assert_eq!(
        routes.record(TankNumber::new(7)).unwrap().flags,
        RouteFlags::ASKED,
        "it waits its turn"
    );
    assert_eq!(routes.step(|_, _| None), Some(TankNumber::new(7)));
    assert_eq!(
        routes.record(TankNumber::new(7)).unwrap().flags,
        RouteFlags::ENDED
    );
    assert_eq!(
        routes.record(TankNumber::new(7)).unwrap().also_shut,
        [(1, 1)],
        "kept without bit 5"
    );
    assert_eq!(routes.step(|_, _| None), None);
    assert_eq!(
        routes.record(TankNumber::new(5)).unwrap().flags,
        RouteFlags::ASKED | RouteFlags::KEPT_OUT
    );
    routes.record_mut(TankNumber::new(1)).unwrap().flags = RouteFlags::ASKED;
    assert_eq!(
        routes.step(|number, _| (number == TankNumber::new(1)).then(|| found.clone())),
        Some(TankNumber::new(1))
    );
}

#[test]
fn the_squares_also_shut_are_a_ring_of_64_that_takes_copies() {
    let mut route = Route::default();
    for _ in 0..64 {
        route.shut_also((3, 4));
    }
    assert_eq!(route.also_shut.len(), 64, "copies are kept");
    route.shut_also((5, 6));
    assert_eq!(route.also_shut, [(5, 6)], "the count starts again from 0");
}

#[test]
fn the_way_back_steps_towards_minus_z_past_squares_the_spread_tests() {
    let mut table = StepTable::new((10, 10), |square| square == (4, 3), &[]);
    table.set((5, 4), 0);
    table.set((5, 5), 1);
    assert_eq!(table.neighbour((5, 5), 0, Walk::Spread), None, "(4, 3) is shut");
    assert_eq!(table.way_back((5, 4), (5, 5)), Some(vec![(5, 4), (5, 5)]));
    assert_eq!(
        table.neighbour((8, 5), 2, Walk::Spread),
        None,
        "x must be under 8"
    );
    assert_eq!(
        table.neighbour((8, 5), 2, Walk::Back),
        Some((9, 5)),
        "x must be under 9"
    );
}
