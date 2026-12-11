use tt_formats::Parse as _;
use tt_formats::testutil::trig_item_with;

use super::*;

/// The velocity and thrust of a step of `mover`, without the speed it found.
fn moved(mover: Mover, tank: Moving, trig: &TrigTable) -> ([i32; 3], i32) {
    let (velocity, thrust, _) = mover.step_from(tank, trig);
    (velocity, thrust)
}

/// Test tables whose sine rises by 64 an angle and whose arccosine falls by 8 an entry to 0
/// at the last.
fn trig() -> TrigTable {
    let last = u16::try_from(TrigTable::INVERSE_SCALE).unwrap();
    TrigTable::parse(&trig_item_with(|_| 0, |entry| (last - entry) * 8)).unwrap()
}

fn level(wanted: i32) -> Moving {
    Moving {
        velocity: [0; 3],
        forward: [0, 0, Fixed::ONE.0],
        weight: Fixed::ONE.0,
        footing: Footing::default(),
        stopped: false,
        thrust: 0,
        wanted,
        limit: i32::MAX,
    }
}

#[test]
fn an_angle_runs_from_0_for_the_same_way_to_2_048_for_the_other() {
    let trig = trig();
    let along = [0, 0, Fixed::ONE.0];
    assert_eq!(angle_between(along, [0, 0, 3 * Fixed::ONE.0], &trig), 0);
    assert_eq!(angle_between(along, [Fixed::ONE.0, 0, 0], &trig), 8 * 127);
    assert_eq!(angle_between(along, [0, 0, -Fixed::ONE.0], &trig), 2_048);
    assert_eq!(
        angle_between(along, [Fixed::ONE.0, 0, Fixed::ONE.0], &trig),
        8 * (127 - 89)
    );
    assert_eq!(angle_between(along, [0; 3], &trig), NO_ANGLE);
    assert_eq!(
        angle_between([100, 0, 0], [100, 0, 0], &trig),
        NO_ANGLE,
        "too short to measure"
    );
}

#[test]
fn a_turn_is_30_degrees_a_step_the_short_way_round() {
    assert_eq!(turned(1_024, 0), 341);
    assert_eq!(turned(3_072, 0), 3_754);
    assert_eq!(turned(0, 3_754), 3_754 + 341);
    assert_eq!(turned(100, 100), 100);
    assert_eq!(turned(114, 0), 113, "10 degrees is 113");
    assert_eq!(turned(0, 114), 114 + 4_096 - 113 - 1);
    assert_eq!(turned(2_048, 0), 341, "half a turn goes up");
}

#[test]
fn the_limit_is_what_a_20_degree_slope_pulls_and_none_without_the_power() {
    let trig = trig();
    let pull = float_term(GRAVITY, 227 * 64);
    assert_eq!(pull, -1_816);
    assert_eq!(limit(2, 2, Fixed::ONE.0, &trig), float_term(pull, pull) / 2);
    assert_eq!(
        limit(2, 2, 4 * Fixed::ONE.0, &trig),
        float_term(float_term(pull, pull), 4 * Fixed::ONE.0) / 2
    );
    assert_eq!(limit(1, 2, Fixed::ONE.0, &trig), 0);
}

#[test]
fn a_speed_is_the_wheels_times_the_band_times_the_root_of_power_over_load() {
    let build = Build {
        wheel_speed: 2 * Fixed::ONE.0,
        wheel_factor: Fixed::ONE.0,
        band_multiplier: Fixed::ONE.0 / 2,
        engine_weight: 2 * Fixed::ONE.0,
        weapons: 0,
        power: 8,
    };
    assert_eq!(
        speed(Throttle::Full.raw(), build),
        2 * Fixed::ONE.0,
        "the root of 16 over 4, on half a band"
    );
    assert_eq!(speed(Throttle::Half.raw(), build), Fixed::ONE.0);
    assert_eq!(speed(Throttle::Stop.raw(), build), 0);
    assert_eq!(speed(6, build), 0);
    let armed = Build { weapons: 12, ..build };
    assert_eq!(speed(5, armed), Fixed::ONE.0);
    assert_eq!(
        speed(
            5,
            Build {
                band_multiplier: 0,
                ..build
            }
        ),
        0
    );
    assert_eq!(
        [0, 4, 5, 11, 12, 13, 14].map(engine_weight),
        [
            Some(57_344),
            Some(99_322),
            Some(114_688),
            Some(114_688),
            Some(88_997),
            Some(88_997),
            None
        ]
    );
}

