use super::weapons::{PER_TANK, armed_with};
use super::*;
use crate::animation::shared;
use crate::effect::{Effect, EffectNumber, Sort};
use crate::local::input::Buttons;
use crate::local::panel::{BarTank, Bars, Length, PanelCall};
use crate::object::{MarkerColour, TeamColour};
use crate::world::Dot;
use crate::world::pointer::Under;

const EAST: [i32; 3] = [9 * ONE + ONE / 2, 0, 4 * ONE + ONE / 2];
const PART_AT: [i32; 3] = [4 * ONE + ONE / 2, 0, 10 * ONE + ONE / 2];
const OPEN: (i32, i32) = (12 * ONE, 12 * ONE);

/// The level's objects in the order they are made: the loose part, the crane's carrier,
/// flyer and magnet with one number passed over, and the two tanks.
pub(super) const PART: usize = 0;
pub(super) const TANK: usize = 5;
pub(super) const OTHER: usize = TANK + PER_TANK;

/// The nearest and the farthest a tank of these tests fires, in 256ths of a map point.
const RANGES: (u16, u16) = (512, 1_024);

pub(super) const BOXES: [(u16, [i16; 3], [i16; 3]); 2] = [
    (349, [-300, -100, -300], [300, 150, 300]),
    (348, [-50, -220, -60], [50, 30, 60]),
];

/// Two tanks, of the keyboard player and of player 1, a loose part, and the keyboard
/// player's crane over open ground. Gives the world and the flyer's place in its list.
pub(super) fn pointed(pack: &Pack) -> (World, usize) {
    let crane = crane(OPEN.0, OPEN.1, 0);
    let part = loose_part(Flags::HITS, PART_AT, [0; 3], 0, 0);
    let others: [(Array, &[&[u8]]); 2] = [(Array::LooseParts, &[&part]), (Array::Cranes, &[&crane])];
    let mut world = armed_with(map(|_, _| 0), pack, &[(HERE, 3), (EAST, 3)], &[], &others);
    for tank in [TANK, OTHER] {
        world.beam_in(ObjectNumber::new(tank).unwrap());
        world.driver_at(tank).unwrap().ranges = RANGES;
    }
    let flyer = world.sim.cranes[0].flyer.index();
    assert_eq!(world.objects()[TANK].kind(), Kind::Tank);
    (world, flyer)
}

/// Puts the flyer over the x and z of `place`.
pub(super) fn fly_to(world: &mut World, flyer: usize, place: [i32; 3]) {
    let [_, y, _] = world.sim.objects[flyer].world.translation();
    world.sim.objects[flyer].world = world.sim.objects[flyer]
        .world
        .with_translation([place[0], y, place[2]]);
}

pub(super) fn marker(world: &World) -> &Effect {
    world.effects().get(world.local.pointer.marker.unwrap()).unwrap()
}

fn ring(world: &World) -> Vec<&Effect> {
    let piece = |number: &EffectNumber| world.effects().get(*number).unwrap();
    world.local.pointer.ring.iter().map(piece).collect()
}

#[test]
fn the_set_up_makes_a_hidden_marker_and_a_hidden_ring_before_the_level() {
    let pack = Pack::round(&BOXES);
    let (world, _) = pointed(&pack);
    let made = marker(&world);
    assert_eq!((made.model, made.hidden, made.made), (663, true, 0));
    assert!(matches!(made.sort, Sort::Marker { kind: 0, .. }));
    assert_eq!(made.animation.number(), Some(shared::POINTER_MARKER));
    let pieces = ring(&world);
    assert_eq!(pieces.len(), 40);
    for piece in &pieces {
        assert_eq!((piece.model, piece.drawing), (979, 24_585));
        assert!(piece.hidden && piece.no_shadow);
    }
    let last = pieces.iter().map(|piece| piece.made).max();
    assert_eq!(last, Some(40), "the 41 instances made first");
    assert_eq!(
        world.objects()[PART].made,
        41,
        "the level's first object comes next"
    );
}

