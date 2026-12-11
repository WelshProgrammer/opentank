use super::*;

const ONE: i32 = Fixed::ONE.0;

fn from_origin(x: i32, z: i32) -> Option<Heard> {
    heard((Fixed(0), Fixed(0)), (Fixed(x), Fixed(z)))
}

#[test]
fn a_sound_at_the_listener_is_at_full_volume_in_the_middle() {
    let here = heard((Fixed(5 * ONE), Fixed(9 * ONE)), (Fixed(5 * ONE), Fixed(9 * ONE)));
    assert_eq!(
        here,
        Some(Heard {
            distance: 0,
            volume: 127,
            pan: 63
        })
    );
}

#[test]
fn the_volume_falls_by_1_for_each_16_384_of_distance() {
    let volume = |x: i32, z: i32| from_origin(x, z).map(|heard| (heard.distance, heard.volume));
    assert_eq!(volume(16_383, 0), Some((16_383, 127)));
    assert_eq!(volume(8_192, -8_192), Some((16_384, 126)));
    assert_eq!(volume(-4 * ONE, 4 * ONE), Some((8 * ONE, 95)));
    assert_eq!(volume(REACH - 1, 0), Some((REACH - 1, 0)));
}

#[test]
fn a_sound_at_the_reach_or_past_it_is_dropped() {
    assert_eq!(from_origin(REACH, 0), None);
    assert_eq!(from_origin(-ONE, ONE - REACH), None);
    assert_eq!(from_origin(i32::MAX, i32::MIN), None);
    assert_eq!(
        heard((Fixed(i32::MIN), Fixed(0)), (Fixed(i32::MAX), Fixed(0))),
        None
    );
}

#[test]
fn the_pan_follows_x_less_z_from_0_on_the_left_to_127() {
    let pan = |x: i32, z: i32| from_origin(x, z).map(|heard| heard.pan);
    assert_eq!(pan(3 * ONE, 3 * ONE), Some(63), "straight up the picture");
    assert_eq!(pan(REACH - 1, 0), Some(126));
    assert_eq!(pan(0, REACH - 1), Some(0));
    assert_eq!(pan(ONE, 0), Some(65));
    assert_eq!(pan(0, ONE), Some(61));
    // A side of 16,513 is the least that reaches pan 64.
    assert_eq!(pan(16_512, 0), Some(63));
    assert_eq!(pan(16_513, 0), Some(64));
}

fn sound(distance: i32, number: u8) -> Playing {
    Playing {
        distance,
        sample: Sample::shared(number),
    }
}

#[test]
fn the_first_idle_channel_takes_a_sound() {
    let mut channels = Channels::default();
    assert_eq!(channels.take(sound(900, 1), |channel| channel >= 2), Some(2));
    assert_eq!(channels.take(sound(5, 2), |channel| channel == 6), Some(6));
    assert_eq!(channels.playing()[2], sound(900, 1));
    assert_eq!(channels.playing()[6], sound(5, 2));
    assert_eq!(channels.playing()[0], Playing::default());
}

#[test]
fn with_every_channel_busy_the_farthest_gives_way_to_a_nearer_sound() {
    let mut channels = Channels::default();
    for (channel, distance) in [300, 700, 100, 700, 50, 20, 10].into_iter().enumerate() {
        assert_eq!(
            channels.take(sound(distance, 0), |idle| idle == channel),
            Some(channel)
        );
    }
    let busy = |_| false;
    assert_eq!(
        channels.take(sound(701, 9), busy),
        None,
        "farther than every one playing"
    );
    assert_eq!(channels.playing()[1], sound(700, 0));
    assert_eq!(
        channels.take(sound(400, 9), busy),
        Some(1),
        "the first of the two farthest"
    );
    assert_eq!(channels.take(sound(700, 8), busy), Some(3));
    assert_eq!(channels.take(sound(1, 7), busy), Some(3));
    assert_eq!(channels.take(sound(1, 6), busy), Some(1));
    assert_eq!(channels.take(sound(1, 5), busy), Some(0));
}
