use super::*;

fn of(number: u16) -> Option<ShadowType> {
    shadow_type(TypeNumber::try_from(number).unwrap())
}

#[test]
fn the_shadow_type_comes_from_the_model_number() {
    for number in [
        61, 71, 116, 132, 200, 223, 576, 622, 684, 725, 891, 893, 897, 919, 974, 978,
    ] {
        assert_eq!(of(number), None, "model {number}");
    }
    for number in [0, 24, 691, 693] {
        assert_eq!(of(number), Some(ShadowType::Square), "model {number}");
    }
    assert_eq!(
        [73, 201, 349, 487].map(of),
        [
            Some(ShadowType::Pterodactyl),
            Some(ShadowType::Dragon),
            Some(ShadowType::Helicopter),
            Some(ShadowType::SaucerGlow)
        ]
    );
    for number in [470, 472, 570, 572] {
        assert_eq!(of(number), Some(ShadowType::DiscGlow), "model {number}");
    }
    for number in [25, 60, 72, 127, 133, 471, 575, 692, 892, 898, 975] {
        assert_eq!(of(number), Some(ShadowType::Disc), "model {number}");
    }
}

#[test]
fn the_face_takes_its_piece_of_the_page_and_its_light_table_from_the_type() {
    let types = [
        ShadowType::Square,
        ShadowType::Disc,
        ShadowType::Pterodactyl,
        ShadowType::Dragon,
        ShadowType::Helicopter,
        ShadowType::SaucerGlow,
        ShadowType::SquareGlow,
        ShadowType::DiscGlow,
    ];
    let pieces = types.map(ShadowType::columns);
    assert_eq!(
        pieces,
        [
            (32, 64),
            (0, 32),
            (64, 96),
            (96, 128),
            (128, 159),
            (0, 32),
            (32, 64),
            (0, 32)
        ]
    );
    let flags = types.map(|shadow_type| shadow_type.flags().bits());
    assert_eq!(
        flags,
        [32_842, 32_842, 32_842, 32_842, 32_842, 24_650, 16_458, 16_458]
    );
}

#[test]
fn an_effect_casts_the_shadow_of_its_model_under_itself_unless_a_routine_took_it() {
    let mut effect = Effect::new(Sort::Explosion(0), 575);
    effect.place([3 * EFFECT_SCALE, 9 * EFFECT_SCALE, 5 * EFFECT_SCALE]);
    assert_eq!(
        Caster::of_effect(&effect),
        Some(Caster {
            shadow_type: ShadowType::Disc,
            at: (3 * EFFECT_SCALE, 5 * EFFECT_SCALE),
            scale: (EFFECT_SCALE, EFFECT_SCALE),
            angle: None,
        })
    );
    effect.no_shadow = true;
    assert_eq!(Caster::of_effect(&effect), None);
    let haze = Effect::new(Sort::Haze, 622);
    assert_eq!(Caster::of_effect(&haze), None, "model 622 has no shadow type");
    let nothing = Effect::new(Sort::Haze, 65_535);
    assert_eq!(Caster::of_effect(&nothing), None);
}

#[test]
fn a_growing_models_shadow_takes_its_size_and_any_other_models_a_scale_of_1() {
    let model = |size: i32| {
        Effect::new(
            Sort::Model(effect::Model {
                life: 8,
                follows: None,
                fade: 0,
                growth: None,
                size: [size, size],
            }),
            575,
        )
    };
    let scale = |effect: &Effect| Caster::of_effect(effect).map(|caster| caster.scale);
    assert_eq!(scale(&model(29_491)), Some((29_491, 29_491)));
    assert_eq!(
        scale(&model(effect::Model::BOX_SIZE)),
        Some((EFFECT_SCALE, EFFECT_SCALE))
    );
}
