//! Cheat mode in play: its two keys and each cheat on a small world.

use tt_formats::level::{Entry, TankType, TriggerAction, TriggerCondition};
use tt_formats::objects::{EngineNumber, Part, ProjectileNumber, WheelNumber};
use tt_formats::pickup::PickupType;

use super::dropped::{FUNNEL, HOPPER, MACHINE, RING, machine_world};
use super::triggers::{does, trigger, when};
use super::weapons::armed;
use super::*;
use crate::cheat_mode::{Cheat, CheatMode};
use crate::drive::power::{PowerUps, Timed};
use crate::local::keys::{KeyCode, Modifiers, Taken};
use crate::local::panel::PanelCall;
use crate::object::PartBits;
use crate::shot::Shot;

/// The keyboard player's tank and the other player's in [`machine_world`], and their parts.
const OURS: usize = 0;
const THEIRS: usize = 3;
const OUR_PARTS: [usize; 2] = [1, 2];
const THEIR_PARTS: [usize; 2] = [4, 5];

/// The middle of map point (6, 4), where the second tank of a world of two armed tanks stands.
const EAST: [i32; 3] = [6 * ONE + ONE / 2, 0, 4 * ONE + ONE / 2];

fn press(world: &mut World, pack: &Pack, code: KeyCode, modifiers: Modifiers) {
    world.key(Taken { code, modifiers }, &pack.tables());
}

/// Goes round to `cheat` with Shift and code 40, and makes it with code 43.
fn make(world: &mut World, pack: &Pack, cheat: Cheat) {
    press(world, pack, KeyCode::NextCheat, Modifiers::SHIFT);
    while world.cheat_mode().reached() != cheat {
        press(world, pack, KeyCode::NextCheat, Modifiers::SHIFT);
    }
    press(world, pack, KeyCode::Cheat, Modifiers::empty());
}

/// [`machine_world`] with the keyboard player's tank chosen.
fn chosen() -> (Pack, World) {
    let (pack, mut world) = machine_world(PickupType::SlowDown);
    world.local.selection.add(ObjectNumber::new(OURS).unwrap());
    (pack, world)
}

/// The same with cheat mode on.
fn cheating() -> (Pack, World) {
    let (pack, mut world) = chosen();
    world.turn_on_cheats();
    (pack, world)
}

fn strengths(world: &World, objects: &[usize]) -> Vec<i16> {
    objects
        .iter()
        .map(|index| world.objects()[*index].strength())
        .collect()
}

fn wear(world: &mut World, objects: &[usize]) {
    for index in objects {
        world.sim.objects[*index].strength = 10;
    }
}

fn line(world: &World) -> Option<String> {
    world.cheat_mode().line()
}

/// Whether sample `sample` of bank 4 has played at the world x and z of object `index`.
fn heard_at(world: &World, sample: Sample, index: usize) -> bool {
    let [x, _, z] = world.objects()[index].world.translation();
    samples_at(world).contains(&(sample.number, (Fixed(x), Fixed(z))))
}

#[test]
fn with_cheat_mode_off_the_two_keys_change_nothing() {
    let (pack, mut world) = chosen();
    wear(&mut world, &OUR_PARTS);
    let before = world.clone();
    for _ in 0..=Cheat::ALL.len() {
        press(&mut world, &pack, KeyCode::NextCheat, Modifiers::SHIFT);
        press(&mut world, &pack, KeyCode::Cheat, Modifiers::empty());
    }
    assert!(world == before, "the world is as it was");
    assert_eq!(line(&world), None);
}

