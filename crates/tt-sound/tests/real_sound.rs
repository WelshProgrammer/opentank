//! Plays the first steps of every level of a player's own image of the retail CD through
//! the sound, with no music. The test is ignored unless asked for, and takes the image
//! from `OPENTANK_IMAGE`, the path of an `.mds` descriptor or a `.cue` sheet:
//!
//! ```sh
//! OPENTANK_IMAGE=/path/to/TANKTICS.mds cargo test -p tt-sound -- --ignored
//! ```
//!
//! Only counts are pinned; no game data lives here.

mod common;

use std::collections::BTreeMap;
use std::ops::Range;

use tt_disc::testutil::real;
use tt_formats::Fixed;
use tt_formats::objects::Part;

use tt_sound::{Banks, Settings, Sounds};
use tt_world::local::input::Buttons;
use tt_world::sound::{Bank, Sample};
use tt_world::{Kind, LOCAL_PLAYER, World};

/// The steps each level is played for, 10 seconds of the game.
const STEPS: usize = 200;

/// The frames a step lasts at 20 steps a second.
const FRAMES_A_STEP: usize = 2_205;

/// The samples in banks 0 to 4.
const BANK_SIZES: [u8; 5] = [20, 21, 18, 24, 99];

/// The levels with a looping sound within hearing of the flyer, each loop playing through
/// every step.
const LEVELS_LOOPING: usize = 33;

/// The levels in which anything at all is heard: seven more play single sounds only.
const LEVELS_HEARD: usize = 40;

/// The looping sounds by bank and sample, each with the passes it played for over all the
/// levels: the part-o-matic's in the bank of its owner's era, the crane carrier's
/// ([`Sample::MODERN_CARRIER`] and [`Sample::FUTURE_CARRIER`]), those of the transmitters
/// and receivers, and [`Sample::BUBBLE_HOLDER`].
const LOOPS: [((u8, u8), u32); 12] = [
    ((0, 16), 2_200),
    ((1, 12), 1_200),
    ((1, 20), 1_200),
    ((2, 3), 1_200),
    ((2, 10), 1_200),
    ((2, 17), 1_200),
    ((3, 7), 1_200),
    ((3, 12), 800),
    ((3, 14), 1_200),
    ((3, 22), 1_200),
    ((4, 58), 1_600),
    ((4, 63), 2_000),
];

/// Where the keyboard player's flyer is, which stands in for the middle of the picture.
fn listener(world: &World) -> Option<(Fixed, Fixed)> {
    let flyer = world.flyer(LOCAL_PLAYER).filter(|flyer| !flyer.is_gone())?;
    let [x, _, z] = flyer.matrix().translation();
    Some((Fixed(x), Fixed(z)))
}

#[test]
#[ignore = "needs OPENTANK_IMAGE"]
fn every_level_sounds_through_its_first_steps() {
    let pack = real::pack();
    let banks = Banks::read(&pack).expect("the banks read");
    for (bank, size) in (0..).map(Bank).zip(BANK_SIZES) {
        assert!(
            banks.clip(Sample::new(bank, size - 1)).is_some(),
            "{bank:?} holds {size} samples"
        );
        assert!(
            banks.clip(Sample::new(bank, size)).is_none(),
            "{bank:?} holds {size} samples"
        );
    }
    assert!(
        banks.clip(Sample::new(Bank::FRONT_END, 0)).is_none(),
        "the sixth item is not loaded"
    );

    let read = common::tables();
    let tables = read.tables();
    let levels = real::levels();
    let mut heard = Vec::new();
    let mut kinds = BTreeMap::new();
    for (level, mut world) in levels.iter().zip(common::worlds(&tables)) {
        world.open_ground(read.wheels.records(), read.engines.records());
        world.load_script(&level.triggers, &level.aliases, &level.tank_types);
        let mut sounds = Sounds::new(banks.clone(), Settings::default());
        sounds.start_level(Some(level.header.era));
        let (mut loud, mut looping) = (0, 0);
        let mut frames = vec![[0; 2]; FRAMES_A_STEP];
        for _ in 0..STEPS {
            world.set_speaking(sounds.is_speaking());
            world.step_pointer(Buttons::empty(), &tables);
            world.step(&tables);
            sounds.pass((&world, tables.trig), listener(&world), false);
            sounds.fill(&mut frames, &mut (), &mut ());
            loud += usize::from(frames.iter().any(|frame| *frame != [0; 2]));
            let playing = sounds.loops().channels().iter();
            for channel in playing.filter(|channel| !channel.is_empty()) {
                looping += 1;
                let sample = channel.sample;
                *kinds.entry((sample.bank.0, sample.number)).or_insert(0_u32) += 1;
            }
        }
        heard.push((listener(&world).is_some(), loud, looping));
    }
    assert!(
        heard.iter().all(|(listener, ..)| *listener),
        "every level has a flyer"
    );
    let looped = heard.iter().filter(|(_, _, looping)| *looping > 0);
    assert_eq!(looped.clone().count(), LEVELS_LOOPING);
    for (_, loud, looping) in looped {
        assert_eq!(
            (*loud, *looping % STEPS),
            (STEPS, 0),
            "each loop through every step, never silent"
        );
    }
    let loud = heard.iter().filter(|(_, loud, _)| *loud > 0);
    assert_eq!(loud.count(), LEVELS_HEARD);
    assert_eq!(kinds, BTreeMap::from(LOOPS));
}

