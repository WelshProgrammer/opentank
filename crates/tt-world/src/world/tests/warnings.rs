//! The warnings of ids the engine has no meaning for, and the debug lines of known ids that
//! do nothing.

use tt_formats::level::{
    Action, Argument, ArgumentType, Condition, Mode, Trigger, TriggerAction, TriggerCondition,
};
use tt_formats::testutil::{Logged, logged};

use super::weapons::armed;
use super::*;

fn number(value: u32) -> Argument {
    Argument {
        kind: ArgumentType::Number,
        value,
    }
}

fn trigger(conditions: Vec<Condition>, actions: Vec<Action>) -> Trigger {
    Trigger {
        id: 40,
        mode: Mode::Any,
        conditions,
        actions,
        second_actions: Vec::new(),
    }
}

fn warnings(logs: &[Logged]) -> Vec<&Logged> {
    logs.iter()
        .filter(|log| log.level == tracing::Level::WARN)
        .collect()
}

#[test]
fn an_unknown_action_is_warned_of_once_for_each_place_it_runs_from_and_play_goes_on_as_before() {
    let pack = Pack::round(&[]);
    let action_66 = Action {
        kind: TriggerAction::Action66,
        arguments: vec![number(5)],
    };
    let set = Action {
        kind: TriggerAction::SetVariable,
        arguments: vec![number(0), number(9)],
    };
    let triggers = [
        trigger(vec![], vec![set, action_66.clone()]),
        trigger(vec![], vec![action_66]),
    ];
    let mut plain = armed(&pack, &[]);
    let mut warned = armed(&pack, &[]);
    plain.load_script(&triggers[..1], &[], &[]);
    warned.load_script(&triggers, &[], &[]);
    let ((), logs) = logged(|| {
        for _ in 0..3 {
            warned.step(&pack.tables());
        }
    });
    for _ in 0..3 {
        plain.step(&pack.tables());
    }
    assert_eq!(warned.script().variables()[0], 9);
    assert_eq!(warned.objects(), plain.objects());
    let warnings = warnings(&logs);
    assert_eq!(warnings.len(), 2, "{warnings:#?}");
    assert_eq!(
        warnings[0].field("message"),
        Some("An unknown trigger action ID: 66 was called but is not implemented")
    );
    let fields =
        |at: usize| ["id", "trigger", "trigger_id", "list", "statement"].map(|name| warnings[at].field(name));
    assert_eq!(
        fields(0),
        [Some("66"), Some("0"), Some("40"), Some("First"), Some("1")]
    );
    assert_eq!(
        fields(1),
        [Some("66"), Some("1"), Some("40"), Some("First"), Some("0")]
    );
    assert!(
        warnings[0]
            .field("arguments")
            .is_some_and(|arguments| arguments.contains("value: 5"))
    );
}

#[test]
fn a_known_action_that_does_nothing_is_logged_at_debug_once_and_is_not_warned_of() {
    let pack = Pack::round(&[]);
    let read = Action {
        kind: TriggerAction::ReadObjectPosition,
        arguments: vec![number(0), number(1), number(2), number(3)],
    };
    let mut world = armed(&pack, &[]);
    world.load_script(&[trigger(vec![], vec![read])], &[], &[]);
    let ((), logs) = logged(|| {
        for _ in 0..3 {
            world.step(&pack.tables());
        }
    });
    assert!(warnings(&logs).is_empty(), "{logs:#?}");
    let debug: Vec<_> = logs
        .iter()
        .filter(|log| log.level == tracing::Level::DEBUG)
        .collect();
    assert_eq!(debug.len(), 1, "{debug:#?}");
    assert_eq!(
        debug[0].field("message"),
        Some("The trigger action ID: 76 (ReadObjectPosition) was called and does nothing")
    );
    assert_eq!(
        ["id", "name", "trigger", "trigger_id", "list", "statement"].map(|name| debug[0].field(name)),
        [
            Some("76"),
            Some("ReadObjectPosition"),
            Some("0"),
            Some("40"),
            Some("First"),
            Some("0")
        ]
    );
    assert!(
        debug[0]
            .field("arguments")
            .is_some_and(|arguments| arguments.contains("value: 3"))
    );
}

#[test]
fn an_unknown_condition_is_warned_of_with_its_negation_and_an_argument_of_type_7_as_the_script_loads() {
    let pack = Pack::round(&[]);
    let mut world = armed(&pack, &[]);
    let condition = Condition {
        negated: true,
        kind: TriggerCondition::Condition9,
        arguments: vec![Argument {
            kind: ArgumentType::Type7,
            value: 3,
        }],
    };
    let ((), logs) = logged(|| {
        world.load_script(&[trigger(vec![condition], vec![])], &[], &[]);
        world.step(&pack.tables());
        world.step(&pack.tables());
    });
    let warnings = warnings(&logs);
    assert_eq!(warnings.len(), 2, "{warnings:#?}");
    assert_eq!(
        warnings[0].field("message"),
        Some("An unknown trigger argument type ID: 7 was wanted but is not implemented")
    );
    assert_eq!(warnings[0].field("list"), Some("Conditions"));
    assert_eq!(warnings[0].field("argument"), Some("0"));
    assert_eq!(
        warnings[1].field("message"),
        Some("An unknown trigger condition ID: 9 was called but is not implemented")
    );
    assert_eq!(warnings[1].field("negated"), Some("true"));
}

#[test]
fn a_new_world_warns_again() {
    let pack = Pack::round(&[]);
    let action = Action {
        kind: TriggerAction::Other(200),
        arguments: Vec::new(),
    };
    let warned_in = |pack: &Pack| {
        let mut world = armed(pack, &[]);
        world.load_script(&[trigger(vec![], vec![action.clone()])], &[], &[]);
        let ((), logs) = logged(|| world.step(&pack.tables()));
        warnings(&logs).len()
    };
    assert_eq!([warned_in(&pack), warned_in(&pack)], [1, 1]);
}
