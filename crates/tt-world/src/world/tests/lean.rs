use super::Pack;
use tt_maths::cosine_heading;

use super::tanks::driving_world_of;
use crate::world::lean::{angle_of, degrees, fine_angle_of, halfway, wrapped};

#[test]
fn an_angle_is_rounded_to_whole_degrees_and_back() {
    assert_eq!([0, 1_024, 2_048, 4_095].map(degrees), [0, 90, 180, 359]);
    assert_eq!(degrees(-1_024), 270, "only the low 12 bits count");
    assert_eq!([90, 180, 359, -1].map(angle_of), [1_024, 2_048, 4_084, 4_084]);
    assert_eq!(
        [0, 179, 180, 359, -1, -181].map(wrapped),
        [0, 179, -180, -1, -1, 179]
    );
}

#[test]
fn the_pitch_is_16_times_the_speed_in_degrees() {
    let quarter_of_the_way = (64 * 26_214) >> 2;
    assert_eq!(
        fine_angle_of(quarter_of_the_way),
        72,
        "6.4 degrees at 0.4 of a map point a step"
    );
    assert_eq!(fine_angle_of(-quarter_of_the_way), 4_023);
}

#[test]
fn the_cosine_heading_is_0_along_the_first_of_the_pair() {
    let trig = Pack::round(&[]).trig;
    let far = 65_536;
    let headings = [(far, 0), (0, far), (-far, 0), (0, -far)].map(|(a, b)| cosine_heading(a, b, far, &trig));
    let table = trig.arccosines();
    let (ahead, across) = (i32::from(table[127]), i32::from(table[0]));
    assert_eq!(
        headings.map(i32::from),
        [
            (4_096 - ahead) & 4_095,
            across,
            2_048 - ahead,
            (4_096 - across) & 4_095
        ]
    );
}

#[test]
fn a_hovering_tank_leans_half_the_way_and_may_rest_a_degree_off_level() {
    assert_eq!(halfway(0, 16), 91, "8 degrees");
    assert_eq!(halfway(91, 16), 136, "8 and 16 halved to 12");
    assert_eq!(halfway(0, -1), 4_084, "-1 halved is still -1");
    assert_eq!(halfway(4_084, 0), 4_084, "and stays there");
    assert_eq!(halfway(11, 0), 0, "where 1 degree halves to 0");
    assert_eq!(halfway(3_000, 0), 3_538, "-97 degrees halved to -49, less 1");
}

#[test]
fn a_tank_on_wheels_with_both_bits_comes_level_in_the_air_only_in_a_liquid() {
    use tt_formats::objects::WheelFlags;
    use tt_maths::Turn;

    let both = WheelFlags::GROUNDED | WheelFlags::AMPHIBIOUS;
    let leaned = |flags: WheelFlags, in_liquid: bool| {
        let (_, mut world) = driving_world_of(flags, |_, _| 0, &[[3 << 16, 0, 3 << 16]]);
        world.sim.objects[0].soak.in_liquid = in_liquid;
        let mut turn = Turn {
            x: 100,
            z: 200,
            ..world.sim.objects[0].pose.turn
        };
        world.lean_in_air(&world.sim.objects[0], &mut turn);
        (turn.x, turn.z)
    };
    assert_eq!(leaned(both, true), (0, 0));
    assert_eq!(leaned(both, false), (100, 200));
    assert_eq!(leaned(WheelFlags::GROUNDED, true), (100, 200));
}