#[test]
fn a_tank_with_thrust_to_spare_reaches_the_speed_it_wants_in_one_step() {
    let trig = trig();
    let (velocity, thrust) = moved(Mover::Usual, level(Fixed::ONE.0 / 4), &trig);
    assert_eq!(velocity, [0, 0, Fixed::ONE.0 / 4]);
    assert_eq!(thrust, Fixed::ONE.0 / 32);
    let going = Moving {
        velocity,
        thrust,
        ..level(Fixed::ONE.0 / 4)
    };
    let (twice, kept) = moved(Mover::Usual, going, &trig);
    assert_eq!(
        (twice, kept),
        ([0, 0, Fixed::ONE.0 / 2], thrust),
        "nothing short leaves the thrust as it was"
    );
    let slowing = Moving { wanted: 0, ..going };
    let (velocity, thrust) = moved(Mover::Usual, slowing, &trig);
    assert_eq!((velocity, thrust), ([0; 3], -Fixed::ONE.0 / 32));
}

#[test]
fn the_limit_holds_the_gain_and_a_stopped_tank_stands_still() {
    let trig = trig();
    let held = Moving {
        limit: 2 * Fixed::ONE.0,
        ..level(4 * Fixed::ONE.0)
    };
    let (velocity, thrust) = moved(Mover::Usual, held, &trig);
    assert_eq!(
        (velocity, thrust),
        ([0, 0, 2 * Fixed::ONE.0], 2 * Fixed::ONE.0),
        "the root of 2 over a half"
    );
    let stopped = Moving {
        velocity,
        thrust,
        stopped: true,
        ..held
    };
    assert_eq!(moved(Mover::Usual, stopped, &trig), ([0; 3], 0));
}

#[test]
fn a_tank_off_the_ground_falls_and_gains_nothing_on_the_usual_mover() {
    let trig = trig();
    let aloft = Moving {
        velocity: [0, -100, Fixed::ONE.0],
        footing: Footing {
            aloft: true,
            drag: None,
        },
        ..level(2 * Fixed::ONE.0)
    };
    let (velocity, thrust) = moved(Mover::Usual, aloft, &trig);
    let dragged = float_term_by_single(Fixed::ONE.0, Fixed::ONE.0 - AIR_DRAG);
    assert_eq!(
        velocity[1],
        float_term_by_single(-100, Fixed::ONE.0 - AIR_DRAG) + GRAVITY
    );
    assert_eq!(
        velocity[2],
        float_term_by_single(Fixed::ONE.0, length_2d(0, dragged)),
        "no gain"
    );
    assert!(thrust > 0);
    let skimming = Moving {
        footing: Footing {
            aloft: true,
            drag: Some(0),
        },
        ..aloft
    };
    assert_eq!(moved(Mover::Usual, skimming, &trig).0[2], Fixed::ONE.0);
    assert_eq!(moved(Mover::Amphibious, skimming, &trig).0[2], 2 * Fixed::ONE.0);
}

