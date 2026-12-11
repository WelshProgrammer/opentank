use super::*;
use crate::animation::shared;
use crate::machine::{Sheep, SheepState};
use crate::object::Side;
use crate::sound::ImpactRoutine;
use crate::sound::Sample;
use tt_formats::liquid::Liquid;

/// How far the box of a sheep of these tests goes below its middle.
const FOOT: i32 = 64 * 256;

/// A field of 16 points a side at `height`, which is grass at 2 and 3, with an ordinary
/// sheep at each of `places`, standing on the ground, and the pack it was made with.
fn field(height: u8, places: &[(i32, i32)]) -> (Pack, World) {
    let pack = Pack::round(&[]);
    let ground = i32::from(height) * 12_612;
    let sheep: Vec<Vec<u8>> = places
        .iter()
        .map(|(x, z)| placed(0, [*x, ground + FOOT, *z], [0, 4]))
        .collect();
    let sheep: Vec<&[u8]> = sheep.iter().map(Vec::as_slice).collect();
    let world = world_of(
        map_of(16, |_, _| height),
        &[(Array::BouldersAndSheep, &sheep)],
        &[player(0)],
        &pack,
    )
    .unwrap();
    (pack, world)
}

fn record(world: &World, index: usize) -> Sheep {
    let Kind::Sheep(sheep) = world.objects()[index].kind() else {
        panic!("a sheep");
    };
    sheep
}

fn samples(world: &World) -> Vec<u8> {
    world.sounds().iter().map(|sound| sound.sample.number).collect()
}

const MIDDLE: (i32, i32) = (7 * ONE + ONE / 2, 7 * ONE + ONE / 2);

#[test]
fn a_new_sheep_chooses_a_step_of_two_points_from_its_odd_point() {
    let (_, world) = field(2, &[MIDDLE]);
    let chosen = record(&world, 0);
    assert_eq!(chosen.state, SheepState::Chosen);
    let (tx, tz) = (chosen.target.0 / ONE, chosen.target.1 / ONE);
    assert_eq!((chosen.target.0 % ONE, chosen.target.1 % ONE), (0, 0));
    assert!((tx - 7).abs() == 2 || (tz - 7).abs() == 2);
    assert!((tx - 7).abs() <= 2 && (tz - 7).abs() <= 2);
    assert!(matches!(chosen.count, 14 | 28));
    let animation = world.objects()[0].animation.number();
    assert!(matches!(
        animation,
        Some(shared::SHEEP_STEPS_ONE_WAY | shared::SHEEP_STEPS_OTHER_WAY)
    ));
}

#[test]
fn a_sheep_on_grass_walks_to_its_point_and_grazes() {
    let (pack, mut world) = field(2, &[MIDDLE]);
    let target = record(&world, 0).target;
    let mut states = vec![SheepState::Chosen];
    let mut grazed = false;
    for _ in 0..200 {
        world.step(&pack.tables());
        let state = record(&world, 0).state;
        if states.last() != Some(&state) {
            states.push(state);
        }
        if state == SheepState::Grazing {
            grazed = samples(&world).contains(&47);
            break;
        }
    }
    assert_eq!(
        states,
        [
            SheepState::Chosen,
            SheepState::Turning,
            SheepState::Walking,
            SheepState::Grazing
        ]
    );
    assert!(grazed, "sample 47 as it starts to graze");
    let [x, _, z] = world.objects()[0].position().map(|part| part.0);
    assert!((x - target.0).abs() < 9_831 && (z - target.1).abs() < 9_831);
    assert_eq!(world.objects()[0].velocity(), [Fixed::ZERO; 3]);
    assert!((50..=75).contains(&record(&world, 0).count));
}

#[test]
fn a_sheep_off_grass_chooses_again_when_it_arrives() {
    let (pack, mut world) = field(4, &[MIDDLE]);
    let first = record(&world, 0).target;
    for _ in 0..200 {
        world.step(&pack.tables());
        let now = record(&world, 0);
        assert_ne!(now.state, SheepState::Grazing);
        if now.target != first {
            assert_eq!(now.state, SheepState::Chosen);
            return;
        }
    }
    panic!("the sheep never chose again");
}

