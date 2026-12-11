//! Runs the triggers of each of the 40 levels of a player's own image of the retail CD. The
//! tests are ignored unless asked for, and take the image from `OPENTANK_IMAGE`, the path of
//! an `.mds` descriptor or a `.cue` sheet:
//!
//! ```sh
//! OPENTANK_IMAGE=/path/to/TANKTICS.mds cargo test -p tt-world -- --ignored
//! ```
//!
//! Only counts of what the triggers name and do are asserted; no game data lives here.

mod common;

use std::collections::BTreeMap;

use common::{tables, worlds};
use tt_disc::testutil::real;
use tt_formats::level::TriggerAction;
use tt_world::drive::{DriveFlags, Driver};
use tt_world::script::MarkerRequest;
use tt_world::{GateBits, Kind, World};

/// How many aliases of the 40 levels name an object of each sort as the loader leaves it.
const ALIASES: [(&str, usize); 13] = [
    ("a boulder", 30),
    ("a crate", 27),
    ("a gate", 81),
    ("a part", 109),
    ("a part-o-matic", 31),
    ("a pickup", 82),
    ("a receiver", 63),
    ("a sheep", 39),
    ("a switch", 307),
    ("a tank", 206),
    ("a transmitter", 7),
    ("a wall", 1),
    ("the holder of array 18", 1),
];

fn sort(world: &World, number: u32) -> &'static str {
    let object = usize::try_from(number)
        .ok()
        .and_then(|index| world.objects().get(index));
    match object
        .filter(|object| !object.is_gone())
        .map(tt_world::Object::kind)
    {
        Some(Kind::Boulder(_)) => "a boulder",
        Some(Kind::Crate) => "a crate",
        Some(Kind::GateHolder(_)) => "a gate",
        Some(Kind::Part(_)) => "a part",
        Some(Kind::Machine(_)) => "a part-o-matic",
        Some(Kind::Pickup(_)) => "a pickup",
        Some(Kind::Sheep(_)) => "a sheep",
        Some(Kind::Switch(_)) => "a switch",
        Some(Kind::Tank) => "a tank",
        Some(Kind::Receiver(_)) => "a receiver",
        Some(Kind::Transmitter(_)) => "a transmitter",
        Some(Kind::Wall) => "a wall",
        Some(Kind::TurretHolder(_)) => "the holder of array 18",
        Some(_) => "another",
        None => "no object",
    }
}

#[test]
#[ignore = "needs OPENTANK_IMAGE"]
fn every_alias_names_an_object_of_a_kind_its_triggers_can_use() {
    let disc = tables();
    let worlds = worlds(&disc.tables());
    let levels = real::levels();
    let mut aliases: BTreeMap<&str, usize> = BTreeMap::new();
    let mut misnamed = Vec::new();
    for (number, (world, level)) in worlds.iter().zip(&levels).enumerate() {
        let named = |place: u32| {
            let alias = usize::try_from(place)
                .ok()
                .and_then(|place| level.aliases.get(place));
            alias.map_or("no alias", |alias| sort(world, alias.number))
        };
        for alias in &level.aliases {
            *aliases.entry(sort(world, alias.number)).or_default() += 1;
        }
        for trigger in &level.triggers {
            for action in trigger.actions.iter().chain(&trigger.second_actions) {
                let wanted = match action.kind {
                    TriggerAction::OrderAttackObject
                    | TriggerAction::OrderMoveToPoint
                    | TriggerAction::OrderMoveToObject => "a tank",
                    TriggerAction::OpenGate | TriggerAction::CloseGate => "a gate",
                    TriggerAction::PressSwitch => "a switch",
                    TriggerAction::OrderUseItem => "a transmitter",
                    _ => continue,
                };
                let found = named(
                    action
                        .arguments
                        .first()
                        .map_or(u32::MAX, |argument| argument.value),
                );
                if found != wanted {
                    misnamed.push((number, action.kind, found));
                }
            }
        }
    }
    assert_eq!(aliases.into_iter().collect::<Vec<_>>(), ALIASES);
    assert_eq!(misnamed, []);
}

/// What 3,000 steps of every level's triggers come to, with the first mouse button held on
/// one step in a hundred and nothing else at the controls.
#[derive(Debug, Default, PartialEq, Eq)]
struct Outcome {
    texts: usize,
    samples: usize,
    tanks_made: usize,
    gates_not_shut: usize,
    switches_on: usize,
    winners: usize,
    cameras: usize,
    markers_started: usize,
    markers_ended: usize,
    bubbles: usize,
    /// Steps a tank spends beaming in, and those of them with [`DriveFlags::WAITING`] set.
    beaming_in: usize,
    beaming_in_and_waiting: usize,
}

/// The driver of each live tank of `world`.
fn drivers(world: &World) -> impl Iterator<Item = &Driver> {
    let tanks = world
        .numbered()
        .filter(|(_, object)| object.kind() == Kind::Tank && !object.is_gone());
    tanks.filter_map(|(number, _)| world.driver(number))
}

