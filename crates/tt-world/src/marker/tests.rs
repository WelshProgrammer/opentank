use super::*;

fn shown(marker: &mut Marker, steps: usize) -> Vec<u8> {
    (0..steps)
        .map(|_| {
            let picture = marker.picture().unwrap();
            marker.step();
            picture
        })
        .collect()
}

#[test]
fn a_colour_cycle_shows_each_of_its_8_markers_for_3_steps_and_starts_again() {
    let mut marker = Marker::default();
    assert_eq!((marker.animation(), marker.picture()), (None, None));
    marker.start(MarkerAnimation::Cycle(2).number());
    assert_eq!(marker.animation(), Some(2));
    let pictures = shown(&mut marker, 27);
    let expected: Vec<u8> = (0..27).map(|step| 35 + (step / 3) % 8).collect();
    assert_eq!(pictures, expected);
    marker.end();
    assert_eq!((marker.animation(), marker.picture()), (None, None));
    marker.step();
    assert_eq!(marker.picture(), None);
}

#[test]
fn animation_7_goes_through_markers_0_to_5_a_step_each() {
    let mut marker = Marker::default();
    marker.start(MarkerAnimation::Seven.number());
    assert_eq!(shown(&mut marker, 8), [0, 1, 2, 3, 4, 5, 0, 1]);
}

#[test]
fn a_rank_marker_is_one_picture_for_good() {
    for (n, picture) in [
        (MarkerAnimation::Group { group: 0, rank: 0 }.number(), 75),
        (13, 80),
        (38, 105),
        (MarkerAnimation::Group { group: 5, rank: 5 }.number(), 110),
        (MarkerAnimation::Chosen(0).number(), 111),
        (MarkerAnimation::Chosen(5).number(), 116),
        (MarkerAnimation::UnderTheCrane(0).number(), 117),
        (MarkerAnimation::UnderTheCrane(5).number(), 122),
    ] {
        let mut marker = Marker::default();
        marker.start(n);
        assert_eq!(shown(&mut marker, 40), [picture; 40], "animation {n}");
    }
}

#[test]
fn a_number_past_the_table_starts_nothing() {
    let mut marker = Marker::default();
    marker.start(ANIMATIONS);
    assert_eq!(marker.animation(), None);
    marker.start(6);
    marker.start(200);
    assert_eq!((marker.animation(), marker.picture()), (Some(6), Some(67)));
}