#[test]
fn a_sheep_may_not_step_onto_another_on_the_ground() {
    let (_, world) = field(2, &[MIDDLE, (9 * ONE + ONE / 2, 7 * ONE + ONE / 2)]);
    assert!(!world.may_step(0, (7, 7), 2), "the other sheep's cell");
    assert!(world.may_step(0, (7, 7), 6));
    assert!(!world.may_step(0, (7, 7), 1), "a diagonal beside the other sheep");
    assert!(!world.may_step(0, (1, 7), 6), "off the map");
}

#[test]
fn a_sheep_turning_black_darkens_and_then_is_black_and_nobodys() {
    let (pack, mut world) = field(2, &[MIDDLE]);
    world.infect(0);
    world.step(&pack.tables());
    assert_eq!(record(&world, 0).blackness, 108);
    assert_eq!(world.objects()[0].colour(), Some(TeamColour::Entry(103)));
    world.change_sheep(0, |record| record.blackness = 32_720);
    world.step(&pack.tables());
    assert_eq!(world.objects()[0].colour(), Some(TeamColour::Entry(111)));
    assert_eq!(record(&world, 0).state, SheepState::TurnedBlack);
    assert_eq!(record(&world, 0).blackness, Sheep::BLACK);
    assert!(samples(&world).contains(&40));
    for _ in 0..17 {
        assert_eq!(
            world.objects()[0].side,
            Side::Anyone,
            "16 steps waited, then the 17th acts"
        );
        world.step(&pack.tables());
    }
    assert_eq!(world.objects()[0].side, Side::Nobody);
    assert_eq!(world.objects()[0].colour(), Some(TeamColour::Entry(113)));
    assert!(world.objects()[0].flags().contains(Flags::INVULNERABLE));
    assert_eq!(record(&world, 0).state, SheepState::Chosen);
}

#[test]
fn the_dip_cures_a_sheep_turning_black_and_gives_energy() {
    let (_, mut world) = field(2, &[MIDDLE]);
    world.infect(0);
    world.change_sheep(0, |record| {
        record.blackness = 600;
        record.energy = 100;
    });
    let object = &mut world.sim.objects[0];
    object.flags.insert(Flags::SHEDS_PIECES);
    object.soak.pieces = 10;
    object.soak.liquid = Some(Liquid::Slime);
    world.wade(0);
    assert_eq!((record(&world, 0).blackness, record(&world, 0).energy), (54, 646));
    world.wade(0);
    assert_eq!(record(&world, 0).blackness, 0);
    assert_eq!(
        (record(&world, 0).state, record(&world, 0).count),
        (SheepState::Cured, 18)
    );
    assert_eq!(samples(&world), [41]);
    assert_eq!(world.objects()[0].animation.number(), Some(shared::SHEEP_STANDS));
}

#[test]
fn a_hit_sheep_hops_and_then_rests() {
    let (pack, mut world) = field(2, &[MIDDLE]);
    world.change_sheep(0, |record| {
        record.state = SheepState::Hit;
        record.just_hit = true;
    });
    world.step_sheep(0, &pack.tables());
    let sheep = &world.objects()[0];
    assert!(sheep.aloft);
    assert!(sheep.velocity()[1].0 >= 16_384);
    assert!(matches!(record(&world, 0).spin, 1 | 2));
    assert_eq!(
        record(&world, 0).state,
        SheepState::Hit,
        "a hop for the step it was hit on"
    );
    let mut states = vec![];
    let mut landings = vec![];
    for _ in 0..300 {
        world.step(&pack.tables());
        let routine = |sound: &crate::sound::Sound| sound.impact.map(|impact| impact.routine);
        landings.extend(
            world
                .sounds()
                .iter()
                .filter_map(|sound| Some((sound.sample, routine(sound)?))),
        );
        let state = record(&world, 0).state;
        if states.last() != Some(&state) {
            states.push(state);
        }
        if state == SheepState::Chosen {
            break;
        }
    }
    assert_eq!(
        states,
        [
            SheepState::Hit,
            SheepState::Hopping,
            SheepState::Resting,
            SheepState::Chosen
        ]
    );
    assert_eq!(
        landings.first(),
        Some(&(Sample::SHEEP_BAA, ImpactRoutine::Knock)),
        "a hop lands with 38"
    );
}

