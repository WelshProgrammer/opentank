//! The instances a frame takes from the effects, the frames of the picture animations, and
//! the chrome.

use tt_formats::pictures::Rectangle;
use tt_models::{Paint, Polygon};
use tt_world::effect::Picture as Animated;

use super::*;
use crate::picture;

/// The type of the stone age switch, which is a flat picture.
const SWITCH: u16 = 70;

/// The model of a bubble.
const BUBBLE: u16 = 680;

/// The byte that fills the chrome page of these tests, page 2 of the shared set.
const CHROME: u8 = 52;

fn effect_at(model: u16, position: [i32; 3]) -> Effect {
    let mut effect = Effect::new(Sort::Explosion(0), model);
    effect.place(position);
    effect
}

/// Puts `effects` on the lists of a frame of `setup` seen at [`VIEW`], and gives the
/// polygons of the lists with what was counted.
fn listed(setup: &Setup, effects: &[Effect]) -> (Vec<Polygon>, Drawn) {
    setup.stage(|art, world, _| {
        let scene = Scene {
            view: view(eye(VIEW, world.map())),
            light: Light::GAME,
            ambient: AMBIENT,
        };
        let (mut frame, mut drawn) = (Frame::new(Order::Original), Drawn::default());
        let mut seeing = Seeing {
            art,
            scene: &scene,
            world,
            view: picture::map_view(VIEW, false),
            at: VIEW,
            grown: (0, 0),
            clip: PICTURE,
            drawn: &mut drawn,
        };
        for effect in effects {
            frame.add_effect(&mut seeing, effect);
        }
        let polygons = frame.lists.iter().flat_map(PolygonList::polygons).copied();
        (polygons.collect(), drawn)
    })
}

#[test]
fn an_effects_model_goes_on_a_list_with_the_flags_and_the_shade_row_the_effect_gives() {
    let setup = Setup::new(vec![(BOULDER, square(9))], Vec::new());
    let middle = [4 * ONE, 0, 4 * ONE];
    let plain = effect_at(BOULDER, middle);
    let shaded = Effect {
        drawing: FaceFlags::COLOURED.bits(),
        shade_row: 2,
        ..plain
    };
    let (polygons, drawn) = listed(&setup, &[plain, shaded]);
    assert_eq!((drawn.models, drawn.out_of_view, drawn.left_out), (2, 0, 0));
    let [first, second] = &polygons[..] else {
        panic!("one polygon for each effect");
    };
    assert!(!first.flags().contains(FaceFlags::COLOURED));
    assert!(second.flags().contains(FaceFlags::COLOURED));
    assert_eq!(
        second.shade_row() - first.shade_row(),
        2 * 32,
        "32 rows to a table"
    );
}

#[test]
fn an_effect_out_of_view_or_with_no_model_or_behind_a_sprite_is_passed_over() {
    let setup = Setup::new(vec![(BOULDER, square(9))], Vec::new());
    let far = effect_at(BOULDER, [60 * ONE, 0, 4 * ONE]);
    let (polygons, drawn) = listed(&setup, &[far]);
    assert_eq!((polygons.len(), drawn.out_of_view, drawn.models), (0, 1, 0));

    let middle = [4 * ONE, 0, 4 * ONE];
    let none = effect_at(65_535, middle);
    let sprite = Effect {
        sort: Sort::Sprite,
        ..effect_at(BOULDER, middle)
    };
    let (polygons, drawn) = listed(&setup, &[none, sprite]);
    assert_eq!((polygons.len(), drawn), (0, Drawn::default()));
}

#[test]
fn a_picture_shows_the_frame_of_its_animation_on_its_own_page() {
    let setup = Setup::new(Vec::new(), Vec::new());
    let still = effect_at(SWITCH, [4 * ONE, 0, 4 * ONE]);
    let unseen = Effect {
        picture: Animated::start(1),
        ..still
    };
    let mut running = still;
    running.show_picture(1);
    let (polygons, drawn) = listed(&setup, &[still, running, unseen]);
    assert_eq!(drawn.pictures, 3);
    let shown = |polygon: &Polygon| match polygon.paint() {
        Paint::Texture { page, texels } => (page, [texels[0], texels[1]].map(|texel| (texel.u, texel.v))),
        Paint::Colour(_) => panic!("a picture has a page"),
    };
    let (width, height) = PICTURE_SIZE;
    let whole = Rectangle {
        u0: 7,
        v0: 9,
        u1: u8::try_from(7 + width - 1).unwrap(),
        v1: u8::try_from(9 + height - 1).unwrap(),
    };
    let (page, corners) = shown(&polygons[0]);
    assert_eq!(corners, [(whole.u0, whole.v0), (whole.u1, whole.v1)]);
    assert_eq!(
        shown(&polygons[1]),
        (page, [(126, 3), (133, 18)]),
        "animation 1 starts at frame 126, on the page the picture has"
    );
    let blended = FaceFlags::from_bits_retain(24_600);
    assert!(
        polygons[1].flags().contains(blended),
        "the flags of the frame's kind"
    );
    assert!(!polygons[0].flags().contains(blended));
    assert_eq!(
        shown(&polygons[2]),
        shown(&polygons[0]),
        "with bit 0 of the instance's flags clear the animation changes nothing"
    );
}

