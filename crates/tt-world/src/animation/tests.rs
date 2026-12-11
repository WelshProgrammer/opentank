use super::frames::GROUPS;
use super::{Animation, AnimationNumber, Group, Sequence, shared};

fn models(number: AnimationNumber, steps: usize) -> Vec<u16> {
    let mut animation = Animation::default();
    let mut model = animation.start(number).unwrap();
    let mut seen = vec![model];
    for _ in 0..steps {
        model = animation.step().unwrap_or(model);
        seen.push(model);
    }
    seen
}

fn stone_age(place: u16) -> AnimationNumber {
    AnimationNumber::new(Group::StoneAge, place)
}

#[test]
fn the_five_groups_hold_15_19_20_20_and_39_animations() {
    assert_eq!(GROUPS.map(<[Sequence]>::len), [15, 19, 20, 20, 39]);
    let longest = GROUPS
        .iter()
        .flat_map(|group| group.iter())
        .map(Sequence::frames)
        .max();
    assert_eq!(longest, Some(77), "a frame count is held in 7 bits");
    assert!(
        Animation::default()
            .start(AnimationNumber::from(20_480))
            .is_none(),
        "a group above 4"
    );
    assert!(
        Animation::default().start(stone_age(15)).is_none(),
        "the stone age has 15"
    );
}

#[test]
fn an_animation_that_does_not_repeat_stops_on_its_last_frame() {
    let mut animation = Animation::default();
    assert_eq!(animation.start(shared::TURRET_WAKES), Some(933));
    let shown: Vec<Option<u16>> = (0..10).map(|_| animation.step()).collect();
    let frames: Vec<Option<u16>> = (934..=941).map(Some).collect();
    assert_eq!(shown[..8], frames[..]);
    assert_eq!(shown[8..], [None, None]);
    assert_eq!(
        animation.number(),
        None,
        "it stopped on the step after the last frame"
    );
}

#[test]
fn a_frame_is_shown_for_its_steps_and_a_stretch_as_often_as_it_says() {
    assert_eq!(models(stone_age(4), 5), [128, 128, 129, 129, 130, 130]);
    assert_eq!(models(stone_age(5), 4), [0, 1, 0, 1, 0], "the wheels go round");
    assert_eq!(
        models(AnimationNumber::new(Group::Medieval, 16), 9),
        [159, 160, 161, 162, 159, 160, 161, 162, 159, 160]
    );
    assert_eq!(
        models(stone_age(2), 2),
        [114, 113, 112],
        "a stretch can count down"
    );
    let held = models(stone_age(9), 72);
    assert_eq!(held[9..12], [29, 30, 30]);
    assert_eq!(held[69..], [30, 17, 18, 19], "model 30 is shown for 60 steps");
}

#[test]
fn the_runs_set_how_fast_an_animation_goes() {
    let mut animation = Animation::default();
    animation.set_runs(0);
    assert_eq!(animation.start(stone_age(0)), Some(72));
    assert_eq!(animation.step(), None, "with no runs it stays on its frame");
    animation.set_runs(3);
    assert_eq!(animation.step(), Some(75));
    animation.stop();
    assert_eq!(animation.step(), None);
}