#[test]
fn only_shift_with_40_moves_on_and_only_43_alone_makes_the_cheat() {
    let (pack, mut world) = cheating();
    assert_eq!(line(&world).as_deref(), Some(CheatMode::ENABLED));
    press(&mut world, &pack, KeyCode::NextCheat, Modifiers::empty());
    press(&mut world, &pack, KeyCode::NextCheat, Modifiers::CTRL);
    press(&mut world, &pack, KeyCode::Cheat, Modifiers::SHIFT);
    assert_eq!(line(&world).as_deref(), Some(CheatMode::ENABLED));
    assert_eq!(world.script().winner(), None);

    press(&mut world, &pack, KeyCode::NextCheat, Modifiers::SHIFT);
    assert_eq!(line(&world).as_deref(), Some("Instant Win"));
    press(&mut world, &pack, KeyCode::NextCheat, Modifiers::SHIFT);
    assert_eq!(line(&world).as_deref(), Some("Repair Tank"));
    steps(&mut world, &pack, usize::from(CheatMode::SHOWN_STEPS) - 1);
    assert_eq!(line(&world).as_deref(), Some("Repair Tank"));
    steps(&mut world, &pack, 1);
    assert_eq!(line(&world).as_deref(), Some(CheatMode::ENABLED));
}

#[test]
fn instant_win_has_the_keyboard_player_win() {
    let (pack, mut world) = cheating();
    make(&mut world, &pack, Cheat::InstantWin);
    assert_eq!(world.script().winner(), Some(LOCAL_PLAYER));
    assert_eq!(world.script().era_movie(), None, "the level asks for no movie");
}

#[test]
fn instant_win_asks_for_the_movie_the_levels_triggers_set_beside_the_players_win() {
    let (pack, mut world) = cheating();
    let never = || vec![when(TriggerCondition::FlagSet, &[1])];
    let lost = trigger(
        never(),
        vec![
            does(TriggerAction::DeclareWinner, &[1]),
            does(TriggerAction::SetEraMovie, &[7]),
        ],
    );
    let won = trigger(
        never(),
        vec![
            does(TriggerAction::DeclareWinner, &[0]),
            does(TriggerAction::DisableTrigger, &[1]),
            does(TriggerAction::SetEraMovie, &[3]),
        ],
    );
    world.load_script(&[lost, won], &[], &[]);
    world.step(&pack.tables());
    assert_eq!(
        (world.script().winner(), world.script().era_movie()),
        (None, None),
        "neither trigger passes"
    );
    make(&mut world, &pack, Cheat::InstantWin);
    assert_eq!(world.script().winner(), Some(LOCAL_PLAYER));
    assert_eq!(
        world.script().era_movie(),
        Some(3),
        "the movie beside the keyboard player's win"
    );
}

#[test]
fn repair_tank_mends_the_chosen_tank_and_repair_all_every_tank_of_the_player() {
    let (pack, mut world) = cheating();
    wear(&mut world, &[OUR_PARTS, THEIR_PARTS].concat());
    make(&mut world, &pack, Cheat::RepairTank);
    assert_eq!(strengths(&world, &OUR_PARTS), [FULL_STRENGTH; 2]);
    assert_eq!(strengths(&world, &THEIR_PARTS), [10; 2]);
    assert!(heard_at(&world, Sample::PICKUP_USED, OURS));
    assert_eq!(line(&world).as_deref(), Some("Repair Tank"));

    make(&mut world, &pack, Cheat::RepairAllTanks);
    assert_eq!(strengths(&world, &THEIR_PARTS), [10; 2], "the enemy's tank");
    world.own(ObjectNumber::new(THEIRS).unwrap(), LOCAL_PLAYER);
    wear(&mut world, &OUR_PARTS);
    make(&mut world, &pack, Cheat::RepairAllTanks);
    assert_eq!(
        strengths(&world, &[OUR_PARTS, THEIR_PARTS].concat()),
        [FULL_STRENGTH; 4],
        "chosen or not"
    );
    assert!(heard_at(&world, Sample::PICKUP_USED, THEIRS));
}

#[test]
fn promote_raises_every_tank_of_the_player_a_rank_at_a_time_to_5() {
    let (pack, mut world) = cheating();
    let rank = |world: &mut World, tank: usize| world.driver_at(tank).unwrap().rank.rank;
    make(&mut world, &pack, Cheat::PromoteAllTanks);
    assert_eq!(rank(&mut world, OURS), 1);
    for _ in 0..6 {
        make(&mut world, &pack, Cheat::PromoteAllTanks);
    }
    assert_eq!(rank(&mut world, OURS), 5);
    assert_eq!(rank(&mut world, THEIRS), 0);
    assert!(heard_at(&world, Sample::RANK_UP, OURS));
}