#[test]
fn a_picture_takes_the_flags_its_effect_adds_and_with_bit_0_a_shade_row() {
    let setup = Setup::new(Vec::new(), Vec::new());
    let plain = effect_at(SWITCH, [4 * ONE, 0, 4 * ONE]);
    let blended = Effect {
        drawing: 24_584,
        shade_row: 2,
        ambient: 3,
        ..plain
    };
    let shaded = Effect {
        drawing: 24_585,
        ..blended
    };
    let (polygons, drawn) = listed(&setup, &[plain, blended, shaded]);
    assert_eq!((drawn.pictures, drawn.left_out), (3, 0));
    let own = polygons[0].flags();
    assert!(own.contains(FaceFlags::PICTURE) && !own.intersects(FaceFlags::BLENDED | FaceFlags::SHADED));
    let flags: Vec<_> = polygons.iter().map(Polygon::flags).collect();
    let with = [blended.drawing, shaded.drawing].map(|added| own | FaceFlags::from_bits_retain(added));
    assert_eq!(flags[1..], with, "the face's flags with the instance's");
    let rows: Vec<_> = polygons.iter().map(Polygon::shade_row).collect();
    assert_eq!(
        rows,
        [0, 0, 2 * 32 + 3 + AMBIENT],
        "the row is written only with bit 0: the effect's first row, its ambient level and the view's"
    );
}

#[test]
fn a_bubble_is_drawn_see_through_and_takes_the_chrome_as_its_animation_spreads() {
    let mut dome = square(9);
    dome.faces[0].flags = FaceFlags::TEXTURED.bits();
    dome.faces[0].page = 1;
    let mut setup = Setup::new(vec![(BUBBLE, dome)], vec![placed([4 * ONE, 0, 4 * ONE], false)]);
    setup.pages = [vec![], vec![], vec![], vec![], vec![50, 51, CHROME]];
    let see_through = FaceFlags::from_bits_retain(24_585);
    let chromed = FaceFlags::COLOURED | FaceFlags::NO_LIGHT;

    let frames = setup.stage(|art, world, tables| {
        world.close_object(0, tables);
        let bubble = &world.objects()[1];
        assert_eq!(bubble.kind(), tt_world::Kind::Bubble { touched: false });
        let mut frames = Vec::new();
        for passes in [0, 8] {
            for _ in 0..passes {
                world.drawing_pass(tables, &picture::map_view(VIEW, false));
            }
            let mut frame = Frame::new(Order::Original);
            let mut surface = Surface::game();
            let drawn = frame.draw(&mut surface, art, world, VIEW);
            let polygons: Vec<Polygon> = frame
                .lists
                .iter()
                .flat_map(PolygonList::polygons)
                .filter(|polygon| polygon.flags().contains(see_through))
                .copied()
                .collect();
            frames.push((polygons, drawn, pixel(&surface, MIDDLE.0, MIDDLE.1 - 4)));
        }
        frames
    });

    let page = |polygon: &Polygon| match polygon.paint() {
        Paint::Texture { page, .. } => Some(page),
        Paint::Colour(_) => None,
    };
    let [(first, drawn, under), (covered, _, under_chrome)] = &frames[..] else {
        panic!("two frames");
    };
    assert_eq!((drawn.left_out, drawn.refused), (0, 0));
    assert_eq!(
        first.len(),
        1,
        "the dome's one face, with the flags its instance adds"
    );
    assert!(!first[0].flags().intersects(chromed));
    assert_eq!(*under, SHADOW, "blended with the ground through table B");

    assert!(
        covered[0].flags().contains(chromed),
        "the chrome covers every face"
    );
    assert_eq!(
        page(&covered[0]),
        page(&first[0]).map(|own| own + 1),
        "page 2 of the shared set, the one after the dome's own"
    );
    assert_eq!(*under_chrome, SHADOW, "and it is still see-through");
}
