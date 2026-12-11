//! The square an object whose model animates casts on the ground.

use std::collections::BTreeSet;

use tt_formats::objects::TypeNumber;

use super::*;
use crate::shadow::{self, Caster};

/// The pterodactyl the stone age flyer is made as, and the frames of its wingbeat.
const FLYER: u16 = 73;
const WINGBEAT: [u16; 13] = [72, 73, 74, 75, 76, 77, 78, 79, 80, 81, 82, 83, 84];

/// The flyer's object: the carrier is made first.
const FLYER_OBJECT: usize = 1;

/// A model with one level face whose box is `half_x` and `half_z` each way about its origin.
fn spread(half_x: i16, half_z: i16) -> TestModel {
    TestModel {
        vertices: vec![
            [-half_x, 0, -half_z],
            [half_x, 0, -half_z],
            [half_x, 0, half_z],
            [-half_x, 0, half_z],
        ],
        ..square(5)
    }
}

/// A record of `Array::Cranes`: a crane on map point (4, 4) for player 0.
fn crane() -> Vec<u8> {
    let mut record = vec![0; 32];
    let place = [4 * ONE, 9 * ONE, 4 * ONE];
    record[..12].copy_from_slice(place.map(i32::to_le_bytes).as_flattened());
    record
}

#[test]
fn a_flyer_casts_the_shadow_of_the_model_it_was_made_with_on_every_frame_of_its_wingbeat() {
    let mut setup = Setup::new(Vec::new(), Vec::new());
    setup.stone_age = (0..=84)
        .map(|number| match number {
            FLYER => spread(245, 313),
            number if WINGBEAT.contains(&number) => spread(97 + 30 * (number - 72).cast_signed(), 380),
            _ => TestModel::default(),
        })
        .collect();
    setup.cranes = vec![crane()];
    setup.players = vec![Player {
        name: String::new(),
        record: [0; Player::BYTES],
    }];
    let (shown, shadows) = setup.stage(|_, world, tables| {
        let mut shown = BTreeSet::new();
        let mut shadows = Vec::new();
        for _ in 0..2 * WINGBEAT.len() {
            let flyer = &world.objects()[FLYER_OBJECT];
            shown.insert(flyer.model().map(TypeNumber::get));
            let caster = Caster::of_object(world, flyer).unwrap();
            let built = shadow::build(world, tables.trig, &caster, (VIEW, false, (0, 0)), 0).unwrap();
            shadows.push((built.square.points, built.square.texels[0].u));
            world.step(tables);
        }
        (shown, shadows)
    });
    assert_eq!(
        shown,
        WINGBEAT.map(Some).into_iter().collect(),
        "the flyer shows every frame"
    );
    assert_eq!(shadows[0].1, 64, "the pterodactyl's piece of the page, type 2");
    assert!(
        shadows.iter().all(|shadow| *shadow == shadows[0]),
        "the same piece at the same size on every frame"
    );
}
