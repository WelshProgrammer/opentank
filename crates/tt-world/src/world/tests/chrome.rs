use tt_formats::liquid::Liquid;
use tt_formats::objects::Part;
use tt_formats::testutil::TestFace;
use tt_map::{ScreenPoint, map_pixel};

use super::liquids::{DRY, wheels_in};
use super::pull::LOOSE;
use super::*;
use crate::chrome::ChromeAnimation;
use crate::effect::{EffectFlags, EffectNumber, Explosion};
use crate::local::view::MapView;
use crate::object::PartBits;

/// The faces every model of [`faced`] has.
pub(super) const FACES: u16 = 10;

/// A pack whose models each have [`FACES`] faces, of no size, over the usual box.
pub(super) fn faced() -> Pack {
    let (low, high) = USUAL_BOX;
    let face = TestFace {
        colour: 1,
        flags: 0,
        page: 0,
        normal: [0; 3],
        corners: vec![(0, 0, 0), (1, 0, 0), (1, 0, 0)],
    };
    let sets = SET_SIZES.map(|size| {
        let model = TestModel {
            vertices: vec![low, high],
            faces: vec![face.clone(); usize::from(FACES)],
            ..TestModel::default()
        };
        ModelSet::parse(&model_item(&vec![model; size])).unwrap()
    });
    Pack {
        models: ModelTable::new(sets),
        ..Pack::new(&[])
    }
}

/// A view with the object at `index` in its middle.
fn view_on(world: &World, index: usize) -> MapView {
    let place = world.objects()[index].world.translation().map(Fixed);
    let pixel = map_pixel(place, world.map().height());
    MapView {
        at: ScreenPoint {
            x: pixel.x - 320,
            y: pixel.y - 240,
        },
        panel: false,
        picture: MapView::ORIGINAL,
    }
}

/// A view a long way from everything.
const ELSEWHERE: MapView = MapView {
    at: ScreenPoint { x: 20_000, y: 20_000 },
    panel: false,
    picture: MapView::ORIGINAL,
};

fn covered(world: &World, index: usize) -> Option<u16> {
    world.objects()[index].retexture().covered()
}

fn wheels_part(world: &World) -> Part {
    let Kind::Part(part) = world.objects()[0].kind() else {
        panic!("object 0 is the wheels");
    };
    part
}

#[test]
fn a_shield_spreads_over_a_part_of_the_keyboard_players_era_while_it_is_in_view() {
    let pack = faced();
    let (mut world, tables) = (wheels_in(Liquid::Water, LOOSE, &[DRY], &pack), pack.tables());
    assert_eq!(covered(&world, 0), None);
    world.shield(0, 1_000, &tables);
    assert_eq!(covered(&world, 0), Some(0), "animation 0 starts at no faces");

    world.drawing_pass(&tables, &ELSEWHERE);
    assert_eq!(
        covered(&world, 0),
        Some(0),
        "out of view the animation holds its frame"
    );
    let view = view_on(&world, 0);
    world.drawing_pass(&tables, &view);
    assert_eq!(covered(&world, 0), Some(1));
    for _ in 0..7 {
        world.drawing_pass(&tables, &view);
    }
    assert_eq!(covered(&world, 0), Some(FACES));
    assert!(!world.objects()[0].retexture().has_ended());
    world.drawing_pass(&tables, &view);
    assert!(world.objects()[0].retexture().has_ended());
}

#[test]
fn a_shield_that_runs_low_blinks_once_the_last_animation_is_over_and_drains_at_its_end() {
    let pack = faced();
    let (mut world, tables) = (wheels_in(Liquid::Water, LOOSE, &[DRY], &pack), pack.tables());
    let (part, view) = (wheels_part(&world), view_on(&world, 0));
    world.shield(0, 39, &tables);
    world.end_shield(0, part, &tables);
    world.drawing_pass(&tables, &view);
    assert_eq!(
        covered(&world, 0),
        Some(1),
        "the spread still runs, so no blink starts"
    );
    for _ in 0..8 {
        world.drawing_pass(&tables, &view);
    }
    world.end_shield(0, part, &tables);
    assert!(
        !world.objects()[0].retexture().has_ended(),
        "the blink has started"
    );
    world.drawing_pass(&tables, &view);
    world.drawing_pass(&tables, &view);
    assert_eq!(covered(&world, 0), Some(0), "its second frame");

    world.sim.objects[0].marks.shield = 0;
    world.end_shield(0, part, &tables);
    assert!(!world.objects()[0].part_marks().bits.contains(PartBits::SHIELDED));
    assert_eq!(
        covered(&world, 0),
        Some(FACES),
        "the drain starts from every face"
    );
    world.end_shield(0, part, &tables);
    world.drawing_pass(&tables, &view);
    assert_eq!(
        covered(&world, 0),
        Some(8),
        "and nothing starts on a part with no shield"
    );
}

#[test]
fn a_part_of_another_era_shows_no_chrome() {
    let pack = faced();
    let parts = [loose_part(LOOSE, DRY, [0; 3], 0, 0)];
    let parts: Vec<&[u8]> = parts.iter().map(Vec::as_slice).collect();
    let mut world = world_of(map(|_, _| 0), &[(Array::LooseParts, &parts)], &[player(1)], &pack).unwrap();
    world.shield(0, 0, &pack.tables());
    assert_eq!(covered(&world, 0), None);
    world.end_shield(0, wheels_part(&world), &pack.tables());
    assert!(!world.objects()[0].part_marks().bits.contains(PartBits::SHIELDED));
    assert_eq!(covered(&world, 0), None);
}

