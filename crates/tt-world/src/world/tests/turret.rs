use super::wreck::drawn;
use super::*;
use crate::object::{Side, TeamColour, TopBits, TurretHolder, TurretTop};
use crate::sound::Sample;

const TANK: usize = 0;
const HOLDER: usize = 4;
const BASE: usize = 5;
const MIDDLE: usize = 6;
const TOP: usize = 7;

/// The four objects of `Array::Turrets` on dry ground beside a tank of the keyboard player's, each
/// piece a box of a map point each way and a map point high.
fn turret(pack: &Pack) -> World {
    let mut world = super::liquids::tank_in(tt_formats::liquid::Liquid::Water, pack);
    world.sim.objects[TANK].owner = Some(CAMPAIGN_PLAYER);
    let bounds = Bounds {
        lowest: [-ONE, 0, -ONE].map(Fixed),
        highest: [ONE, ONE, ONE].map(Fixed),
    };
    let piece = |kind: Kind| Object {
        bounds,
        model_bounds: bounds,
        strength: 100,
        flags: Flags::NEW | Flags::INVULNERABLE,
        side: Side::Nobody,
        ..Object::new(kind, Pose::NEW)
    };
    let top = Object {
        hidden: true,
        ..piece(Kind::TurretTop(TurretTop::default()))
    };
    let pose = Pose {
        position: super::liquids::DRY.map(Fixed),
        ..Pose::NEW
    };
    let pieces = [piece(Kind::TurretBase), piece(Kind::TurretMiddle), top];
    world.make_turret(pose, pieces, &pack.trig).unwrap();
    world
}

fn top_of(world: &World) -> TurretTop {
    match world.objects()[TOP].kind() {
        Kind::TurretTop(state) => state,
        other => panic!("object {TOP} is {other:?}"),
    }
}

fn model(world: &World, index: usize) -> Option<u16> {
    world.objects()[index].model().map(TypeNumber::get)
}

fn shots(world: &World, number: u8) -> usize {
    let wanted = |object: &&Object| matches!(object.kind(), Kind::Shot(shot) if shot.number.get() == number);
    world
        .objects()
        .iter()
        .filter(|object| !object.gone)
        .filter(wanted)
        .count()
}

/// Opens the turret with trigger action 52 and steps it until the top piece is awake.
fn woken(pack: &Pack) -> World {
    let mut world = turret(pack);
    world.open_object(HOLDER, &pack.trig);
    while !top_of(&world).bits.contains(TopBits::AWAKE) {
        world.step(&pack.tables());
    }
    world
}

#[test]
fn a_turret_is_a_holder_with_three_pieces_stacked_on_it() {
    let pack = Pack::round(&[]);
    let before = super::liquids::tank_in(tt_formats::liquid::Liquid::Water, &pack)
        .sim
        .random;
    let world = turret(&pack);
    let record = TurretHolder {
        base: ObjectNumber::new(BASE),
        middle: ObjectNumber::new(MIDDLE),
        top: ObjectNumber::new(TOP),
    };
    assert_eq!(world.objects()[HOLDER].kind(), Kind::TurretHolder(record));
    let base = world.objects()[HOLDER].world.translation();
    assert_eq!(base, super::liquids::DRY, "the height is the record's as it is");
    let heights = [BASE, MIDDLE, TOP].map(|piece| world.objects()[piece].world.translation()[1] - base[1]);
    assert_eq!(heights, [0, ONE, 2 * ONE]);
    let bounds = world.objects()[HOLDER].bounds();
    assert_eq!(bounds.lowest.map(|part| part.0), [-ONE, 0, -ONE]);
    assert_eq!(bounds.highest.map(|part| part.0), [ONE, 3 * ONE, ONE]);
    for piece in [HOLDER, BASE, MIDDLE, TOP] {
        assert!(world.objects()[piece].flags.contains(Flags::INVULNERABLE));
    }
    assert!(world.objects()[TOP].hidden);
    assert_eq!(
        [model(&world, MIDDLE), model(&world, TOP)],
        [Some(965), Some(933)]
    );
    let state = top_of(&world);
    assert_eq!(world.sim.random, drawn(before, 6), "one number for each side gun");
    assert!(
        state
            .side_reloads
            .iter()
            .all(|wait| (35..=45).contains(wait) && wait % 2 == 1)
    );
    assert_eq!(state.bits, TopBits::from_bits_retain(TurretTop::MADE_OWNER));
    assert_eq!(
        world.objects()[HOLDER].pose.turn.y,
        0,
        "the record's turn replaces the 512"
    );
}

