use super::machine::{WHEELS, pack, record, wide_map};
use super::*;
use crate::local::panel::{Group, PanelState};

/// A world of the keyboard player's crane and one part-o-matic of the player's, whose
/// strength is above its hopper's, and the part-o-matic's index.
fn falling(pack: &Pack) -> (World, usize) {
    let machine = record(0, 1, &[WHEELS]);
    let records: [&[u8]; 1] = [&machine];
    let crane = crane(40 * ONE, 40 * ONE, 0);
    let mut world = world_of(
        wide_map(),
        &[(Array::Cranes, &[&crane]), (Array::PartOMatics, &records)],
        &[player(0)],
        pack,
    )
    .unwrap();
    let index = (0..world.objects().len())
        .find(|index| matches!(world.objects()[*index].kind(), Kind::Machine(_)))
        .unwrap();
    let hopper = world.machine_at(index).unwrap().hopper.unwrap().index();
    world.sim.objects[hopper].strength = 1_000;
    world.sim.objects[index].strength = 3_000;
    (world, index)
}

#[test]
fn a_world_with_no_panel_steps_as_one_with_the_panel_shown_from_the_set_up() {
    let pack = pack();
    let (world, _) = falling(&pack);
    assert_eq!(
        world.panel(),
        PanelState {
            machine: true,
            ..PanelState::default()
        },
        "shown, group 0, the stock gauge for the level's part-o-matic"
    );
}

#[test]
fn the_radar_is_plotted_on_the_first_frame_with_the_panel_shown_and_then_every_second() {
    let pack = pack();
    let (mut shown, _) = falling(&pack);
    let mut hidden = shown.clone();
    hidden.switch_panel();
    let plotted = |world: &mut World| {
        (0..4)
            .map(|_| world.step_panel(None).dots.is_some())
            .collect::<Vec<_>>()
    };
    assert_eq!(plotted(&mut shown), [true, false, true, false]);
    assert_eq!(plotted(&mut hidden), [false; 4]);
    assert_eq!(
        hidden.panel().radar,
        PanelState::default().radar,
        "the clock stops"
    );
}

/// The original's gate on the panel being shown: the radar's plot watches each part-o-matic
/// a second time, so its warning's count runs down faster on the frames it redraws.
#[test]
fn the_panel_shown_watches_the_part_o_matics_again_as_the_radar_plots_them() {
    let pack = pack();
    let (mut shown, machine) = falling(&pack);
    let mut hidden = shown.clone();
    hidden.switch_panel();
    for world in [&mut shown, &mut hidden] {
        for _ in 0..10 {
            world.step_panel(None);
        }
        assert_eq!(
            world.objects()[machine].strength,
            1_000,
            "the watch runs either way"
        );
    }
    let warned = |world: &World| world.machine_at(machine).unwrap().warned;
    assert_eq!(warned(&hidden), 200 - 9, "once a frame after the warning");
    assert_eq!(
        warned(&shown),
        200 - 9 - 5,
        "and again on frames 1, 3, 5, 7 and 9"
    );
}

#[test]
fn a_group_pressed_is_shown_and_chosen_whether_the_panel_is_shown_or_not() {
    let pack = pack();
    let (mut world, _) = falling(&pack);
    world.switch_panel();
    let frame = world.step_panel(Group::new(2));
    assert_eq!(world.panel().group, Group::new(2).unwrap());
    assert!(
        frame.calls.iter().any(|(call, _)| *call == PanelCall::Refresh),
        "the choice tells the panel"
    );
}

/// With the panel shown, a flyer, the stock gauge in the lower part and the gauge marked to
/// draw, drawing the marked items clears the mark and drops the pointer's object.
#[test]
fn the_stock_gauge_drawn_drops_the_pointers_object_once_for_each_mark() {
    let pack = pack();
    let (mut world, machine) = falling(&pack);
    assert!(world.flyer(LOCAL_PLAYER).is_some());
    let object = ObjectNumber::new(machine);
    world.point_panel_at(object);
    world.step_panel(None);
    assert_eq!(world.pointed(), None, "the set-up marks the gauge");
    world.point_panel_at(object);
    world.step_panel(None);
    assert_eq!(world.pointed(), object, "the mark went");
    world.tell_panel(PanelCall::Stock(1));
    world.step_panel(None);
    assert_eq!(world.pointed(), None, "the stock told marks it again");
    world.point_panel_at(object);
    world.switch_panel();
    world.step_panel(None);
    assert_eq!(world.pointed(), object, "not with the panel hidden");
    world.switch_panel();
    world.step_panel(None);
    assert_eq!(world.pointed(), None, "the panel shown again marks it");
}
