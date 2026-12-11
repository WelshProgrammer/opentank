use tt_formats::level::{
    Action, Alias, Argument, ArgumentType, Condition, Mode, TankType, Trigger, TriggerAction,
    TriggerCondition,
};
use tt_formats::objects::{EngineNumber, Part, WheelNumber};

use super::weapons::{PER_TANK, TANK, armed};
use super::*;
use crate::drive::DriveFlags;
use crate::machine::Sheep;
use crate::object::NO_OBJECT;
use crate::order::{self, Order};
use crate::script::{Camera, ENDING_STEPS, MarkerRequest};
use crate::world::score::{Explosion, PopUp};

const EAST: [i32; 3] = [6 * ONE + ONE / 2, 0, 4 * ONE + ONE / 2];
const OTHER: usize = PER_TANK;

fn arguments(values: &[u32]) -> Vec<Argument> {
    let argument = |value: &u32| Argument {
        kind: ArgumentType::Number,
        value: *value,
    };
    values.iter().map(argument).collect()
}

pub(super) fn when(kind: TriggerCondition, values: &[u32]) -> Condition {
    Condition {
        negated: false,
        kind,
        arguments: arguments(values),
    }
}

fn unless(kind: TriggerCondition, values: &[u32]) -> Condition {
    Condition {
        negated: true,
        ..when(kind, values)
    }
}

pub(super) fn does(kind: TriggerAction, values: &[u32]) -> Action {
    Action {
        kind,
        arguments: arguments(values),
    }
}

pub(super) fn trigger(conditions: Vec<Condition>, actions: Vec<Action>) -> Trigger {
    Trigger {
        id: 0,
        mode: Mode::All,
        conditions,
        actions,
        second_actions: Vec::new(),
    }
}

pub(super) fn alias(object: usize) -> Alias {
    Alias {
        name: String::new(),
        number: u32::try_from(object).unwrap(),
    }
}

/// One trigger for each condition, which sets the flag of its place when it passes.
fn flag_each(conditions: Vec<Condition>) -> Vec<Trigger> {
    let flagged = |(place, condition)| trigger(vec![condition], vec![does(TriggerAction::SetFlag, &[place])]);
    (0..).zip(conditions).map(flagged).collect()
}

#[test]
fn triggers_run_in_order_past_those_switched_off_and_follow_jumps_until_a_stop() {
    let pack = Pack::round(&[]);
    let mut world = armed(&pack, &[]);
    let triggers = [
        trigger(
            vec![],
            vec![
                does(TriggerAction::SetVariable, &[0, 1]),
                does(TriggerAction::DisableTrigger, &[2]),
            ],
        ),
        trigger(vec![], vec![does(TriggerAction::Call, &[4])]),
        trigger(vec![], vec![does(TriggerAction::SetVariable, &[1, 99])]),
        trigger(
            vec![],
            vec![
                does(TriggerAction::AddToVariable, &[0, 10]),
                does(TriggerAction::StopTriggers, &[]),
                does(TriggerAction::AddToVariable, &[0, 1_000]),
            ],
        ),
        trigger(
            vec![],
            vec![
                does(TriggerAction::AddToVariable, &[0, 100]),
                does(TriggerAction::Return, &[]),
            ],
        ),
        trigger(vec![], vec![does(TriggerAction::SetVariable, &[2, 7])]),
    ];
    world.load_script(&triggers, &[], &[]);
    for _ in 0..2 {
        world.step(&pack.tables());
        assert_eq!(
            world.script().variables()[..3],
            [1_111, 0, 0],
            "0, 1, 4, back to 2, which is off, and 3, whose list runs to its end"
        );
        assert!(world.script().is_off(2));
    }
}

