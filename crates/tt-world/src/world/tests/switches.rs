use tt_formats::era::EraNumber;
use tt_formats::level::{TriggerAction, TriggerCondition};

use super::triggers::{alias, does, trigger, when};
use super::*;
use crate::object::{Switch, SwitchMode, Transmitter};

/// A switch record of `mode` whose time is `time` steps.
fn switch_of(mode: u8, time: u16) -> Vec<u8> {
    let mut record = switch(0, [2 * ONE, 0, 3 * ONE], 1);
    record[29] = mode;
    record[32..34].copy_from_slice(&time.to_le_bytes());
    record
}

fn switches(world: &World) -> Vec<(bool, u16)> {
    let state = |object: &Object| match object.kind() {
        Kind::Switch(switch) => Some((switch.on, switch.count)),
        _ => None,
    };
    world.objects().iter().filter_map(state).collect()
}

#[test]
fn a_pressed_switch_turns_on_by_its_mode_and_condition_46_reads_it() {
    let pack = Pack::new(&[]);
    let records = [switch_of(0, 3), switch_of(1, 3), switch_of(2, 3)];
    let records: Vec<&[u8]> = records.iter().map(Vec::as_slice).collect();
    let mut world = world_of(map(|_, _| 0), &[(Array::Switches, &records)], &[], &pack).unwrap();
    let press_all = vec![
        does(TriggerAction::PressSwitch, &[0]),
        does(TriggerAction::PressSwitch, &[1]),
        does(TriggerAction::PressSwitch, &[2]),
    ];
    let triggers = [
        trigger(
            vec![when(TriggerCondition::SwitchOn, &[2])],
            vec![does(TriggerAction::AddToVariable, &[0, 1])],
        ),
        trigger(vec![], press_all),
    ];
    world.load_script(&triggers, &[alias(0), alias(1), alias(2)], &[]);
    let mut seen = Vec::new();
    for _ in 0..7 {
        world.step(&pack.tables());
        seen.push(switches(&world));
    }
    let on = |step: usize, switch: usize| seen[step][switch].0;
    assert_eq!(
        (0..7).map(|step| on(step, 0)).collect::<Vec<_>>(),
        [false, true, true, true, true, true, true],
        "once: the press of one step is taken on the next, for good"
    );
    assert_eq!(
        (0..7).map(|step| on(step, 1)).collect::<Vec<_>>(),
        [false, true, true, true, false, false, false],
        "a toggle: presses within its 3 steps are lost"
    );
    assert_eq!(
        (0..7).map(|step| on(step, 2)).collect::<Vec<_>>(),
        [false, true, true, true, true, false, true],
        "timed: on for its 3 steps, off on the step that finds the count at 0"
    );
    assert_eq!(
        world.script().variables()[0],
        5,
        "one for each step that began with it on"
    );
    assert_eq!(
        world
            .sounds()
            .iter()
            .map(|sound| sound.sample)
            .collect::<Vec<_>>(),
        [Sample::SWITCH_TURNS_ON]
    );
    let pictures: Vec<_> = world
        .objects()
        .iter()
        .map(|object| object.picture().map(|picture| picture.number))
        .collect();
    assert_eq!(
        pictures,
        [Some(86), Some(85), Some(86)],
        "kind 1 shows animation 85 while off and 86 while on"
    );
}

#[test]
fn a_switch_is_made_with_the_off_animation_of_its_kind_and_a_kind_above_4_has_none() {
    let pack = Pack::new(&[]);
    let at = [2 * ONE, 0, 3 * ONE];
    let records = [switch(0, at, 0), switch(0, at, 4)];
    let records: Vec<&[u8]> = records.iter().map(Vec::as_slice).collect();
    let mut world = world_of(map(|_, _| 0), &[(Array::Switches, &records)], &[], &pack).unwrap();
    let shown = |world: &World| -> Vec<_> {
        let of = |object: &Object| (object.picture().map(|picture| picture.number), object.frame());
        world.objects().iter().map(of).collect()
    };
    assert_eq!(shown(&world), [(Some(83), Some(606)), (Some(91), Some(618))]);
    for index in 0..2 {
        world.press_switch(index);
    }
    world.step(&pack.tables());
    assert_eq!(shown(&world), [(Some(84), Some(608)), (Some(92), Some(620))]);

    let Kind::Switch(switch) = world.objects()[0].kind() else {
        panic!("a switch");
    };
    let odd = crate::object::Switch { kind: 5, ..switch };
    assert_eq!(odd.picture(), None);
}