#[test]
fn the_marker_shows_over_a_tank_of_the_keyboard_player_which_is_marked_and_ringed() {
    let pack = Pack::round(&BOXES);
    let (mut world, flyer) = pointed(&pack);
    let tables = pack.tables();
    world.step_pointer(Buttons::empty(), &tables);
    assert!(marker(&world).hidden, "open ground");
    assert_eq!(
        marker(&world).position(),
        [OPEN.0 / 2, 0, OPEN.1 / 2],
        "half way to the ground under the flyer"
    );
    assert!(ring(&world).iter().all(|piece| piece.hidden));

    fly_to(&mut world, flyer, HERE);
    assert_eq!(world.under(flyer), Under::Object(TANK));
    world.step_pointer(Buttons::empty(), &tables);
    let shown = marker(&world);
    assert!(!shown.hidden);
    assert_eq!(shown.animation.number(), Some(shared::SIGN_OWN_TANK));
    assert!(matches!(shown.sort, Sort::Marker { kind: 1, .. }));
    assert_eq!(shown.colour, Some(TeamColour::Marker(MarkerColour::Green)));
    let rows = |world: &World| -> Vec<_> {
        (TANK..TANK + PER_TANK)
            .map(|index| world.objects()[index].shade_row())
            .collect()
    };
    assert_eq!(rows(&world), [Some(5); PER_TANK], "the tank and its parts");
    assert!(!world.objects()[TANK].flags().contains(Flags::HIGHLIGHTED));

    let tank = world.objects()[TANK].world.translation();
    let reach = |piece: &Effect| {
        let [x, _, z] = piece.position();
        f64::from(x - tank[0]).hypot(f64::from(z - tank[2]))
    };
    let (nearest, farthest) = (f64::from(RANGES.0) * 256.0, f64::from(RANGES.1) * 256.0);
    let pieces = ring(&world);
    for piece in &pieces {
        assert!(!piece.hidden);
        assert_eq!((piece.ambient, piece.position()[1]), (8, 32_768));
        let reach = reach(piece);
        assert!(
            (nearest - 2.0..=farthest + 2.0).contains(&reach),
            "{reach} lies between the ranges"
        );
    }
    let middle = f64::midpoint(nearest, farthest);
    assert!(
        (reach(pieces[0]) - middle).abs() < 2.0,
        "the angle b starts at 0, so the first step lays the ring half way"
    );
    assert_ne!(pieces[0].position(), pieces[1].position());
    assert_eq!(
        (world.local.pointer.turn, world.local.pointer.breath),
        (40 * 102 + 250, 125)
    );

    world.step_pointer(Buttons::empty(), &tables);
    assert!(
        world.objects()[TANK].flags().contains(Flags::HIGHLIGHTED),
        "a marked object pulses from the next step"
    );
    assert_eq!(rows(&world), [Some(5); PER_TANK]);
}

#[test]
fn the_marker_hides_and_the_ring_fades_over_24_steps_once_the_flyer_leaves_the_tank() {
    let pack = Pack::round(&BOXES);
    let (mut world, flyer) = pointed(&pack);
    let tables = pack.tables();
    fly_to(&mut world, flyer, HERE);
    world.step_pointer(Buttons::empty(), &tables);

    fly_to(&mut world, flyer, PART_AT);
    assert!(matches!(world.under(flyer), Under::Object(PART)));
    world.step_pointer(Buttons::empty(), &tables);
    assert!(
        !marker(&world).hidden,
        "over a loose part the marker stays as it was"
    );
    assert_eq!(world.objects()[TANK].shade_row(), Some(0), "the tank is unmarked");
    assert_eq!(world.local.pointer.marked, None);

    fly_to(&mut world, flyer, EAST);
    world.step_pointer(Buttons::empty(), &tables);
    assert!(marker(&world).hidden, "over another player's tank");
    assert_eq!(world.local.pointer.marked, Some(OTHER), "which is remembered");
    assert_eq!(world.objects()[OTHER].shade_row(), None);
    world.step_pointer(Buttons::empty(), &tables);
    assert!(world.objects()[OTHER].flags().contains(Flags::HIGHLIGHTED));
    assert_eq!(world.objects()[OTHER].shade_row(), Some(0));

    let levels: Vec<_> = (0..22)
        .map(|_| {
            world.step_pointer(Buttons::empty(), &tables);
            let pieces = ring(&world);
            (pieces[0].ambient, pieces[0].hidden)
        })
        .collect();
    assert_eq!(levels[0], (4, false), "8 over the tank, and 4 steps since");
    assert_eq!(
        levels[18..],
        [(-14, false), (-15, false), (-16, true), (-16, true)]
    );
    assert_eq!(world.local.pointer.kept, None);

    world.destroy(OTHER);
    world.sweep(&tables);
    world.step_pointer(Buttons::empty(), &tables);
    assert_eq!(
        world.local.pointer.marked, None,
        "an object freed as the step ended is forgotten"
    );
}