#[test]
fn a_run_comes_to_as_many_triggers_as_the_level_has_and_minus_1_is_one_of_them() {
    let pack = Pack::round(&[]);
    let mut world = armed(&pack, &[]);
    let triggers = [
        trigger(vec![], vec![does(TriggerAction::AddToVariable, &[0, 1])]),
        trigger(vec![], vec![does(TriggerAction::Return, &[])]),
        trigger(vec![], vec![does(TriggerAction::AddToVariable, &[1, 1])]),
        trigger(vec![], vec![]),
    ];
    world.load_script(&triggers, &[], &[]);
    world.step(&pack.tables());
    assert_eq!(
        world.script().variables()[..2],
        [2, 0],
        "0, 1, the place before the first, and 0 again"
    );

    world.load_script(
        &[trigger(
            vec![],
            vec![
                does(TriggerAction::Jump, &[9]),
                does(TriggerAction::AddToVariable, &[0, 1]),
            ],
        )],
        &[],
        &[],
    );
    world.step(&pack.tables());
    assert_eq!(
        world.script().variables()[0],
        1,
        "a place past the last ends the run"
    );
}

#[test]
fn conditions_all_hold_in_mode_1_and_any_in_mode_2_and_a_failure_runs_the_second_list() {
    let pack = Pack::round(&[]);
    let mut world = armed(&pack, &[]);
    let mixed = || {
        vec![
            when(TriggerCondition::FlagSet, &[0]),
            unless(TriggerCondition::FlagSet, &[0]),
        ]
    };
    let all = Trigger {
        second_actions: vec![does(TriggerAction::SetVariable, &[3, 2])],
        ..trigger(mixed(), vec![does(TriggerAction::SetVariable, &[3, 1])])
    };
    let any = Trigger {
        mode: Mode::Any,
        second_actions: vec![does(TriggerAction::SetVariable, &[4, 2])],
        ..trigger(mixed(), vec![does(TriggerAction::SetVariable, &[4, 1])])
    };
    world.load_script(&[all, any], &[], &[]);
    world.step(&pack.tables());
    assert_eq!(world.script().variables()[3..5], [2, 1]);
}

#[test]
fn an_alias_is_flagged_on_the_step_its_object_is_freed() {
    let pack = Pack::round(&[]);
    let mut world = armed(&pack, &[(HERE, 1)]);
    let triggers = [
        trigger(
            vec![when(TriggerCondition::ObjectDestroyed, &[0])],
            vec![does(TriggerAction::SetFlag, &[1])],
        ),
        trigger(
            vec![unless(TriggerCondition::FlagSet, &[5])],
            vec![
                does(TriggerAction::DestroyObject, &[0]),
                does(TriggerAction::SetFlag, &[5]),
            ],
        ),
    ];
    world.load_script(&triggers, &[alias(TANK)], &[]);
    world.step(&pack.tables());
    let script = world.script();
    assert_eq!((script.flags()[1], script.live_aliases()), (0, 1));
    assert!(world.objects()[TANK].flags().contains(Flags::DESTROYED));

    world.step(&pack.tables());
    let script = world.script();
    assert!(world.objects()[TANK].is_gone());
    assert_eq!((script.flags()[1], script.live_aliases()), (1, 0));
    assert_eq!(script.aliases()[0].object, NO_OBJECT);
}