#[test]
fn a_black_sheep_sneezes_on_a_white_one_ahead() {
    let (pack, mut world) = field(2, &[MIDDLE, (9 * ONE + ONE / 2, 7 * ONE + ONE / 2)]);
    world.change_sheep(0, |record| record.blackness = Sheep::BLACK);
    assert_eq!(world.white_sheep_ahead(0, 2), Some(1));
    assert_eq!(world.white_sheep_ahead(0, 6), None);
    assert_eq!(
        world.white_sheep_ahead(1, 6),
        None,
        "a white sheep looks for none"
    );
    world.change_sheep(0, |record| record.direction = 2);
    world.look_for_white(0);
    assert_eq!(record(&world, 0).state, SheepState::AboutToSneeze);
    assert_eq!(record(&world, 0).sneeze_at, ObjectNumber::new(1));
    world.change_sheep(0, |record| record.count = 0);
    let before = world.objects().len();
    world.step_sheep(0, &pack.tables());
    assert!(samples(&world).contains(&39));
    let shot = world
        .objects()
        .iter()
        .skip(before)
        .find(|object| matches!(object.kind(), Kind::Shot(_)));
    assert!(shot.is_some(), "projectile 53");
    assert_eq!(record(&world, 0).state, SheepState::Chosen);
}

#[test]
fn a_sheep_turns_the_short_way_round() {
    let (_, mut world) = field(2, &[MIDDLE]);
    for (a, b, way) in [
        (100, 0, 1),
        (0, 100, -1),
        (4_000, 0, -1),
        (0, 4_000, 1),
        (5, 5, 0),
    ] {
        let rate = world.turn_rate(a, b);
        assert_eq!(rate.signum(), way, "from {b} to {a}");
        assert!(way == 0 || (68..=102).contains(&rate.abs()));
    }
}

#[test]
fn a_tired_sheep_pants_aloud_on_two_frames() {
    let (pack, mut world) = field(2, &[MIDDLE]);
    world.change_sheep(0, |record| record.energy = 0);
    let mut heard = Vec::new();
    for _ in 0..40 {
        world.step(&pack.tables());
        heard.extend(samples(&world));
    }
    assert!(heard.contains(&42) && heard.contains(&43));
    assert_eq!(world.objects()[0].animation.number(), Some(shared::SHEEP_PANTS));
}

#[test]
fn a_carried_sheep_snaps_upright_below_45_and_halves_the_angle_from_there() {
    use crate::world::sheep::righted;
    assert_eq!([44, 45, 60, 2_000].map(righted), [0, 22, 30, 1_000]);
    assert_eq!([4_051, 4_052, 4_000].map(righted), [4_073, 0, 4_048]);
}

#[test]
fn the_tally_counts_every_live_sheep_that_is_not_black() {
    let (_, mut world) = field(2, &[MIDDLE, (5 * ONE, 5 * ONE), (9 * ONE, 9 * ONE)]);
    assert_eq!(world.white_sheep_made(), 3);
    assert_eq!(world.tally().sheep, 300);
    if let Kind::Sheep(sheep) = &mut world.sim.objects[0].kind {
        sheep.blackness = 32_767;
    }
    world.sim.objects[1].flags.insert(Flags::DESTROYED);
    let tally = world.tally();
    assert_eq!((tally.sheep, tally.tanks, tally.hopper), (100, 0, 0));
}