#[test]
fn a_tank_nobody_owns_hides_the_marker_and_is_not_remembered() {
    let pack = Pack::round(&BOXES);
    let (mut world, flyer) = pointed(&pack);
    let tables = pack.tables();
    fly_to(&mut world, flyer, HERE);
    world.step_pointer(Buttons::empty(), &tables);
    assert!(!marker(&world).hidden);

    world.sim.objects[OTHER].owner = None;
    fly_to(&mut world, flyer, EAST);
    world.step_pointer(Buttons::empty(), &tables);
    assert!(marker(&world).hidden, "owner 255 is never the flyer's player");
    assert_eq!(
        world.local.pointer.marked, None,
        "only a tank of another player is"
    );
}

#[test]
fn the_pointers_object_follows_the_crane_over_an_own_tank_a_part_and_open_ground() {
    let pack = Pack::round(&BOXES);
    let (mut world, flyer) = pointed(&pack);
    let tables = pack.tables();
    world.take_panel_calls();
    fly_to(&mut world, flyer, HERE);
    world.step_pointer(Buttons::empty(), &tables);
    assert_eq!(world.pointed(), ObjectNumber::new(TANK));
    assert_eq!(world.take_panel_calls(), [PanelCall::Refresh]);
    world.step_pointer(Buttons::empty(), &tables);
    assert_eq!(world.take_panel_calls(), [], "the same object tells nothing");

    fly_to(&mut world, flyer, PART_AT);
    world.step_pointer(Buttons::empty(), &tables);
    assert_eq!(world.pointed(), ObjectNumber::new(PART));
    assert_eq!(world.take_panel_calls(), [PanelCall::Picked]);

    fly_to(&mut world, flyer, [OPEN.0, 0, OPEN.1]);
    world.step_pointer(Buttons::empty(), &tables);
    assert_eq!(world.pointed(), None, "dropped on leaving the part");
    assert_eq!(world.take_panel_calls(), [PanelCall::Refresh]);
    world.step_pointer(Buttons::empty(), &tables);
    assert_eq!(world.take_panel_calls(), [], "once");
}

#[test]
fn a_tank_dropped_from_the_selection_comes_back_as_the_pointers_object_from_open_ground() {
    let pack = Pack::round(&BOXES);
    let (mut world, _) = pointed(&pack);
    let tank = ObjectNumber::new(TANK).unwrap();
    world.choose_tank(tank);
    assert_eq!(world.pointed(), Some(tank));
    assert!(world.pointed_is_chosen());
    world.take_panel_calls();
    world.drop_chosen(tank);
    assert_eq!(world.pointed(), None);
    assert_eq!(world.take_panel_calls(), [PanelCall::Refresh]);
    world.point_panel_at(None);
    assert_eq!(world.pointed(), Some(tank), "the one before still holds it");
    assert_eq!(world.take_panel_calls(), [PanelCall::Refresh]);
}

#[test]
fn the_object_before_is_forgotten_once_freed() {
    let pack = Pack::round(&BOXES);
    let (mut world, _) = pointed(&pack);
    let tables = pack.tables();
    world.point_panel_at(ObjectNumber::new(PART));
    world.point_panel_at(ObjectNumber::new(TANK));
    world.destroy(PART);
    world.sweep(&tables);
    world.forget_freed_pointed();
    world.take_panel_calls();
    world.point_panel_at(None);
    assert_eq!(world.pointed(), None, "the freed part does not come back");
    world.clear_pointed();
    assert_eq!(world.take_panel_calls(), [PanelCall::Refresh]);
}