#[test]
fn conditions_find_tanks_by_their_cell_their_owner_and_how_far_they_are() {
    let pack = Pack::round(&[]);
    let mut world = armed(&pack, &[(HERE, 1), (EAST, 1)]);
    let conditions = vec![
        when(TriggerCondition::ObjectInCell, &[0, 2, 2]),
        when(TriggerCondition::ObjectInCell, &[0, 3, 2]),
        when(TriggerCondition::PlayerTankInCell, &[1, 3, 2]),
        when(TriggerCondition::PlayerTankInCell, &[0, 3, 2]),
        when(TriggerCondition::RankAbove, &[0, 2, 2, 0]),
        unless(TriggerCondition::DestroyedOrUnowned, &[0]),
        when(TriggerCondition::ObjectOnGround, &[0]),
        when(TriggerCondition::ObjectNearPoint, &[0, 4, 4, 100]),
        when(TriggerCondition::ObjectNearPoint, &[0, 4, 4, 50]),
        when(TriggerCondition::ObjectOverRectangle, &[0, 0, 0, 20, 20]),
        when(TriggerCondition::ObjectOverRectangle, &[0, 10, 10, 12, 12]),
        when(TriggerCondition::ObjectLoaded, &[0]),
        when(TriggerCondition::NoFlyer, &[0]),
    ];
    world.load_script(&flag_each(conditions), &[alias(TANK), alias(OTHER)], &[]);
    for _ in 0..10 {
        world.step(&pack.tables());
    }
    assert_eq!(
        world.script().flags()[..13],
        [1, 0, 1, 0, 0, 1, 0, 1, 0, 1, 0, 0, 1],
        "a rank of 0 is not above 0, a tank on wheels that hover is never on the ground, half a \
         point each way is within 1 point and not within half, and a player with no crane has no \
         flyer"
    );
}

#[test]
fn orders_from_triggers_are_the_keyboard_players_and_due_on_the_next_step() {
    let pack = Pack::round(&[]);
    let mut world = armed(&pack, &[(HERE, 1), (EAST, 1)]);
    let triggers = [trigger(
        vec![],
        vec![
            does(TriggerAction::OrderMoveToPoint, &[0, 6, 4]),
            does(TriggerAction::OrderAttackObject, &[0, 1]),
            does(TriggerAction::OrderMoveToObject, &[0, 1]),
            does(TriggerAction::OrderUseItem, &[0]),
        ],
    )];
    world.load_script(&triggers, &[alias(TANK), alias(OTHER)], &[]);
    world.step(&pack.tables());
    let target = u16::try_from(OTHER).unwrap();
    let actions: Vec<order::Action> = world.sim.orders.due().iter().map(|order| order.action).collect();
    assert_eq!(
        actions,
        [
            order::Action::MoveToPlace {
                x: 6 * 256,
                z: 4 * 256,
                distance: 0
            },
            order::Action::AttackObject { target, ownerless: 0 },
            order::Action::MoveToObject { target, distance: 0 },
        ],
        "and the object of action 80 is on no tank"
    );
    let due = world.sim.orders.due().iter();
    assert!(
        due.clone()
            .all(|order| (order.player, order.object) == (CAMPAIGN_PLAYER, 0))
    );
}

#[test]
fn a_tank_beams_in_20_points_up_and_can_be_harmed_once_it_has_landed() {
    let pack = Pack::round(&[]);
    let mut world = armed(&pack, &[(HERE, 1), (EAST, 1)]);
    let kind = TankType {
        parts: vec![
            Part::Wheels(WheelNumber::try_from(0).unwrap()),
            Part::Engine(EngineNumber::try_from(0).unwrap()),
            Part::Radar(0),
        ],
    };
    let triggers = [
        trigger(
            vec![unless(TriggerCondition::FlagSet, &[0])],
            vec![
                does(TriggerAction::BeamTankIn, &[0, 1, 6, 5, 0]),
                does(TriggerAction::BeamTankIn, &[0, 1, 2, 6, 2]),
                does(TriggerAction::SetFlag, &[0]),
            ],
        ),
        trigger(
            vec![],
            vec![
                does(TriggerAction::CountFreeObjects, &[7]),
                does(TriggerAction::CountPlayerTanks, &[1, 8]),
            ],
        ),
    ];
    world.load_script(&triggers, &[], &[kind]);
    world.step(&pack.tables());
    let tank = 2 * PER_TANK;
    let made = &world.objects()[tank];
    assert_eq!((made.kind(), made.is_gone()), (Kind::Tank, false));
    assert_eq!(made.position().map(|value| value.0), [6 * ONE, 20 * ONE, 5 * ONE]);
    assert_eq!(
        made.owner(),
        Some(Player::new(1)),
        "the radar takes the action's player"
    );
    assert_eq!(made.parts().len(), 3);
    let numbers = [tank, tank + 1, tank + 2, tank + 3];
    assert!(
        numbers
            .iter()
            .all(|index| world.objects()[*index].flags().contains(Flags::INVULNERABLE))
    );
    let driver = world.driver(ObjectNumber::new(tank).unwrap()).unwrap();
    assert!(driver.beaming_in);
    assert!(
        driver
            .flags
            .contains(DriveFlags::SEARCHES_ON_THE_WAY | DriveFlags::WIDE_SEARCH)
    );
    assert_eq!((driver.wait, driver.landing_wait), (0, 0));
    let waiting = world.driver(ObjectNumber::new(tank + PER_TANK).unwrap()).unwrap();
    assert_eq!(
        (waiting.wait, waiting.landing_wait),
        (40, 40),
        "2 seconds in steps"
    );
    assert_eq!(
        world.script().variables()[7..9],
        [512 - 16, 3],
        "the room left and the tanks of player 1"
    );

    let landed = (0..400).find(|_| {
        world.step(&pack.tables());

        let driver = world.driver(ObjectNumber::new(tank).unwrap()).unwrap();
        !driver.beaming_in
    });
    assert!(
        landed.is_some_and(|steps| (155..=165).contains(&steps)),
        "an eighth of a point a step: {landed:?}"
    );
    assert!(
        numbers
            .iter()
            .all(|index| !world.objects()[*index].flags().contains(Flags::INVULNERABLE))
    );
}

