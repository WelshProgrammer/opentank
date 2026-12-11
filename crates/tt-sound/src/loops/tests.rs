use std::sync::Arc;

use tt_world::sound::Sample;

use super::*;
use crate::bank::Clip;

fn banks() -> Banks {
    let clip = Clip {
        rate: 8_000,
        data: Arc::from([100_i16; 64]),
    };
    Banks::of(vec![vec![clip; 100]; 5])
}

fn sound(source: u16, distance: i32) -> Looped {
    Looped {
        source,
        sample: Sample::FIRE,
        rate: 8_000,
        distance,
        volume: 100,
        pan: 63,
    }
}

fn sources(records: &[Looped; 8]) -> Vec<Option<u16>> {
    let source = |record: &Looped| (!record.is_empty()).then_some(record.source);
    records.iter().map(source).collect()
}

#[test]
fn the_wanted_list_keeps_the_eight_nearest_with_the_farthest_first() {
    let mut wanted = Wanted::default();
    for (source, distance) in [(1, 500), (2, 100), (3, 300)] {
        wanted.offer(sound(source, distance));
    }
    assert_eq!(
        sources(wanted.records()),
        [None, None, None, None, None, Some(1), Some(3), Some(2)]
    );
    for source in 4..9 {
        wanted.offer(sound(source, 400));
    }
    assert_eq!(
        sources(wanted.records()),
        [1, 8, 7, 6, 5, 4, 3, 2].map(Some),
        "a sound as far as another goes in before it"
    );
    wanted.offer(sound(9, 600));
    assert_eq!(
        wanted.records()[0].source,
        1,
        "one farther than all eight is not taken"
    );
    wanted.offer(sound(10, 500));
    assert_eq!(wanted.records()[0].source, 1, "nor is one as far as the farthest");
    wanted.offer(sound(11, 0));
    assert_eq!(sources(wanted.records()), [8, 7, 6, 5, 4, 3, 2, 11].map(Some));
}

#[test]
fn a_new_sound_starts_at_its_full_values_and_one_kept_moves_by_steps() {
    let (banks, mut mixer, mut loops) = (banks(), Mixer::new(8_000), Loops::default());
    let mut wanted = Wanted::default();
    wanted.offer(sound(7, 51_200));
    loops.bring_in_line(&wanted, &banks, &mut mixer);
    assert_eq!(loops.channels()[0], sound(7, 51_200), "the lowest free channel");
    let first = Play {
        rate: 8_000,
        volume: 100,
        pan: 63,
    };
    assert_eq!(mixer.playing(Channel::Looping(0)), Some(first));

    let nearer = Looped {
        rate: 9_000,
        volume: 60,
        pan: 70,
        ..sound(7, 0)
    };
    let mut wanted = Wanted::default();
    wanted.offer(nearer);
    wanted.offer(sound(8, 10));
    loops.bring_in_line(&wanted, &banks, &mut mixer);
    let kept = loops.channels()[0];
    assert_eq!(
        (kept.rate, kept.volume, kept.pan, kept.distance),
        (8_200, 95, 68, 0),
        "9,000 and the 100 of coming 51,200 closer are wanted; 200, 5 and 5 at a time"
    );
    assert_eq!(mixer.playing(Channel::Looping(0)).unwrap().rate, 8_200);
    assert_eq!(loops.channels()[1].source, 8);

    let mut wanted = Wanted::default();
    wanted.offer(sound(8, 10));
    loops.bring_in_line(&wanted, &banks, &mut mixer);
    assert!(loops.channels()[0].is_empty(), "a sound no longer wanted stops");
    assert!(!mixer.is_playing(Channel::Looping(0)));
    assert!(mixer.is_playing(Channel::Looping(1)));
}

#[test]
fn a_pause_slows_and_fades_the_loops_and_stops_them_on_its_27th_pass() {
    let (banks, mut mixer, mut loops) = (banks(), Mixer::new(8_000), Loops::default());
    let mut wanted = Wanted::default();
    wanted.offer(sound(7, 0));
    loops.bring_in_line(&wanted, &banks, &mut mixer);

    let mut heard = Vec::new();
    for pass in 0..27 {
        let mut wanted = Wanted::default();
        let begins = loops.fade(&mut wanted, &mut mixer);
        assert_eq!(begins, pass == 26);
        loops.bring_in_line(&wanted, &banks, &mut mixer);
        heard.push((loops.channels()[0].rate, loops.channels()[0].volume));
    }
    assert_eq!(heard[..4], [(8_000, 99), (7_800, 98), (7_600, 97), (7_400, 96)]);
    assert!(heard[..26].iter().all(|(rate, volume)| *rate > 0 && *volume > 0));
    assert!(loops.channels()[0].is_empty());
    assert!(!mixer.is_playing(Channel::Looping(0)));
    assert_eq!(loops.paused_passes(), 27);
    let mut wanted = Wanted::default();
    assert!(!loops.fade(&mut wanted, &mut mixer), "only the 27th says so");

    assert!(loops.resume(&mut mixer), "the first pass after the pause");
    assert!(!loops.resume(&mut mixer));
    assert_eq!(loops.paused_passes(), 0);
}
