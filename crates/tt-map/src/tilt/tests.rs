use super::*;
use crate::height::HEIGHT_UNIT;
use crate::testutil::{plain, trig, trig_with};

/// One map point.
const POINT: i32 = Fixed::ONE.0;

/// The x where the ground of a ramp along x steps up 394, a 32nd of a level: the end of the
/// first of the 32 steps of the square at x = 1.
const STEP_UP: i32 = POINT + 2_048;

/// The rise of that step.
const STEP_RISE: i32 = 394;

fn angle(rise: i32, run: i32) -> i16 {
    slope_angle(&trig(), Fixed(rise), Fixed(run))
}

/// A box from (`x0`, `z0`) to (`x1`, `z1`) with a lowest y of −100.
fn ground_box(x0: i32, x1: i32, z0: i32, z1: i32) -> GroundBox {
    GroundBox {
        x0: Fixed(x0),
        x1: Fixed(x1),
        y0: Fixed(-100),
        z0: Fixed(z0),
        z1: Fixed(z1),
    }
}

/// The z angle of a box `run` long that starts one unit below the step of a ramp along x.
fn z_angle_across_the_step(run: i32) -> i16 {
    let map = plain(8, 8, |x, _| x).unwrap();
    let x0 = STEP_UP - 1;
    let ground = ground_box(x0, x0 + run, 3 * POINT, 4 * POINT);
    map.tilt(&trig(), Fixed(x0), Fixed(3 * POINT), ground).z_angle
}

#[test]
fn a_slope_reads_the_entry_of_its_tangent_times_127_rounded_down() {
    assert_eq!(angle(0, 5), 0);
    assert_eq!(angle(1, 127), 0);
    assert_eq!(angle(2, 127), 1);
    assert_eq!(angle(12_612, 65_536), 24);
    assert_eq!(angle(1, 2), 63);
    assert_eq!(angle(126, 127), 126);
    assert_eq!(angle(1, 1), 127);
}

#[test]
fn the_angle_has_the_sign_of_the_slope() {
    assert_eq!(angle(-1, 2), -63);
    assert_eq!(angle(1, -2), -63);
    assert_eq!(angle(-1, -2), 63);
}

#[test]
fn a_slope_halfway_between_two_whole_numbers_rounds_to_the_even_one() {
    assert_eq!(angle(1_033, 131_072), 0);
    assert_eq!(angle(1_035, 131_072), 1);
    assert_eq!(angle(33_027, 131_072), 32);
    assert_eq!(angle(33_025, 131_072), 31);
}

#[test]
fn a_slope_within_half_a_unit_of_1_in_1_rounds_up_to_it() {
    assert_eq!(angle(169_999, 170_000), 127);
    assert_eq!(angle(99_999, 100_000), 126);
}

#[test]
fn a_run_of_0_gives_0() {
    assert_eq!(angle(0, 0), 0);
    assert_eq!(angle(5, 0), 0);
    assert_eq!(angle(-5, 0), 0);
}

#[test]
fn a_slope_steeper_than_1_in_1_reads_the_last_entry() {
    let last = i16::try_from(STEEPEST_ENTRY).unwrap();
    assert_eq!(STEEPEST_ENTRY, 127);
    assert_eq!(angle(128, 127), last);
    assert_eq!(angle(129, 127), last);
    assert_eq!(angle(-129, 127), -last);
    assert_eq!(angle(4, 1), last);
    assert_eq!(angle(40, -1), -last);
}

#[test]
fn a_slope_past_32_bits_is_the_lowest_value_and_reads_the_last_entry_negated() {
    let last = i16::try_from(STEEPEST_ENTRY).unwrap();
    assert_eq!(slope(Fixed(i32::MAX), Fixed(1)), i32::MIN);
    assert_eq!(angle(i32::MAX, 1), -last);
    assert_eq!(angle(i32::MIN, 1), -last);
    assert_eq!(angle(i32::MIN, -1), -last);
}

#[test]
fn the_angle_is_the_entry_as_16_bits() {
    let trig = trig_with(|_| 40_000);
    assert_eq!(slope_angle(&trig, Fixed(1), Fixed(1)), -25_536);
    assert_eq!(slope_angle(&trig, Fixed(-1), Fixed(1)), 25_536);
}

#[test]
fn ground_that_rises_along_x_turns_the_box_about_z() {
    let map = plain(8, 8, |x, _| x).unwrap();
    let ground = ground_box(POINT, 2 * POINT, 3 * POINT, 4 * POINT);
    let tilt = map.tilt(&trig(), Fixed(POINT), Fixed(3 * POINT), ground);
    assert_eq!(
        tilt,
        Tilt {
            x_angle: 0,
            z_angle: 24,
            y: Fixed(HEIGHT_UNIT.0 + 100),
        }
    );

    let falling = plain(8, 8, |x, _| 7 - x).unwrap();
    assert_eq!(
        falling
            .tilt(&trig(), Fixed(POINT), Fixed(3 * POINT), ground)
            .z_angle,
        -24
    );
}

#[test]
fn ground_that_rises_along_z_turns_the_box_about_x_the_other_way() {
    let map = plain(8, 8, |_, z| z).unwrap();
    let ground = ground_box(POINT, 2 * POINT, 3 * POINT, 4 * POINT);
    let tilt = map.tilt(&trig(), Fixed(POINT), Fixed(3 * POINT), ground);
    assert_eq!((tilt.x_angle, tilt.z_angle), (-24, 0));

    let falling = plain(8, 8, |_, z| 7 - z).unwrap();
    assert_eq!(
        falling
            .tilt(&trig(), Fixed(POINT), Fixed(3 * POINT), ground)
            .x_angle,
        24
    );
}

