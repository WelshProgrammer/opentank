use tt_maths::Matrix;

use super::*;

/// The record numbers `raw`.
fn numbered<const N: usize>(raw: [u16; N]) -> [EffectNumber; N] {
    raw.map(EffectNumber::new)
}

fn haze() -> Effect {
    Effect {
        flags: EffectFlags::NO_GRAVITY,
        picture: Picture::start(0),
        ..Effect::new(Sort::Haze, 622)
    }
}

#[test]
fn the_record_freed_last_is_taken_next_and_the_newest_is_stepped_first() {
    let mut effects = Effects::new();
    let taken: Vec<EffectNumber> = (0..3).filter_map(|_| effects.take(haze())).collect();
    assert_eq!(taken, numbered([0, 1, 2]));
    assert_eq!(effects.newest_first(), numbered([2, 1, 0]));
    effects.free(EffectNumber::new(1));
    assert_eq!(effects.newest_first(), numbered([2, 0]));
    assert_eq!(
        effects.take(haze()),
        Some(EffectNumber::new(1)),
        "the head of the free list"
    );
    assert_eq!(effects.take(haze()), Some(EffectNumber::new(3)));
    assert_eq!(effects.newest_first(), numbered([3, 1, 2, 0]));
    while effects.take(haze()).is_some() {}
    assert_eq!(effects.len(), RECORDS);
}

#[test]
fn a_record_is_queued_once_and_the_last_queued_is_freed_first() {
    let mut effects = Effects::new();
    for _ in 0..3 {
        effects.take(haze());
    }
    let [first, third] = numbered([0, 2]);
    effects.queue(first);
    effects.queue(third);
    effects.queue(first);
    assert!(effects.get(first).unwrap().flags.contains(EffectFlags::QUEUED));
    assert_eq!(
        [effects.pop_queued(), effects.pop_queued(), effects.pop_queued()],
        [Some(third), Some(first), None]
    );
}

#[test]
fn a_picture_animation_shows_each_frame_for_its_steps_and_ends_or_starts_again() {
    let steps = |number: u8| {
        let mut picture = Picture::start(number);
        let mut frames = Vec::new();
        while let Some(shown) = picture.filter(|_| frames.len() < 40) {
            frames.push(shown.frame);
            picture = shown.step();
        }
        frames
    };
    assert_eq!(steps(0), (0..14).collect::<Vec<u8>>());
    assert_eq!(steps(6), [0, 1, 2]);
    assert_eq!(
        steps(23),
        [0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7],
        "two steps a frame"
    );
    assert_eq!(steps(40), [0]);
    assert_eq!(steps(1).len(), 40, "a fire's picture repeats");
    assert_eq!(steps(1)[7..10], [7, 0, 1]);
    assert_eq!(Picture::start(95), None, "the table has 95");
    let last = Picture {
        frame: 7,
        ..Picture::start(30).unwrap()
    };
    assert_eq!(
        (Picture::start(30).unwrap().shown(), last.shown()),
        (Some(14), Some(21))
    );
}

#[test]
fn drag_takes_a_fortieth_off_a_velocity_and_gravity_8192_off_its_y() {
    let mut effect = Effect::new(Sort::Drop(0), 646);
    effect.velocity = [65_536, 0, -1_000];
    effect.fly();
    assert_eq!(effect.velocity, [63_898, -8_192, -975]);
    assert_eq!(effect.position(), [63_898, -8_192, -975]);
    effect.flags = EffectFlags::NO_DRAG | EffectFlags::NO_GRAVITY;
    effect.fly();
    assert_eq!(effect.velocity, [63_898, -8_192, -975]);
    assert_eq!(effect.position(), [127_796, -16_384, -1_950]);
}

#[test]
fn only_an_effect_with_the_ground_test_lands_and_a_bounce_keeps_its_speed() {
    let mut effect = Effect::new(Sort::Drop(0), 646);
    effect.place([5, -10, 7]);
    effect.velocity = [0, -300, 0];
    assert!(!effect.land(0));
    effect.flags = EffectFlags::GROUND_TEST;
    assert!(effect.land(0));
    assert_eq!(effect.position(), [5, 0, 7]);
    assert!(!effect.land(0), "on the ground is not below it");
    effect.bounce();
    assert_eq!(effect.velocity, [0, 300, 0]);
}

#[test]
fn a_model_fades_while_its_level_stays_in_range_of_the_views() {
    let mut effect = Effect::new(Sort::Haze, 896);
    let steps = (0..40).take_while(|_| effect.fade_by(-1)).count();
    assert_eq!((steps, effect.ambient), (16, -16), "the view's own level is 16");
    effect.ambient = 0;
    let steps = (0..40).take_while(|_| effect.fade_by(1)).count();
    assert_eq!((steps, effect.ambient), (15, 15));
    assert_eq!(effect.matrix, Matrix::IDENTITY);
}

#[test]
fn each_sort_has_the_model_its_maker_asks_for() {
    use SortNumber as N;
    assert_eq!(model_of(N::Haze, 0), Some(622));
    assert_eq!(model_of(N::Fire, 0), Some(636));
    assert_eq!(
        (
            model_of(N::Explosion, 0),
            model_of(N::Explosion, 10),
            model_of(N::Explosion, 11)
        ),
        (Some(623), Some(633), None)
    );
    assert_eq!(
        (
            model_of(N::Smoke, 0),
            model_of(N::Smoke, 1),
            model_of(N::Smoke, 700)
        ),
        (Some(634), Some(635), Some(700))
    );
    assert_eq!(
        (model_of(N::Splash, 6), model_of(N::Splash, 7)),
        (Some(645), None)
    );
    assert_eq!(
        (model_of(N::Drop, 0), model_of(N::Drop, 6)),
        (Some(646), Some(652))
    );
    assert_eq!(
        (
            model_of(N::Spark, 3),
            model_of(N::Fading, 0),
            model_of(N::Sort2, 0)
        ),
        (Some(679), Some(725), None)
    );
}