#[test]
fn open_object_opens_a_turret_and_its_last_frame_wakes_it() {
    let pack = Pack::round(&[]);
    let mut world = turret(&pack);
    for _ in 0..20 {
        world.step(&pack.tables());
    }
    assert_eq!(world.turret_pulse(), 4, "the colour goes round every 16 steps");
    assert_eq!(
        world.objects()[MIDDLE].colour(),
        Some(TeamColour::Pulse(3)),
        "the middle piece takes the place before the count moves on"
    );
    assert!(
        !top_of(&world).bits.contains(TopBits::AWAKE),
        "it sleeps until it is opened"
    );
    world.open_object(HOLDER, &pack.trig);
    assert!(!world.objects()[TOP].hidden);
    assert_eq!(
        world.sounds().last().map(|sound| sound.sample),
        Some(Sample::TURRET_OPENS)
    );
    let mut seen = Vec::new();
    for _ in 0..9 {
        world.step(&pack.tables());
        seen.push((model(&world, MIDDLE).unwrap(), model(&world, TOP).unwrap()));
    }
    assert_eq!(seen[0], (966, 934));
    assert_eq!(seen[6], (972, 940));
    assert_eq!(seen[7].1, 942, "the step that shows 941 wakes it with 942");
    assert_eq!(seen[7].0, 973);
    assert!(top_of(&world).bits.contains(TopBits::AWAKE));
    assert!(!world.objects()[TOP].flags.contains(Flags::INVULNERABLE));
    world.open_object(HOLDER, &pack.trig);
    assert_eq!(
        world.objects()[TOP].animation.number(),
        None,
        "an open turret is not opened again"
    );
}

#[test]
fn a_woken_turret_turns_to_the_keyboard_players_tank_and_fires() {
    let pack = Pack::round(&[]);
    let mut world = woken(&pack);
    let tables = pack.tables();
    let (mut main, mut side, mut speeds) = (0, 0, Vec::new());
    let (mut heard, mut own) = (false, None);
    for _ in 0..120 {
        world.step(&tables);
        own = own.or_else(|| {
            let shot = (0..world.objects().len()).find(|index| {
                matches!(world.objects()[*index].kind(), Kind::Shot(_)) && !world.objects()[*index].is_gone()
            })?;
            Some((
                world.shot_owner(shot),
                world.own_shot(HOLDER, shot),
                world.own_shot(TANK, shot),
            ))
        });
        main = main.max(shots(&world, 59));
        side = side.max(shots(&world, 60));
        for object in world.objects().iter().filter(|object| !object.is_gone()) {
            match object.kind() {
                Kind::Shot(shot) if shot.number.get() == 59 => {
                    assert_eq!(object.added_flags().bits(), 24_584);
                }
                Kind::Shot(shot) if shot.number.get() == 60 => {
                    assert_eq!(object.colour(), Some(TeamColour::Entry(66)));
                }
                _ => {}
            }
        }
        speeds.push(top_of(&world).speed);
        heard |= world
            .sounds()
            .iter()
            .any(|sound| sound.sample == Sample::TURRET_MAIN_GUN);
    }
    let state = top_of(&world);
    assert_eq!(
        world.objects()[TOP].pose.turn.y,
        state.bearing,
        "it ends on the bearing"
    );
    assert_eq!(state.speed, 0);
    assert_eq!(
        own,
        Some((Player::new(1), true, false)),
        "its shots are player 1's, which its holder is kept from and the tank is not"
    );
    assert!(
        speeds.iter().any(|speed| *speed >= 60),
        "it sped up on the way: {speeds:?}"
    );
    assert!(
        speeds
            .iter()
            .all(|speed| speed % 30 == 0 && (0..=180).contains(speed))
    );
    assert!(
        main > 0 && heard,
        "the main gun fired projectile 59 with sample 90"
    );
    assert!(side > 0, "a side gun fired projectile 60");

    world.sim.objects[TANK].owner = Some(Player::new(1));
    for _ in 0..30 {
        world.step(&tables);
    }
    assert_eq!(
        model(&world, TOP),
        Some(942),
        "with no tank to turn to it shows 942"
    );
}

#[test]
fn a_freed_turret_gives_its_numbers_back_from_the_bottom_piece_to_the_holder() {
    let pack = Pack::round(&[]);
    let mut world = turret(&pack);
    world.destroy(MIDDLE);
    world.sweep(&pack.tables());
    let numbers = [BASE, MIDDLE, TOP, HOLDER].map(|piece| ObjectNumber::new(piece).unwrap());
    assert_eq!(
        world.sim.free_numbers[world.sim.free_numbers.len() - 4..],
        numbers
    );
    assert!(
        [BASE, MIDDLE, TOP, HOLDER]
            .iter()
            .all(|piece| world.objects()[*piece].is_gone())
    );

    let mut world = woken(&pack);
    world.wreck(TOP, &pack.trig);
    world.destroy(HOLDER);
    world.sweep(&pack.tables());
    let numbers = [BASE, MIDDLE, HOLDER].map(|piece| ObjectNumber::new(piece).unwrap());
    assert_eq!(
        world.sim.free_numbers[world.sim.free_numbers.len() - 3..],
        numbers
    );
    assert!(
        !world.objects()[TOP].is_gone(),
        "a top piece that was let go stays"
    );
}

