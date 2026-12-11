use super::*;

#[test]
fn a_box_clips_to_itself_with_rows_counted_from_the_bottom() {
    let place = Place {
        x: 0,
        y: 160,
        w: 48,
        h: 48,
    };
    assert_eq!(
        place.clip(),
        Clip {
            x0: 0,
            y0: 552 - 48 - 160,
            x1: 47,
            y1: 551 - 160,
        }
    );
    assert_eq!(place.middle(), Vertex { x: 24, y: 552 - 184 });
}

#[test]
fn the_eye_puts_the_origin_in_the_middle_of_the_box() {
    let place = Place {
        x: 0,
        y: 160,
        w: 48,
        h: 48,
    };
    let eye = place.eye();
    assert_eq!(
        (eye.x.0, eye.y, eye.z.0),
        (
            251_221 + 469_674 + 655_360,
            eye::HEIGHT,
            251_221 - 469_674 + 655_360
        ),
        "b / 24 = 3.83 and a / 48 = −7.17 of a map point, each cut toward 0"
    );
}

#[test]
fn the_light_is_doubled_for_the_half_scale() {
    assert_eq!(light(), Light::new([-6_380, -28_386, -15_074]));
}

#[test]
fn the_column_is_filled_with_255_down_its_200_rows() {
    let mut stand = Stand::default();
    stand.fill(50);
    let width = usize::from(stand.surface.width());
    let at = |x: usize, y: usize| stand.surface.pixels()[y * width + x];
    assert_eq!((at(0, 0), at(49, 199), at(50, 0), at(0, 200)), (255, 255, 0, 0));
}

#[test]
fn only_the_listed_models_have_a_flat_picture() {
    let picture = |model: u16| {
        FLAT_STAND_INS
            .iter()
            .find(|(from, _)| *from == model)
            .map(|(_, to)| *to)
    };
    assert_eq!(
        (picture(686), picture(891), picture(890), picture(60)),
        (Some(919), Some(919), Some(932), None)
    );
}