#[test]
fn a_winner_freezes_the_crane_and_ends_the_level_101_steps_later() {
    let pack = Pack::new(&[]);
    let crane = crane(4 * ONE, 4 * ONE, 0);
    let mut world = world_of(map(|_, _| 0), &[(Array::Cranes, &[&crane])], &[player(0)], &pack).unwrap();
    let triggers = [
        trigger(
            vec![when(TriggerCondition::ClockEquals, &[1])],
            vec![
                does(TriggerAction::DeclareWinner, &[1]),
                does(TriggerAction::CameraFollowObject, &[0]),
            ],
        ),
        trigger(
            vec![when(TriggerCondition::FlagSet, &[3])],
            vec![does(TriggerAction::SetCraneControl, &[1])],
        ),
        trigger(
            vec![],
            vec![
                does(TriggerAction::StartClock, &[]),
                does(TriggerAction::AddToClock, &[1]),
            ],
        ),
    ];
    world.load_script(&triggers, &[alias(1)], &[]);
    for _ in 0..20 {
        world.step(&pack.tables());
        assert_eq!(world.script().winner(), None);
    }
    world.step(&pack.tables());
    let script = world.script();
    assert_eq!(
        script.clock(),
        (21, true),
        "the triggers count the clock themselves"
    );
    assert_eq!(script.winner(), Some(Player::new(1)));
    assert_eq!(script.camera(), Some(Camera::Object(1)));
    assert_eq!(
        script.ending().map(|ending| ending.steps_left),
        Some(ENDING_STEPS)
    );
    assert!(world.sim.cranes[0].frozen);
    world.give(Order {
        player: Player::new(0),
        object: 0,
        action: order::Action::MoveCrane {
            first: 100,
            second: 0,
        },
    });
    world.step(&pack.tables());
    world.step(&pack.tables());
    assert_eq!(world.sim.cranes[0].push, None, "a move order is dropped");

    for _ in 0..usize::from(ENDING_STEPS) - 2 {
        world.step(&pack.tables());
    }
    assert_eq!(
        world
            .script()
            .ending()
            .map(|ending| (ending.steps_left, ending.over)),
        Some((0, false))
    );
    world.step(&pack.tables());
    assert_eq!(world.script().ending().map(|ending| ending.over), Some(true));
}