#[test]
fn a_destroyed_top_piece_is_let_go_and_flies_to_its_goal() {
    let pack = Pack::round(&[]);
    let mut world = woken(&pack);
    let at = world.objects()[TOP].world.translation();
    world.wreck(TOP, &pack.trig);
    let top = &world.objects()[TOP];
    assert_eq!(top.parent, None);
    assert_eq!(
        top.pose.position.map(|part| part.0),
        at,
        "it stays where it was in the world"
    );
    assert!(top.aloft && !top.flags.contains(Flags::DESTROYED));
    assert!(
        top.flags
            .contains(Flags::INVULNERABLE | Flags::NO_GRAVITY | Flags::LIMITED)
    );
    assert!(!top.flags.contains(Flags::HITS));
    assert!(
        matches!(world.objects()[HOLDER].kind(), Kind::TurretHolder(record) if record.top.is_none()),
        "the holder forgets it"
    );

    let mut world = woken(&pack);
    world.wreck(TOP, &pack.trig);
    let goal = [at[0] + 12 * ONE, 128 * ONE, at[2]];
    if let Kind::TurretTop(state) = &mut world.sim.objects[TOP].kind {
        state.goal = goal;
    }
    let random = world.sim.random.clone();
    world.step_top(TOP, &pack.trig);
    assert_eq!(
        world.objects()[TOP].velocity.map(|part| part.0),
        [0, 26_214, 0],
        "more than 96 map points below its goal's height it only climbs"
    );
    assert_ne!(world.sim.random, random, "12 map points off it throws sparks");
    assert!(!world.turret_top_arrived());
    if let Kind::TurretTop(state) = &mut world.sim.objects[TOP].kind {
        state.goal = [at[0] + 5 * ONE, at[1] + ONE, at[2]];
    }
    world.step_top(TOP, &pack.trig);
    assert_eq!(
        world.objects()[TOP].velocity.map(|part| part.0),
        [22_937, 26_214, 0]
    );
    assert!(top_of(&world).bits.contains(TopBits::NEAR));
    assert_eq!(
        world.sounds().last().map(|sound| sound.sample),
        Some(Sample::TURRET_TOP_COMES_NEAR)
    );
    if let Kind::TurretTop(state) = &mut world.sim.objects[TOP].kind {
        state.goal = [at[0] + 100, 0, at[2] - 100];
    }
    world.step_top(TOP, &pack.trig);
    assert!(world.turret_top_arrived(), "condition 83");
    assert!(world.objects()[TOP].flags.contains(Flags::HITS));
    assert_eq!(
        world.sounds().last().map(|sound| sound.sample),
        Some(Sample::TURRET_TOP_ARRIVES)
    );
    let angle = world.objects()[TOP].pose.turn.y;
    world.step_top(TOP, &pack.trig);
    assert_eq!(world.objects()[TOP].pose.turn.y, angle.wrapping_add(4_039));
    world.drop_turret_top();
    assert!(top_of(&world).bits.contains(TopBits::LET_FALL), "action 82");
    assert!(!world.objects()[TOP].flags.contains(Flags::NO_GRAVITY));
    world.step_top(TOP, &pack.trig);
    assert_eq!(
        world.objects()[TOP].pose.turn.y,
        angle.wrapping_add(4_039 + 4_073)
    );
}

#[test]
fn the_holder_can_be_under_the_crane_and_its_window_shows_the_top_piece() {
    let pack = Pack::round(&[]);
    let mut world = turret(&pack);
    world.sim.objects[TOP].model = TypeNumber::new(933);
    world.sim.objects[TOP].strength = 250;
    let holder = &world.objects()[HOLDER];
    assert!(holder.flags().contains(Flags::HITS) && holder.reaches.across.0 > 0 && holder.parent.is_none());
    world.point_panel_at(ObjectNumber::new(HOLDER));
    let boxes = world.window_models().unwrap();
    assert!(boxes.tall);
    let shown: Vec<_> = boxes
        .models
        .iter()
        .map(|shown| (shown.top, shown.model.get()))
        .collect();
    assert_eq!(shown, [(120, 933)]);
    assert_eq!(
        world.bars(pack.tables().eras),
        Some(crate::local::panel::Bars::One(
            crate::local::panel::Length::Tenth(250)
        ))
    );
    world.sim.objects[TOP].gone = true;
    assert_eq!(world.window_models().unwrap().models, []);
}