#[test]
fn each_angle_reads_the_ground_along_its_own_axis_through_the_centre() {
    let map = plain(8, 8, |x, z| x + z).unwrap();
    let ground = ground_box(POINT, 2 * POINT, 3 * POINT, 4 * POINT);
    let tilt = map.tilt(&trig(), Fixed(POINT), Fixed(3 * POINT), ground);
    assert_eq!((tilt.x_angle, tilt.z_angle), (-24, 24));

    let ridge = plain(8, 8, |x, _| x.min(2)).unwrap();
    let over_the_ramp = ridge.tilt(&trig(), Fixed(POINT), Fixed(3 * POINT), ground);
    assert_eq!(over_the_ramp.z_angle, 24);
    let far_side = ground_box(4 * POINT, 5 * POINT, 3 * POINT, 4 * POINT);
    let on_the_flat = ridge.tilt(&trig(), Fixed(POINT), Fixed(3 * POINT), far_side);
    assert_eq!(on_the_flat.z_angle, 0);
    assert_eq!(on_the_flat.y, over_the_ramp.y);
}

#[test]
fn a_box_turned_end_for_end_keeps_its_angles() {
    let map = plain(8, 8, |x, z| x + z).unwrap();
    let ground = ground_box(2 * POINT, POINT, 4 * POINT, 3 * POINT);
    let tilt = map.tilt(&trig(), Fixed(POINT), Fixed(3 * POINT), ground);
    assert_eq!((tilt.x_angle, tilt.z_angle), (-24, 24));
}

#[test]
fn a_box_with_no_length_along_an_axis_has_no_angle_about_the_other() {
    let map = plain(8, 8, |x, z| x + z).unwrap();
    let no_x = ground_box(POINT, POINT, 3 * POINT, 4 * POINT);
    let tilt = map.tilt(&trig(), Fixed(POINT), Fixed(3 * POINT), no_x);
    assert_eq!((tilt.x_angle, tilt.z_angle), (-24, 0));
    let no_z = ground_box(POINT, 2 * POINT, 3 * POINT, 3 * POINT);
    let tilt = map.tilt(&trig(), Fixed(POINT), Fixed(3 * POINT), no_z);
    assert_eq!((tilt.x_angle, tilt.z_angle), (0, 24));
}

#[test]
fn y_is_the_ground_under_the_centre_less_the_bottom_of_the_box() {
    let map = plain(8, 8, |x, _| x).unwrap();
    let mut ground = ground_box(0, POINT, 0, POINT);
    let at = |ground| map.tilt(&trig(), Fixed(5 * POINT), Fixed(2 * POINT), ground).y;
    assert_eq!(at(ground), Fixed(5 * HEIGHT_UNIT.0 + 100));
    ground.y0 = Fixed(HEIGHT_UNIT.0);
    assert_eq!(at(ground), Fixed(4 * HEIGHT_UNIT.0));
}

#[test]
fn the_ground_steps_up_a_32nd_of_a_level_on_a_ramp() {
    let map = plain(8, 8, |x, _| x).unwrap();
    let height = |x| map.ground_at(Fixed(x), Fixed(3 * POINT)).height.0;
    assert_eq!(height(STEP_UP) - height(STEP_UP - 1), STEP_RISE);
    assert_eq!(height(STEP_UP + STEP_RISE), height(STEP_UP));
}

#[test]
fn a_box_across_a_step_at_just_under_1_in_1_reads_the_entry_before_the_last() {
    assert_eq!(z_angle_across_the_step(STEP_RISE + 1), 126);
}

#[test]
fn a_box_across_a_step_at_1_in_1_reads_the_last_entry() {
    assert_eq!(z_angle_across_the_step(STEP_RISE), 127);
}

#[test]
fn a_box_across_a_step_at_just_over_1_in_1_stops_at_the_last_entry() {
    assert_eq!(z_angle_across_the_step(STEP_RISE - 1), 127);
    assert_eq!(z_angle_across_the_step(STEP_RISE - 3), 127);
    assert_eq!(z_angle_across_the_step(STEP_RISE - 4), 127);
    assert_eq!(z_angle_across_the_step(1), 127);
}

#[test]
fn a_box_down_a_step_steeper_than_1_in_1_gets_the_last_entry_negated() {
    let map = plain(8, 8, |x, _| x).unwrap();
    let ground = ground_box(STEP_UP, STEP_UP - 1, 3 * POINT, 4 * POINT);
    let across_x = map.tilt(&trig(), Fixed(STEP_UP), Fixed(3 * POINT), ground);
    assert_eq!(across_x.z_angle, 127);

    let falling = plain(8, 8, |x, _| 7 - x).unwrap();
    let ground = ground_box(STEP_UP - 1, STEP_UP, 3 * POINT, 4 * POINT);
    let down = falling.tilt(&trig(), Fixed(STEP_UP), Fixed(3 * POINT), ground);
    assert_eq!(down.z_angle, -127);

    let along_z = plain(8, 8, |_, z| z).unwrap();
    let ground = ground_box(3 * POINT, 4 * POINT, STEP_UP - 1, STEP_UP);
    let up_z = along_z.tilt(&trig(), Fixed(3 * POINT), Fixed(STEP_UP), ground);
    assert_eq!(up_z.x_angle, -127);
}
