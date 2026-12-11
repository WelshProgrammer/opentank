use tt_formats::Parse as _;
use tt_formats::testutil::trig_item_with;

use super::*;

const ONE: i32 = 65_536;

/// Test tables whose arcsine entry is 8 × its index.
fn trig() -> TrigTable {
    TrigTable::parse(&trig_item_with(|entry| entry * 8, |_| 0)).unwrap()
}

struct Tank {
    driver: Driver,
    held: Held,
    route: Route,
    position: (i32, i32),
    trig: TrigTable,
}

impl Tank {
    fn at(x: i32, z: i32) -> Self {
        Self {
            driver: Driver::default(),
            held: Held::default(),
            route: Route::default(),
            position: (x * ONE, z * ONE),
            trig: trig(),
        }
    }

    fn step_with(&mut self, can_go_on: impl Fn(&Held, Square, Square) -> Result<(), Vec<Square>>) {
        let mut ground = Ground {
            held: &mut self.held,
            route: &mut self.route,
            tank: TankNumber::new(4),
            position: self.position,
            full_speed: 20_000,
            trig: &self.trig,
        };
        self.driver.step(&mut ground, can_go_on);
    }

    fn step(&mut self) {
        self.step_with(|_, _, _| Ok(()));
    }

    /// Ends the search the record asks for with `way`.
    fn find(&mut self, way: &[Square]) {
        assert!(self.route.flags.contains(RouteFlags::ASKED));
        self.route.way = way.to_vec();
        self.route.flags = RouteFlags::ENDED | RouteFlags::FOUND;
    }
}

#[test]
fn a_heading_is_0_along_plus_z_and_a_quarter_turn_along_plus_x() {
    let trig = trig();
    let side = 8 * 63;
    assert_eq!(arcsine_heading(1_000, 0, 1_000, &trig), 0);
    assert_eq!(arcsine_heading(1_000, 500, 1_000, &trig), side);
    assert_eq!(arcsine_heading(0, 1_000, 1_000, &trig), 2_048 - 8 * 127);
    assert_eq!(arcsine_heading(-1_000, 500, 1_000, &trig), 2_048 - side);
    assert_eq!(arcsine_heading(-1_000, 0, 1_000, &trig), 2_048);
    assert_eq!(arcsine_heading(-1_000, -500, 1_000, &trig), 2_048 + side);
    assert_eq!(arcsine_heading(1_000, -500, 1_000, &trig), 4_096 - side);
    assert_eq!(arcsine_heading(0, -1_000, 1_000, &trig), 4_096 - 8 * 127);
    assert_eq!(distance(3 * ONE, -4 * ONE), 5 * ONE);
}

#[test]
fn a_move_order_asks_for_a_route_to_the_places_square() {
    let mut tank = Tank::at(3, 3);
    tank.driver.order_move(MoveTo {
        place: (6 * ONE + 9, 3 * ONE + 40_000),
        target: None,
        distance: 512,
    });
    tank.step();
    assert!(
        tank.driver
            .flags
            .contains(DriveFlags::MOVING | DriveFlags::DRIVING | DriveFlags::UNUSED_8)
    );
    assert!(
        !tank
            .driver
            .flags
            .intersects(DriveFlags::MOVE_ASKED | DriveFlags::DRIVE_ASKED)
    );
    assert_eq!((tank.route.start, tank.route.target), ((3, 3), (6, 3)));
    assert_eq!(tank.route.place, (6 * ONE, 3 * ONE));
    assert_eq!(tank.route.ring.farthest, 0);
    tank.route.flags = RouteFlags::OWED;
    tank.step();
    assert_eq!(
        tank.route.flags,
        RouteFlags::OWED,
        "it waits while a search is owed"
    );
}