#[test]
fn clearing_a_cell_destroys_its_boulders_at_rest_and_its_terrain_sprites() {
    let pack = Pack::new(&[]);
    let boulders = [
        placed(0, [5 * ONE, 0, 5 * ONE], [0, 0]),
        placed(0, [7 * ONE, 0, 5 * ONE], [0, 0]),
    ];
    let boulders: Vec<&[u8]> = boulders.iter().map(Vec::as_slice).collect();
    let sprites = [sprite(4, 5, 16), sprite(6, 5, 16)];
    let sprites: Vec<&[u8]> = sprites.iter().map(Vec::as_slice).collect();
    let arrays: [(Array, &[&[u8]]); 2] = [
        (Array::BouldersAndSheep, &boulders),
        (Array::TerrainSprites, &sprites),
    ];
    let mut world = world_of(map(|_, _| 0), &arrays, &[], &pack).unwrap();
    world.load_script(
        &[trigger(
            vec![unless(TriggerCondition::FlagSet, &[0])],
            vec![
                does(TriggerAction::ClearCell, &[2, 2]),
                does(TriggerAction::SetFlag, &[0]),
            ],
        )],
        &[],
        &[],
    );
    world.step(&pack.tables());
    let destroyed = |world: &World, index: usize| world.objects()[index].flags().contains(Flags::DESTROYED);
    assert_eq!([destroyed(&world, 0), destroyed(&world, 1)], [true, false]);
    assert_eq!(
        world.sprites().iter().map(Sprite::in_use).collect::<Vec<_>>(),
        [true, true],
        "the sprite's own step frees it"
    );
    world.step(&pack.tables());
    assert!(world.objects()[0].is_gone() && !world.objects()[1].is_gone());
    assert_eq!(
        world.sprites().iter().map(Sprite::in_use).collect::<Vec<_>>(),
        [false, true]
    );
}

#[test]
fn marker_requests_name_the_last_part_of_a_tank_and_any_other_object_itself() {
    let pack = Pack::round(&[]);
    let mut world = armed(&pack, &[(HERE, 1)]);
    let part = TANK + 1;
    let triggers = [trigger(
        vec![unless(TriggerCondition::FlagSet, &[0])],
        vec![
            does(TriggerAction::StartMarker, &[0, 7]),
            does(TriggerAction::StartMarker, &[1, 2]),
            does(TriggerAction::EndMarker, &[0]),
            does(TriggerAction::SetFlag, &[0]),
        ],
    )];
    world.load_script(&triggers, &[alias(TANK), alias(part)], &[]);
    world.step(&pack.tables());
    let last = u16::try_from(TANK + PER_TANK - 1).unwrap();
    assert_eq!(
        world.script().markers(),
        [
            MarkerRequest::Start {
                object: last,
                animation: 7
            },
            MarkerRequest::Start {
                object: u16::try_from(part).unwrap(),
                animation: 2
            },
            MarkerRequest::End { object: last },
        ]
    );
    let shown = |index: usize| world.objects()[index].marker().picture();
    assert_eq!(
        (shown(part), shown(usize::from(last))),
        (Some(35), None),
        "the first marker of animation 2, and none where the animation was ended"
    );
    world.step(&pack.tables());
    assert_eq!(world.script().markers(), [], "listed for one step");
}