#[test]
fn a_crane_of_the_future_is_chromed_and_any_other_is_left_alone() {
    let pack = faced();
    let record = crane(5 * ONE, 3 * ONE, 0);
    let crane_of = |era: u8| {
        world_of(
            map(|_, _| 2),
            &[(Array::Cranes, &[&record])],
            &[player(era)],
            &pack,
        )
        .unwrap()
    };
    let mut world = crane_of(3);
    let [flyer, magnet] = [Kind::Flyer, Kind::Magnet].map(|kind| {
        let found = world.objects().iter().position(|object| object.kind() == kind);
        found.expect("a crane has a flyer and a magnet")
    });
    assert_eq!(covered(&world, flyer), Some(FACES), "every face at once");
    assert_eq!(covered(&world, magnet), Some(0), "bit 2 and nothing more");
    let view = view_on(&world, magnet);
    world.drawing_pass(&pack.tables(), &view);
    assert_eq!(
        covered(&world, magnet),
        Some(1),
        "a new instance holds animation 0 at its first frame, which the pass steps"
    );

    let world = crane_of(2);
    assert_eq!((covered(&world, flyer), covered(&world, magnet)), (None, None));
}

#[test]
fn a_bubbles_model_starts_the_spread_and_is_drawn_see_through() {
    let pack = faced();
    let record = placed(0, [5 * ONE, 0, 5 * ONE], [0, 0]);
    let mut world = world_of(
        map(|_, _| 0),
        &[(Array::BouldersAndSheep, &[&record])],
        &[],
        &pack,
    )
    .unwrap();
    world.close_object(0, &pack.tables());
    let bubble = &world.objects()[1];
    assert_eq!(bubble.kind(), Kind::Bubble { touched: false });
    assert_eq!(bubble.retexture().covered(), Some(0));
    assert_eq!(bubble.added_flags().bits(), 24_585);
    assert_eq!(world.objects()[0].added_flags().bits(), 0);
}

#[test]
fn an_effects_chrome_steps_while_its_model_is_in_view() {
    let pack = faced();
    let (mut world, tables) = (wheels_in(Liquid::Water, LOOSE, &[DRY], &pack), pack.tables());
    let view = view_on(&world, 0);
    let at = world.objects()[0].world.translation();
    let copy = world.make_model(575, 5, None).unwrap();
    world.send_effect(copy, at, [0; 3]);
    world.change_effect(copy, |effect| {
        effect.flags |= EffectFlags::KEPT_OUT_OF_VIEW;
        effect
            .retexture
            .start(ChromeAnimation::Spread, usize::from(FACES));
    });
    let covered = |world: &World| world.effects().get(copy).unwrap().retexture.covered();
    assert_eq!(covered(&world), Some(0));
    world.drawing_pass(&tables, &ELSEWHERE);
    assert_eq!(covered(&world), Some(0), "out of view it holds its frame");
    world.drawing_pass(&tables, &view);
    assert_eq!(covered(&world), Some(1));
}

#[test]
fn an_effect_out_of_view_is_freed_unless_bit_9_keeps_it() {
    let pack = Pack::new(&[]);
    let (mut world, tables) = (wheels_in(Liquid::Water, LOOSE, &[DRY], &pack), pack.tables());
    let view = view_on(&world, 0);
    let at = world.objects()[0].world.translation();
    let seen = world.make_explosion(Explosion(0)).unwrap();
    let unseen = world.make_explosion(Explosion(0)).unwrap();
    let kept = world.make_explosion(Explosion(0)).unwrap();
    world.send_effect(seen, at, [0; 3]);
    world.send_effect(unseen, [at[0] + 60 * ONE, at[1], at[2]], [0; 3]);
    world.send_effect(kept, [at[0] + 60 * ONE, at[1], at[2]], [0; 3]);
    world.change_effect(kept, |effect| effect.flags |= EffectFlags::KEPT_OUT_OF_VIEW);

    world.drawing_pass(&tables, &view);
    let queued = |world: &World, number: EffectNumber| {
        let effect = world.effects().get(number).unwrap();
        effect.flags.contains(EffectFlags::QUEUED)
    };
    assert_eq!(
        [seen, unseen, kept].map(|number| queued(&world, number)),
        [false, true, false]
    );
    world.step_effects(&tables);
    assert!(world.effects().get(unseen).is_none());
    assert!(world.effects().get(seen).is_some() && world.effects().get(kept).is_some());
}

#[test]
fn drawing_the_whole_screen_again_steps_the_liquids_and_the_chrome_once_more() {
    let pack = faced();
    let (mut world, tables) = (wheels_in(Liquid::Water, LOOSE, &[DRY], &pack), pack.tables());
    world.shield(0, 1_000, &tables);
    let view = view_on(&world, 0);
    let mut liquids = world.liquids().clone();
    world.drawing_pass(&tables, &view);
    assert_eq!(
        world.liquids(),
        &liquids,
        "a frame's pass leaves the liquids to the step"
    );
    world.draw_again(&tables, &view);
    let before = liquids.clone();
    liquids.step(tables.trig);
    assert_ne!(liquids, before, "the liquids' animation moves");
    assert_eq!(world.liquids(), &liquids);
    assert_eq!(covered(&world, 0), Some(2), "two passes over the instances");
}