#[test]
fn a_tank_makes_for_each_way_point_in_turn_holding_its_block_and_then_arrives() {
    let mut tank = Tank::at(3, 3);
    tank.driver.order_move(MoveTo {
        place: (5 * ONE, 3 * ONE),
        target: None,
        distance: 0,
    });
    tank.step();
    tank.find(&[(3, 3), (4, 3), (5, 3)]);
    tank.step();
    assert_eq!(tank.driver.way_point(), Some(1));
    assert_eq!(tank.driver.making_for(), (4, 3));
    assert!(tank.driver.flags.contains(DriveFlags::MAKING_FOR));
    assert!(
        !tank
            .driver
            .flags
            .intersects(DriveFlags::MAKE_FOR | DriveFlags::HALTED)
    );
    assert_eq!(
        [(3, 2), (4, 2), (3, 3), (4, 3)].map(|square| tank.held.holder(square)),
        [Some(TankNumber::new(4)); 4]
    );
    assert_eq!(
        (tank.driver.heading(), tank.driver.speed()),
        (2_048 - 8 * 127, 20_000)
    );

    tank.position = (4 * ONE - 40_000, 3 * ONE);
    tank.step();
    assert_eq!(tank.driver.speed(), 20_000);
    tank.position = (4 * ONE - 30_000, 3 * ONE + 10_000);
    tank.step();
    assert!(tank.driver.flags.contains(DriveFlags::UNUSED_8));
    assert!(!tank.driver.flags.contains(DriveFlags::MAKING_FOR));
    assert_eq!(tank.held.holder((4, 3)), None);

    tank.step();
    assert_eq!(
        (tank.driver.way_point(), tank.driver.making_for()),
        (Some(2), (5, 3))
    );
    tank.position = (5 * ONE, 3 * ONE);
    tank.step();
    tank.step();
    assert!(
        tank.driver
            .flags
            .contains(DriveFlags::ARRIVED | DriveFlags::HALTED | DriveFlags::MOVING)
    );
    assert!(!tank.driver.flags.contains(DriveFlags::DRIVING));
    assert_eq!(tank.route.flags, RouteFlags::empty());
    tank.step();
    assert_eq!(
        tank.driver.flags & (DriveFlags::MOVING | DriveFlags::ARRIVED | DriveFlags::DRIVING),
        DriveFlags::empty()
    );
    assert_eq!(tank.held.claim_of(TankNumber::new(4)), None);
}

#[test]
fn a_search_that_finds_no_way_ends_the_drive_with_bit_11() {
    let mut tank = Tank::at(3, 3);
    tank.driver.ask_drive((9, 9));
    tank.step();
    tank.route.flags = RouteFlags::ENDED;
    tank.step();
    assert!(tank.driver.flags.contains(DriveFlags::NO_WAY));
    assert!(
        !tank
            .driver
            .flags
            .intersects(DriveFlags::DRIVING | DriveFlags::ARRIVED)
    );
}

#[test]
fn a_tank_held_up_asks_for_a_new_route_round_the_squares_that_refused_it() {
    let mut tank = Tank::at(3, 3);
    tank.driver.ask_drive((6, 3));
    tank.step();
    tank.find(&[(3, 3), (4, 3), (5, 3), (6, 3)]);
    tank.step_with(|_, _, _| Err(vec![(4, 2), (4, 3)]));
    assert_eq!(tank.route.also_shut, [(4, 2), (4, 3)]);
    assert!(tank.driver.flags.contains(DriveFlags::DRIVE_ASKED));
    assert!(
        !tank
            .driver
            .flags
            .intersects(DriveFlags::DRIVING | DriveFlags::NO_WAY | DriveFlags::ARRIVED)
    );
    tank.step();
    assert_eq!(
        tank.route.flags,
        RouteFlags::ASKED,
        "without bit 5 the squares stay shut"
    );
    assert_eq!(tank.route.target, (6, 3));
}

#[test]
fn a_tank_held_up_before_the_last_way_point_gives_up() {
    let mut tank = Tank::at(3, 3);
    tank.driver.ask_drive((4, 3));
    tank.step();
    tank.find(&[(3, 3), (4, 3)]);
    tank.step_with(|_, _, _| Err(Vec::new()));
    assert!(tank.driver.flags.contains(DriveFlags::NO_WAY));
}

#[test]
fn a_move_order_settles_for_a_ring_that_widens_by_362_a_step() {
    let mut tank = Tank::at(3, 3);
    tank.driver.order_move(MoveTo {
        place: (5 * ONE, 3 * ONE),
        target: None,
        distance: 600,
    });
    tank.step();
    tank.find(&[(3, 3), (4, 3), (5, 3), (6, 3)]);
    tank.route.place = (5 * ONE, 3 * ONE);
    tank.step_with(|_, _, _| Err(Vec::new()));
    assert!(
        tank.driver.flags.contains(DriveFlags::DRIVE_ASKED),
        "two map points off is past 600"
    );
    let mut near = Tank::at(3, 3);
    near.position = (5 * ONE - 500 * 256, 3 * ONE);
    near.driver.order_move(MoveTo {
        place: (5 * ONE, 3 * ONE),
        target: None,
        distance: 600,
    });
    near.step();
    near.find(&[(4, 3), (5, 3), (6, 3), (7, 3)]);
    near.step_with(|_, _, _| Err(Vec::new()));
    assert!(
        near.driver.flags.contains(DriveFlags::DRIVE_ASKED),
        "362 is short of 500"
    );
    near.step();
    near.find(&[(4, 3), (5, 3), (6, 3), (7, 3)]);
    assert_eq!(near.route.ring.farthest, 362 * 362);
    near.step_with(|_, _, _| Err(Vec::new()));
    assert!(near.driver.flags.contains(DriveFlags::ARRIVED), "600 covers it");
}
