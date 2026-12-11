use super::*;

fn run(number: MaterialNumber, steps: usize) -> Vec<Option<u8>> {
    let mut material = Material::default();
    material.start(number);
    (0..steps)
        .map(|_| {
            let frame = material.frame();
            material.step();
            frame
        })
        .collect()
}

#[test]
fn the_frames_of_the_animations_follow_one_another() {
    let firsts: Vec<u8> = (0..Material::ANIMATIONS).map(first_frame).collect();
    assert_eq!(
        firsts,
        [
            0, 4, 13, 19, 22, 29, 31, 33, 40, 58, 76, 77, 78, 79, 80, 81, 82, 83, 84, 85, 86
        ]
    );
    let frames: usize = RECORDS.iter().map(|record| usize::from(record.frames)).sum();
    assert_eq!(frames, FRAMES.len());
}

#[test]
fn a_frame_lasts_its_delay_and_the_last_one_ends_or_starts_the_animation_again() {
    assert!(!Material::default().runs());
    assert_eq!(
        run(MaterialNumber::WOBBLES, 6),
        [0, 1, 2, 3, 0, 1].map(Some),
        "a delay of 1 and it repeats"
    );
    assert_eq!(
        run(MaterialNumber::STRETCHES, 5),
        [4, 4, 5, 5, 6].map(Some),
        "a delay of 2 shows each frame for two steps"
    );
    assert_eq!(
        run(MaterialNumber::SWALLOWS, 5),
        [Some(19), Some(20), Some(21), None, None],
        "it does not repeat"
    );
    assert_eq!(
        run(MaterialNumber::held_at(1).unwrap(), 33).last(),
        Some(&None),
        "32 steps at full size and then none"
    );
    assert_eq!(
        run(MaterialNumber::held_at(2).unwrap(), 70).last(),
        Some(&Some(78)),
        "held for as long as it runs"
    );
}

#[test]
fn a_start_takes_over_from_what_ran_and_a_number_past_the_records_starts_nothing() {
    let mut material = Material::default();
    material.start(MaterialNumber::GROWS);
    material.step();
    material.start(MaterialNumber::from(21));
    assert_eq!(
        (material.number(), material.frame()),
        (Some(MaterialNumber::GROWS), Some(41))
    );
    material.start(MaterialNumber::SHAKES);
    assert_eq!(
        (material.number(), material.frame()),
        (Some(MaterialNumber::SHAKES), Some(29))
    );
    material.stop();
    assert_eq!(material, Material::default());
}

#[test]
fn a_frame_is_a_scale_on_the_diagonal_with_its_shift_beside_it() {
    let shown = |number: MaterialNumber, steps: usize| {
        let mut material = Material::default();
        material.start(number);
        for _ in 0..steps {
            material.step();
        }
        material.shown().unwrap()
    };
    assert_eq!(
        shown(MaterialNumber::RECOILS, 1),
        Shown::InModel(Matrix::new([
            [68_812, 0, 0, 0],
            [0, 65_536, 0, 0],
            [0, 0, 62_259, -6_553]
        ]))
    );
    assert_eq!(
        shown(MaterialNumber::SWALLOWS, 1),
        Shown::TurnOnly(Matrix::new([
            [65_536, 0, 0, 0],
            [0, 55_705, 0, 0],
            [0, 0, 65_536, 65_536]
        ]))
    );
    assert_eq!(
        shown(MaterialNumber::HELD_AT_HALF, 0),
        Shown::InModel(Matrix::new([
            [32_768, 0, 0, 0],
            [0, 32_768, 0, 0],
            [0, 0, 32_768, 0]
        ]))
    );
    assert_eq!(MaterialNumber::held_at(0), None);
    assert_eq!(MaterialNumber::held_at(11), None);
    let held = MaterialNumber::held_at(7).unwrap();
    assert_eq!(held.get(), 17);
    assert_eq!(
        shown(held, 40),
        Shown::InModel(Matrix::new([
            [458_752, 0, 0, 0],
            [0, 458_752, 0, 0],
            [0, 0, 458_752, 0]
        ]))
    );
}