#[test]
fn power_up_and_shield_go_on_the_chosen_tank_as_their_pickups_do() {
    let (pack, mut world) = cheating();
    make(&mut world, &pack, Cheat::PowerUp);
    let power = world.driver_at(OURS).unwrap().power;
    assert_eq!(
        (power.bits, power.steps_left(Timed::PowerUp)),
        (PowerUps::POWER_UP, 400)
    );
    assert_eq!(world.objects()[OURS].shade_row(), Some(3));
    assert!(heard_at(&world, Sample::PICKUP_USED, OURS));
    assert_eq!(world.driver_at(THEIRS).unwrap().power.bits, PowerUps::empty());

    make(&mut world, &pack, Cheat::Shield);
    for part in OUR_PARTS {
        let marks = world.objects()[part].part_marks();
        assert!(marks.bits.contains(PartBits::SHIELDED), "part {part}");
        assert_eq!(marks.shield, 1_024);
    }
    for part in THEIR_PARTS {
        assert!(
            !world.objects()[part]
                .part_marks()
                .bits
                .contains(PartBits::SHIELDED)
        );
    }
}

#[test]
fn repair_part_o_matic_gives_each_piece_the_strength_of_its_type() {
    let (pack, mut world) = cheating();
    for piece in [HOPPER, RING, FUNNEL] {
        world.sim.objects[piece].type_number = tt_formats::objects::TypeNumber::new(700);
    }
    world.take_panel_calls();
    make(&mut world, &pack, Cheat::RepairPartOMatic);
    assert_eq!(
        strengths(&world, &[HOPPER, RING, FUNNEL, MACHINE]),
        [FULL_STRENGTH; 4]
    );
    assert!(
        world
            .take_panel_calls()
            .contains(&PanelCall::Hopper(FULL_STRENGTH))
    );
    let [x, _, z] = world.objects()[MACHINE].position();
    assert!(samples_at(&world).contains(&(Sample::MENDED_SILENT.number, (x, z))));
}

#[test]
fn infinite_resources_builds_with_no_stock_and_spends_none() {
    let (pack, mut world) = cheating();
    let part = Entry {
        unused_0: 0,
        class: 0,
        kind: 0,
        number: 0,
    };
    world.sim.lists[0] = vec![part; 4];
    world.change_machine(MACHINE, |record| record.progress = 400);
    world.step_machine(MACHINE, &pack.tables());
    assert_eq!(world.builds(), 0, "a stock of 0 builds nothing");

    make(&mut world, &pack, Cheat::InfiniteResources);
    assert_eq!(line(&world).as_deref(), Some("Toggle Inf. Resources ON"));
    world.step_machine(MACHINE, &pack.tables());
    let record = world.machine_at(MACHINE).unwrap();
    assert_eq!((world.builds(), record.stock, record.entry), (1, 0, 1));

    make(&mut world, &pack, Cheat::InfiniteResources);
    world.change_machine(MACHINE, |record| record.progress = 400);
    world.step_machine(MACHINE, &pack.tables());
    assert_eq!(world.builds(), 1, "off again");
}

#[test]
fn the_infinite_frenzy_holds_its_count_while_on_and_runs_down_once_off() {
    let (pack, mut world) = cheating();
    make(&mut world, &pack, Cheat::InfiniteFrenzy);
    let [x, _, z] = world.objects()[MACHINE].position();
    assert!(samples_at(&world).contains(&(Sample::FRENZY.number, (x, z))));
    let frenzy = |world: &World| {
        let record = world.machine_at(MACHINE).unwrap();
        (record.in_frenzy(), record.count, record.speed)
    };
    assert_eq!(frenzy(&world), (true, 360, 8));
    steps(&mut world, &pack, 400);
    assert_eq!(frenzy(&world), (true, 360, 8), "held");

    make(&mut world, &pack, Cheat::InfiniteFrenzy);
    assert_eq!(line(&world).as_deref(), Some("Toggle Part-o-Frenzy OFF"));
    steps(&mut world, &pack, 359);
    assert_eq!(frenzy(&world), (true, 1, 8));
    steps(&mut world, &pack, 1);
    assert_eq!(frenzy(&world), (false, 20, 8), "ended as any frenzy ends");
}