/// Tanks that drive from about step 285, each with the number of its level, its place in
/// the objects and the number of its set of wheels, in two eras and three sets.
const DRIVING: [(usize, usize, u8); 3] = [(3, 40, 5), (3, 51, 4), (19, 35, 22)];

/// The steps the listener spends 40 map points from the tank, out of hearing.
const AWAY: Range<usize> = 300..340;

/// A map point, in the units of a position.
const POINT: i32 = 65_536;

#[test]
#[ignore = "needs OPENTANK_IMAGE"]
fn a_driving_tank_s_engine_is_heard_again_as_soon_as_the_listener_comes_back() {
    let pack = real::pack();
    let banks = Banks::read(&pack).expect("the banks read");
    let read = common::tables();
    let tables = read.tables();
    let levels = real::levels();
    let worlds = common::worlds(&tables);
    for (number, tank, wheels) in DRIVING {
        let level = &levels[number];
        let mut world = worlds[number].clone();
        world.open_ground(read.wheels.records(), read.engines.records());
        world.load_script(&level.triggers, &level.aliases, &level.tank_types);
        let bottom = world.objects()[tank]
            .parts()
            .first()
            .map(|part| world.objects()[part.index()].kind());
        assert!(
            matches!(bottom, Some(Kind::Part(Part::Wheels(n))) if n.get() == wheels),
            "level {number}: tank {tank} is on wheels {wheels}"
        );
        let mut sounds = Sounds::new(banks.clone(), Settings::default());
        sounds.start_level(Some(level.header.era));
        let mut frames = vec![[0; 2]; FRAMES_A_STEP];
        let mut heard = Vec::new();
        for step in 0..AWAY.end + 10 {
            world.step_pointer(Buttons::empty(), &tables);
            world.step(&tables);
            let [x, _, z] = world.objects()[tank].matrix().translation();
            let off = if AWAY.contains(&step) { 40 * POINT } else { 0 };
            sounds.pass((&world, tables.trig), Some((Fixed(x + off), Fixed(z))), false);
            sounds.fill(&mut frames, &mut (), &mut ());
            let playing = sounds
                .loops()
                .channels()
                .iter()
                .any(|channel| !channel.is_empty() && usize::from(channel.source) == tank);
            let running = world
                .driver_of(tank)
                .is_some_and(tt_world::drive::Driver::engines_started);
            heard.push((playing, running));
        }
        let at = |steps: Range<usize>| heard[steps].iter();
        let place = format!("level {number}, tank {tank}");
        assert!(
            at(AWAY.start - 10..AWAY.start).all(|&(playing, running)| playing && running),
            "{place}: heard before"
        );
        assert!(at(AWAY).all(|&(playing, _)| !playing), "{place}: out of hearing");
        assert!(
            at(AWAY.end..AWAY.end + 2).any(|&(playing, _)| playing),
            "{place}: heard again within two passes"
        );
        assert!(
            at(AWAY.end + 2..AWAY.end + 10).all(|&(playing, running)| playing || !running),
            "{place}: heard while its engines run"
        );
    }
}