#[test]
fn clearing_a_cell_takes_what_action_48_alone_has_named() {
    let pack = Pack::new(&[]);
    let boulders = [
        placed(0, [5 * ONE, 0, 5 * ONE], [0, 0]),
        placed(0, [4 * ONE, 0, 5 * ONE], [0, 0]),
        placed(0, [5 * ONE, 0, 4 * ONE], [0, 0]),
    ];
    let boulders: Vec<&[u8]> = boulders.iter().map(Vec::as_slice).collect();
    let arrays: [(Array, &[&[u8]]); 1] = [(Array::BouldersAndSheep, &boulders)];
    let mut world = world_of(map(|_, _| 0), &arrays, &[], &pack).unwrap();
    world.sim.objects[0].kind = Kind::Sheep(Sheep::default());
    world.sim.objects[1].kind = Kind::Sheep(Sheep::default());
    world.load_script(
        &[trigger(
            vec![unless(TriggerCondition::FlagSet, &[0])],
            vec![
                does(TriggerAction::OpenGate, &[0]),
                does(TriggerAction::OpenGate, &[1]),
                does(TriggerAction::CloseGate, &[1]),
                does(TriggerAction::CloseGate, &[2]),
                does(TriggerAction::ClearCell, &[2, 2]),
                does(TriggerAction::SetFlag, &[0]),
            ],
        )],
        &[alias(0), alias(1), alias(2)],
        &[],
    );
    world.step(&pack.tables());
    let destroyed = [0, 1, 2].map(|index| world.objects()[index].flags().contains(Flags::DESTROYED));
    assert_eq!(
        destroyed,
        [true, false, false],
        "a sheep with byte 0 at 1 goes; one at 5 and a boulder at 4 stay"
    );
}

#[test]
fn action_81_names_the_movie_due_after_a_win() {
    let pack = Pack::new(&[]);
    let mut world = world_of(map(|_, _| 0), &[], &[player(0)], &pack).unwrap();
    world.load_script(
        &[trigger(vec![], vec![does(TriggerAction::SetEraMovie, &[258])])],
        &[],
        &[],
    );
    assert_eq!(world.script().era_movie(), None);
    world.step(&pack.tables());
    assert_eq!(world.script().era_movie(), Some(2), "kept as a byte");
}

#[test]
fn action_84_takes_its_bank_and_sample_from_its_fourth_and_fifth_values() {
    let pack = Pack::new(&[]);
    let mut world = world_of(map(|_, _| 0), &[], &[player(0)], &pack).unwrap();
    let play = does(TriggerAction::PlaySample, &[1, 2, 3, 4, 64]);
    world.load_script(&[trigger(vec![], vec![play])], &[], &[]);
    world.step(&pack.tables());
    let heard = world.script().heard();
    assert_eq!(
        heard
            .iter()
            .map(|heard| (heard.bank, heard.sample))
            .collect::<Vec<_>>(),
        [(4, 64)]
    );
}

#[test]
fn conditions_70_and_72_test_the_rank_and_89_the_tanks_with_a_radar_on() {
    let pack = Pack::round(&[]);
    let mut world = armed(&pack, &[(HERE, 1), (EAST, 1)]);
    let conditions = vec![
        when(TriggerCondition::RankEquals, &[0, 2, 2, 0]),
        when(TriggerCondition::RankEquals, &[0, 2, 2, 1]),
        when(TriggerCondition::RankBelow, &[0, 2, 2, 0]),
        when(TriggerCondition::RankBelow, &[256, 2, 2, 1]),
        when(TriggerCondition::RankBelow, &[1, 2, 2, 1]),
        when(TriggerCondition::PlayerTankOverRectangle, &[0, 0, 0, 20, 20]),
        when(TriggerCondition::PlayerTankOverRectangle, &[0, 10, 10, 12, 12]),
        when(TriggerCondition::PlayerTankOverRectangle, &[1, 0, 0, 20, 20]),
        when(TriggerCondition::PlayerTankOverRectangle, &[2, 0, 0, 20, 20]),
        when(TriggerCondition::FlyerInCell, &[0, 2, 2]),
        unless(TriggerCondition::FlyerInCell, &[0, 2, 2]),
    ];
    world.load_script(&flag_each(conditions), &[alias(TANK), alias(OTHER)], &[]);
    world.step(&pack.tables());
    assert_eq!(
        world.script().flags()[..11],
        [1, 0, 0, 1, 0, 1, 0, 1, 0, 0, 1],
        "a rank of 0 equals 0 and is below 1, player 0 is the low byte of 256, the level has no \
         player 2, and a flyer is never filed in a cell"
    );
}