#[test]
fn a_tanks_bars_are_its_parts_and_a_parts_its_own_strength() {
    let pack = Pack::round(&BOXES);
    let (mut world, _) = pointed(&pack);
    let tables = pack.tables();
    world.point_panel_at(ObjectNumber::new(PART));
    world.sim.objects[PART].strength = 300;
    assert_eq!(world.bars(tables.eras), Some(Bars::One(Length::OutOf1024(300))));
    assert_eq!(world.bar_tank(), None);

    world.point_panel_at(ObjectNumber::new(TANK));
    let parts: Vec<_> = world.objects()[TANK].parts().to_vec();
    let Some(Bars::Parts(bars)) = world.bars(tables.eras) else {
        panic!("a tank gives a bar for each part");
    };
    assert_eq!(bars.len(), parts.len());
    for (bar, part) in bars.iter().zip(&parts) {
        assert_eq!(bar.strength, world.objects()[part.index()].strength);
        assert!(!bar.halved, "a tough game's bars are full length");
    }
    world.sim.setting = Setting::Standard;
    let halved = |world: &World| {
        let Some(Bars::Parts(bars)) = world.bars(tables.eras) else {
            panic!("a tank gives a bar for each part");
        };
        bars.iter().map(|bar| bar.halved).collect::<Vec<_>>()
    };
    assert_eq!(
        halved(&world),
        [false; 3],
        "a standard game's for the keyboard player's era"
    );
    let own = world.sim.player_eras[LOCAL_PLAYER.index()];
    world.sim.player_eras[LOCAL_PLAYER.index()] = Some(tt_formats::era::EraSet::Future);
    assert_eq!(halved(&world), [true; 3], "and half length for another era");
    world.sim.player_eras[LOCAL_PLAYER.index()] = own;
    world.sim.setting = Setting::Tough;
    assert_eq!(
        world.bar_tank(),
        Some(BarTank::Owned(6)),
        "beamed in onto chain 6"
    );
    world.point_panel_at(ObjectNumber::new(OTHER));
    assert_eq!(
        world.bar_tank(),
        Some(BarTank::Owned(u8::MAX)),
        "another player's with no radar"
    );
    world.sim.objects[OTHER].owner = None;
    assert_eq!(world.bar_tank(), Some(BarTank::Nobodys));
}

#[test]
fn the_radar_plots_the_tanks_blinks_the_chosen_and_sounds_a_tank_beaming_in() {
    let pack = Pack::round(&BOXES);
    let (mut world, _) = pointed(&pack);
    let tank = ObjectNumber::new(TANK).unwrap();
    world.choose_tank(tank);
    world.driver_at(OTHER).unwrap().beaming_in = true;
    world.take_warnings();
    let numbers = |dots: Vec<Dot>| dots.iter().map(|dot| dot.kind.number()).collect::<Vec<_>>();
    let first = world.radar_dots();
    assert_eq!(numbers(first.clone()), [0, 22, 0], "chain 6 gives the owner");
    assert_eq!((first[0].x, first[0].z), (4, 4));
    assert_eq!(world.take_warnings().len(), 1, "sample 49 at a count of 0");
    assert_eq!(numbers(world.radar_dots()), [0, 23, 32], "the chosen blink");
    assert_eq!(world.take_warnings().len(), 0);
}

#[test]
fn the_window_shows_a_part_in_one_box_and_a_tanks_parts_up_the_column() {
    let pack = Pack::round(&BOXES);
    let (mut world, _) = pointed(&pack);
    let tables = pack.tables();
    assert_eq!(world.window_models(), None, "nothing pointed at");
    world.point_panel_at(ObjectNumber::new(PART));
    let part = world.window_models().unwrap();
    assert!(!part.tall);
    assert_eq!(part.models.len(), 1);
    assert_eq!(
        (part.models[0].top, part.models[0].model),
        (160, world.objects()[PART].model().unwrap())
    );

    world.point_panel_at(ObjectNumber::new(TANK));
    let tank = world.window_models().unwrap();
    let parts = world.objects()[TANK].parts().to_vec();
    assert_eq!(tank.models.len(), parts.len());
    for ((rank, shown), part) in (1..).zip(&tank.models).zip(&parts) {
        assert_eq!(shown.top, 182 - 18 * rank);
        assert_eq!(Some(shown.model), world.objects()[part.index()].model());
        let radar = matches!(world.objects()[part.index()].kind(), Kind::Part(part) if part.kind() == tt_formats::objects::PartKind::Radar);
        let colour = radar.then_some(TeamColour::Entry(0));
        assert_eq!(shown.colour, colour, "a radar takes slot 6's colour, 0");
    }

    world.destroy(TANK);
    world.sweep(&tables);
    assert_eq!(world.window_models(), None, "freed as the step ended");
}