#[test]
fn a_switch_of_another_mode_keeps_its_press() {
    let mut switch = Switch {
        mode: SwitchMode::Other(3),
        kind: 0,
        on: false,
        pressed: true,
        time: 5,
        count: 0,
    };
    assert_eq!(switch.step(), None);
    assert!(switch.pressed && !switch.on);
}

#[test]
fn actions_48_and_49_on_a_switch_set_bits_of_its_mode() {
    let pack = Pack::new(&[]);
    let records = [switch_of(0, 3), switch_of(2, 3)];
    let records: Vec<&[u8]> = records.iter().map(Vec::as_slice).collect();
    let mut world = world_of(map(|_, _| 0), &[(Array::Switches, &records)], &[], &pack).unwrap();
    world.ask_gate(0, true);
    world.ask_gate(1, false);
    let modes: Vec<_> = world
        .objects()
        .iter()
        .filter_map(|object| match object.kind() {
            Kind::Switch(switch) => Some(switch.mode),
            _ => None,
        })
        .collect();
    assert_eq!(modes, [SwitchMode::Toggle, SwitchMode::Other(6)]);
    assert!(
        world.bit_4_clear(0) && world.bit_4_clear(1),
        "condition 45 holds for a switch whose mode has no bit 4"
    );
}

#[test]
fn commands_51_and_52_loosen_a_transmitter_and_make_it_fast_again() {
    let pack = Pack::new(&[]);
    let record = transmitter_or_receiver([2 * ONE, ONE, 4 * ONE], 0, 2);
    let mut world = world_of(
        map(|_, _| 0),
        &[(Array::TransmittersAndReceivers, &[&record])],
        &[],
        &pack,
    )
    .unwrap();
    let state = |world: &World| {
        let object = &world.objects()[0];
        let Kind::Transmitter(transmitter) = object.kind() else {
            panic!("a transmitter");
        };
        let flags = object.flags();
        (
            transmitter.loose,
            flags.contains(Flags::LOADED_BY_TANKS),
            flags.contains(Flags::ANCHORED),
        )
    };
    assert_eq!(state(&world), (false, false, true), "byte 25 of 0 leaves it fast");
    let triggers = [
        trigger(
            vec![when(TriggerCondition::VariableEquals, &[0, 1])],
            vec![does(TriggerAction::CloseObject, &[0])],
        ),
        trigger(
            vec![when(TriggerCondition::VariableAbove, &[0, 1])],
            vec![does(TriggerAction::OpenObject, &[0])],
        ),
        trigger(vec![], vec![does(TriggerAction::AddToVariable, &[0, 1])]),
    ];
    world.load_script(&triggers, &[alias(0)], &[]);
    world.step(&pack.tables());
    assert_eq!(state(&world), (true, true, false));
    assert_eq!(
        world
            .sounds()
            .iter()
            .map(|sound| sound.sample)
            .collect::<Vec<_>>(),
        [Sample::new(Bank::MODERN, 6)]
    );
    world.step(&pack.tables());
    assert_eq!(state(&world), (false, false, true));
    world.step(&pack.tables());
    assert_eq!(
        world.sounds(),
        [],
        "a transmitter that is fast already is left alone"
    );
}

#[test]
fn a_transmitter_that_starts_closed_starts_loose() {
    let pack = Pack::new(&[]);
    let mut record = transmitter_or_receiver([2 * ONE, ONE, 4 * ONE], 0, 1);
    record[25] = 1;
    let world = world_of(
        map(|_, _| 0),
        &[(Array::TransmittersAndReceivers, &[&record])],
        &[],
        &pack,
    )
    .unwrap();
    let loose = Transmitter {
        era: EraNumber::from(1),
        loose: true,
    };
    assert_eq!(world.objects()[0].kind(), Kind::Transmitter(loose));
}