#[test]
fn actions_28_to_30_order_a_stop_a_stand_and_an_attack_on_a_place_in_world_units() {
    let pack = Pack::round(&[]);
    let mut world = armed(&pack, &[(HERE, 1), (EAST, 1)]);
    let (b, c) = (6 * 65_536 + 300, 4 * 65_536);
    let triggers = [trigger(
        vec![],
        vec![
            does(TriggerAction::OrderStop, &[65_536]),
            does(TriggerAction::OrderHold, &[0]),
            does(TriggerAction::OrderAttackPlace, &[0, b, c]),
            does(TriggerAction::OrderAttackPlace, &[0, 6, 4]),
        ],
    )];
    world.load_script(&triggers, &[alias(TANK), alias(OTHER)], &[]);
    world.step(&pack.tables());
    let height = world
        .map()
        .ground_at(Fixed(6 * ONE + 300), Fixed(4 * ONE))
        .height
        .0;
    let actions: Vec<order::Action> = world.sim.orders.due().iter().map(|order| order.action).collect();
    assert_eq!(
        actions,
        [
            order::Action::Stop,
            order::Action::Hold,
            order::Action::AttackPlace {
                x: 6 * 256 + 1,
                y: u16::try_from(height / 256).unwrap(),
                z: 4 * 256
            },
            order::Action::AttackPlace {
                x: 0,
                y: u16::try_from(world.map().ground_at(Fixed(6), Fixed(4)).height.0 / 256).unwrap(),
                z: 0
            },
        ],
        "the first value's low 16 bits name the alias, and whole map points go to the corner"
    );
    assert!(world.sim.orders.due().iter().all(|order| order.object == 0));
}

#[test]
fn action_77_adds_points_to_the_score_and_shows_them_when_asked() {
    let pack = Pack::round(&[]);
    let mut world = armed(&pack, &[(HERE, 1), (EAST, 1)]);
    let minus = (-100_i32).cast_unsigned();
    let triggers = [trigger(
        vec![],
        vec![
            does(TriggerAction::AddScore, &[9, 250, 3, 7, 4, 0]),
            does(TriggerAction::AddScore, &[9, minus, 3, 7, 4, 1]),
        ],
    )];
    world.load_script(&triggers, &[alias(TANK), alias(OTHER)], &[]);
    let before = world.score();
    world.step(&pack.tables());
    assert_eq!(world.score(), before + 150);
    let shown: Vec<PopUp> = world.pop_ups().copied().collect();
    assert_eq!(
        shown,
        [PopUp {
            explosion: Explosion::Medium,
            frame: 0,
            at: (Fixed(3 * ONE), Fixed(4 * ONE)),
            points: -100,
        }],
        "the second value at y is dropped"
    );
}

#[test]
fn actions_86_and_87_change_a_timer_by_steps_and_reach_the_variables_past_the_timers() {
    let pack = Pack::round(&[]);
    let mut world = armed(&pack, &[(HERE, 1), (EAST, 1)]);
    let triggers = [trigger(
        vec![],
        vec![
            does(TriggerAction::SetTimer, &[0, 10]),
            does(TriggerAction::SubtractFromTimer, &[0, 50]),
            does(TriggerAction::AddToTimer, &[256, 5]),
            does(TriggerAction::SubtractFromTimer, &[1, 5]),
            does(TriggerAction::AddToTimer, &[2, (-3_i32).cast_unsigned()]),
            does(TriggerAction::StartTimer, &[2]),
            does(TriggerAction::AddToTimer, &[18, 7]),
        ],
    )];
    world.load_script(&triggers, &[alias(TANK), alias(OTHER)], &[]);
    world.step(&pack.tables());
    let timers = world.script().timers();
    assert_eq!(
        [timers[0].left, timers[1].left, timers[2].left],
        [155, 0, -4],
        "below 0 becomes 0 for 86 alone, and a running timer below 0 counts on down"
    );
    assert_eq!(world.script().variables()[0], 7, "timer 18 is variable 0");
}