#[test]
fn with_beam_in_disabled_action_58_beams_no_tank_in() {
    let pack = Pack::round(&[]);
    let mut world = armed(&pack, &[(HERE, 1), (EAST, 1)]);
    let kind = TankType {
        parts: vec![
            Part::Wheels(WheelNumber::try_from(0).unwrap()),
            Part::Engine(EngineNumber::try_from(0).unwrap()),
            Part::Radar(0),
        ],
    };
    let beam = trigger(vec![], vec![does(TriggerAction::BeamTankIn, &[0, 1, 6, 5, 0])]);
    world.load_script(&[beam], &[], &[kind]);
    world.turn_on_cheats();
    let tanks = |world: &World| {
        let live = |object: &&Object| object.kind() == Kind::Tank && !object.is_gone();
        world.objects().iter().filter(live).count()
    };
    make(&mut world, &pack, Cheat::DisableBeamIn);
    assert_eq!(line(&world).as_deref(), Some("Toggle Beam-in ON"));
    world.step(&pack.tables());
    assert_eq!(tanks(&world), 2);

    make(&mut world, &pack, Cheat::DisableBeamIn);
    world.step(&pack.tables());
    assert_eq!(tanks(&world), 3, "beamed in once the switch is off");
}

/// What one shot of projectile 1 thrown by object `thrower` takes off object `target`, in a
/// world of the keyboard player's tank, objects 0 to 3, and player 1's, objects 4 to 7,
/// with `cheats` made.
fn loss(cheats: &[Cheat], thrower: usize, target: usize) -> i16 {
    let pack = Pack::round(&[]);
    let mut world = armed(&pack, &[(HERE, 1), (EAST, 1)]);
    world.turn_on_cheats();
    for cheat in cheats {
        make(&mut world, &pack, *cheat);
    }
    let shot = Shot {
        thrower: ObjectNumber::new(thrower),
        ..Shot::new(ProjectileNumber::new(1).unwrap())
    };
    let record = *pack.tables().projectiles.get(shot.number);
    let before = world.objects()[target].strength();
    world.damage(shot, &record, target, false, &pack.tables());
    before - world.objects()[target].strength()
}

#[test]
fn stronks_doubles_the_players_shots_babanks_the_enemys_hits_and_both_make_4_times() {
    const OUR_ENGINE: usize = 2;
    const OUR_WEAPON: usize = 3;
    const THEIR_ENGINE: usize = 6;
    const THEIR_WEAPON: usize = 7;
    let once = loss(&[], OUR_WEAPON, THEIR_ENGINE);
    assert!(once > 0);
    assert_eq!(loss(&[Cheat::Stronks], OUR_WEAPON, THEIR_ENGINE), 2 * once);
    assert_eq!(loss(&[Cheat::Babanks], OUR_WEAPON, THEIR_ENGINE), 2 * once);
    assert_eq!(
        loss(&[Cheat::Stronks, Cheat::Babanks], OUR_WEAPON, THEIR_ENGINE),
        4 * once
    );
    assert_eq!(
        loss(&[Cheat::Stronks, Cheat::Babanks], THEIR_WEAPON, OUR_ENGINE),
        once,
        "the enemy's shot on the player's tank"
    );
    assert_eq!(
        loss(&[Cheat::Babanks], THEIR_WEAPON, THEIR_ENGINE),
        2 * once,
        "any hit on the enemy"
    );
}

#[test]
fn a_load_keeps_the_worlds_cheat_mode_until_a_saved_one_is_put_back() {
    let (pack, mut world) = cheating();
    make(&mut world, &pack, Cheat::Babanks);
    let saved = (world.save(), *world.cheat_mode());
    let (_, mut fresh) = machine_world(PickupType::SlowDown);
    fresh.load(saved.0);
    assert!(!fresh.cheat_mode().is_on());
    fresh.set_cheat_mode(saved.1);
    assert_eq!(fresh.cheat_mode(), world.cheat_mode());
    assert_eq!(line(&fresh).as_deref(), Some("Babanks ON"));
}