#[test]
fn a_nose_up_tank_is_pulled_back_down_the_slope() {
    let trig = trig();
    let slope = angle_between([0, Fixed::ONE.0 / 2, Fixed::ONE.0], [0, 0, Fixed::ONE.0], &trig);
    assert!(slope > 0 && slope < 1_024);
    let pull = float_term(GRAVITY, trig.sin(usize::from(slope)).0);
    assert!(pull < 0);
    let climbing = Moving {
        forward: [0, Fixed::ONE.0 / 2, Fixed::ONE.0],
        limit: 0,
        ..level(Fixed::ONE.0)
    };
    assert_eq!(moved(Mover::Usual, climbing, &trig).0, [0, 0, pull]);
    let diving = Moving {
        forward: [0, -Fixed::ONE.0 / 2, Fixed::ONE.0],
        ..climbing
    };
    assert_eq!(moved(Mover::Usual, diving, &trig).0, [0, 0, -pull]);
}

#[test]
fn the_wheels_flags_pick_the_mover() {
    assert_eq!(Mover::of(WheelFlags::empty()), Mover::Hover);
    assert_eq!(Mover::of(WheelFlags::AMPHIBIOUS), Mover::Hover);
    assert_eq!(Mover::of(WheelFlags::GROUNDED), Mover::Usual);
    assert_eq!(
        Mover::of(WheelFlags::GROUNDED | WheelFlags::AMPHIBIOUS),
        Mover::Amphibious
    );
}

#[test]
fn the_hover_mover_takes_no_pull_gains_in_the_air_and_always_falls() {
    let trig = trig();
    let climbing = Moving {
        forward: [0, Fixed::ONE.0 / 2, Fixed::ONE.0],
        ..level(Fixed::ONE.0)
    };
    assert_eq!(
        moved(Mover::Hover, climbing, &trig).0,
        [0, GRAVITY, Fixed::ONE.0],
        "a slope does not pull it back"
    );
    let aloft = Moving {
        footing: Footing {
            aloft: true,
            drag: None,
        },
        ..level(2 * Fixed::ONE.0)
    };
    assert_eq!(
        moved(Mover::Hover, aloft, &trig).0,
        [0, GRAVITY, 2 * Fixed::ONE.0]
    );
    assert_eq!(moved(Mover::Usual, aloft, &trig).0, [0, GRAVITY, 0]);
    let stopped = Moving {
        velocity: [0, 500, Fixed::ONE.0],
        stopped: true,
        ..level(Fixed::ONE.0)
    };
    assert_eq!(moved(Mover::Hover, stopped, &trig), ([0, GRAVITY, 0], 0));
}

#[test]
fn a_hovering_tank_closes_half_the_gap_to_three_quarters_of_a_point_up() {
    assert_eq!(hover(0, 0, 0), 24_576);
    assert_eq!(hover(Fixed::ONE.0, Fixed::ONE.0 + 49_152 + 4_096, -4_096), 0);
    assert_eq!(hover(0, 49_153, 0), -1, "half of −1 is rounded down");
    assert_eq!(
        hover(3 * Fixed::ONE.0, Fixed::ONE.0, -Fixed::ONE.0 / 2),
        Fixed::ONE.0 + Fixed::ONE.0 / 4 + 24_576
    );
}

#[test]
fn a_tank_with_no_wheels_is_dragged_and_then_falls_or_slides() {
    let going = [Fixed::ONE.0, 100, -Fixed::ONE.0];
    assert_eq!(
        bare(going, false, Fixed::ONE.0 / 4, Slope::Flat),
        [Fixed::ONE.0 * 3 / 4, 75, -Fixed::ONE.0 * 3 / 4]
    );
    assert_eq!(
        bare([0; 3], false, Fixed::ONE.0 / 4, Slope::RisesZ),
        ground::push(Slope::RisesZ),
        "the push comes after the drag"
    );
    assert_eq!(bare(going, false, 0, Slope::Flat), going);
    let dragged = float_term_by_single(Fixed::ONE.0, Fixed::ONE.0 - AIR_DRAG);
    assert_eq!(
        bare([Fixed::ONE.0, 0, 0], true, Fixed::ONE.0 / 4, Slope::RisesZ),
        [dragged, GRAVITY, 0],
        "in the air the drag is the air's and the slope does not push"
    );
}