/// [`TriggerAction::BeamTankIn`] beams a tank in with a wait in seconds, and a wait above 0
/// sets the drive's [`DriveFlags::WAITING`] as the tank is made and again when it lands.
/// Every use on the disc has a wait of 0.
#[test]
#[ignore = "needs OPENTANK_IMAGE"]
fn no_tank_that_beams_in_is_given_a_wait() {
    const WAIT: usize = 4;
    let levels = real::levels();
    let triggers = levels.iter().flat_map(|level| &level.triggers);
    let actions = triggers.flat_map(|trigger| trigger.actions.iter().chain(&trigger.second_actions));
    let waits: Vec<u32> = actions
        .filter(|action| action.kind == TriggerAction::BeamTankIn)
        .map(|action| action.arguments.get(WAIT).map_or(0, |argument| argument.value))
        .collect();
    let waiting = waits.iter().filter(|wait| **wait != 0).count();
    assert_eq!((waits.len(), waiting), (1_084, 0));
}

#[test]
#[ignore = "needs OPENTANK_IMAGE"]
fn the_triggers_of_every_level_run_for_3000_steps() {
    const STEPS: usize = 3_000;
    const CLICK_EVERY: usize = 100;
    let disc = tables();
    let tables = disc.tables();
    let levels = real::levels();
    let mut outcome = Outcome::default();
    for (mut world, level) in worlds(&tables).into_iter().zip(&levels) {
        let tanks = |world: &World| {
            let objects = world.objects().iter();
            objects.filter(|object| object.kind() == Kind::Tank).count()
        };
        world.open_ground(disc.wheels.records(), disc.engines.records());
        let before = tanks(&world);
        world.load_script(&level.triggers, &level.aliases, &level.tank_types);
        for step in 0..STEPS {
            world.hold_buttons(step % CLICK_EVERY == 0, false);
            world.step(&tables);
            outcome.texts += world.script().texts().len();
            outcome.samples += world.script().heard().len();
            for driver in drivers(&world).filter(|driver| driver.beaming_in) {
                outcome.beaming_in += 1;
                outcome.beaming_in_and_waiting += usize::from(driver.flags.contains(DriveFlags::WAITING));
            }
            for marker in world.script().markers() {
                match marker {
                    MarkerRequest::Start { .. } => outcome.markers_started += 1,
                    MarkerRequest::End { .. } => outcome.markers_ended += 1,
                }
            }
        }
        outcome.tanks_made += tanks(&world).saturating_sub(before);
        for object in world.objects().iter().filter(|object| !object.is_gone()) {
            match object.kind() {
                Kind::GateHolder(gate) if gate.bits != GateBits::SHUTS_SQUARE => outcome.gates_not_shut += 1,
                Kind::Switch(switch) if switch.on => outcome.switches_on += 1,
                Kind::BubbleHolder(_) => outcome.bubbles += 1,
                _ => {}
            }
        }
        outcome.winners += usize::from(world.script().winner().is_some());
        outcome.cameras += usize::from(world.script().camera().is_some());
    }
    let pinned = Outcome {
        texts: 109,
        samples: 44,
        tanks_made: 7,
        gates_not_shut: 15,
        switches_on: 4,
        winners: 5,
        cameras: 39,
        markers_started: 37,
        markers_ended: 162,
        bubbles: 167,
        beaming_in: 1_038,
        beaming_in_and_waiting: 0,
    };
    assert_eq!(outcome, pinned);
}

/// The turns back of the object at `index` of `world` along `axis` over `steps` steps of the
/// level's script, with the least and most it reaches along the axis after its first turn: a
/// turn is a change of the way it goes by more than half a map point.
fn turns_back(
    world: &mut World,
    tables: &tt_world::Tables<'_>,
    (index, axis): (usize, usize),
    steps: usize,
) -> (usize, i32, i32) {
    const HALF: i32 = 32_768;
    let along = |world: &World| world.objects()[index].position()[axis].0;
    let (mut turns, mut way, mut far) = (0, 0, along(world));
    let (mut least, mut most) = (i32::MAX, i32::MIN);
    for _ in 0..steps {
        world.step(tables);
        let at = along(world);
        if turns > 0 {
            least = least.min(at);
            most = most.max(at);
        }
        let moved = at - far;
        if moved.abs() > HALF {
            if way != 0 && moved.signum() != way {
                turns += 1;
            }
            way = moved.signum();
            far = at;
        } else if moved.signum() == way {
            far = at;
        }
    }
    (turns, least, most)
}

/// `patroltank01` and `patroltank02` of level 0 drive back and forth along z = 21 and x = 21
/// between two points. `ObjectInCell` holds once a tank is on the list of a cell of the
/// object grid, which its box puts it on half a map point before the cell's first point, and
/// the trigger's new move order ends the drive under way at once. So each turns back short of
/// both points, at about 4.5 and 9.5 for the first and 4.5 and 11.5 for the second.
#[test]
#[ignore = "needs OPENTANK_IMAGE"]
fn level_0_s_patrol_tanks_turn_back_short_of_each_point() {
    const PATROLS: [(usize, usize, (f64, f64)); 2] = [(58, 0, (4.0, 10.0)), (53, 2, (4.0, 12.0))];
    let disc = tables();
    let tables = disc.tables();
    let levels = real::levels();
    for (index, axis, (low, high)) in PATROLS {
        let mut world = worlds(&tables).swap_remove(0);
        world.open_ground(disc.wheels.records(), disc.engines.records());
        world.load_script(&levels[0].triggers, &levels[0].aliases, &levels[0].tank_types);
        let (turns, least, most) = turns_back(&mut world, &tables, (index, axis), 3_000);
        let points = |value: i32| f64::from(value) / 65_536.0;
        assert!(turns >= 4, "object {index} turned back {turns} times");
        assert!(
            low < points(least) && points(most) < high,
            "object {index} went from {} to {}",
            points(least),
            points(most)
        );
    }
}
