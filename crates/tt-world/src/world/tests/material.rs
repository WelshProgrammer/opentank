use tt_maths::Matrix;

use super::machine::{machine_among, record};
use super::pull::LOOSE;
use super::*;
use crate::material::MaterialNumber;

fn frames(world: &World, indices: [usize; 2]) -> [Option<u8>; 2] {
    indices.map(|index| world.objects()[index].material().frame())
}

fn turn_scale(world: &World, index: usize) -> [i32; 3] {
    let rows = world.objects()[index].world.rows();
    [0, 1, 2].map(|axis| {
        let squares: i64 = rows.iter().map(|row| i64::from(row[axis]).pow(2)).sum();
        i32::try_from(squares.isqrt()).unwrap()
    })
}

#[test]
fn an_object_with_no_parent_is_remade_from_the_identity_times_its_own_matrix_times_the_frame() {
    let pack = Pack::new(&[]);
    let place = [5 * ONE + 77, 9 * ONE + 300, 3 * ONE + 255];
    let part = loose_part(Flags::NEW, place, [0; 3], 0, 0);
    let mut world = world_of(
        map(|_, _| 0),
        &[(Array::LooseParts, &[&part])],
        &[player(0)],
        &pack,
    )
    .unwrap();
    world.sim.objects[0].flags = Flags::empty();
    let own = world.objects()[0].own;
    assert_eq!(world.objects()[0].world, own);

    world.start_material(0, MaterialNumber::RECOILS);
    world.step(&pack.tables());
    assert_eq!(
        world.objects()[0].world.translation(),
        [5 * ONE, 9 * ONE + 256, 3 * ONE],
        "a frame of full size still costs the position its low 8 bits"
    );
    assert_eq!(world.objects()[0].material().frame(), Some(14));

    world.step(&pack.tables());
    let frame = Matrix::new([[68_812, 0, 0, 0], [0, ONE, 0, 0], [0, 0, 62_259, -6_553]]);
    let remade = Matrix::IDENTITY.product(&own.product(&frame));
    assert_eq!(world.objects()[0].world, remade);
    let [x, y, z] = remade.translation();
    assert_eq!(
        [x, y, z - place[2]],
        [5 * ONE, 9 * ONE + 256, -6_656 - 255],
        "each factor loses its low 8 bits, the position's and the shift's too"
    );

    for _ in 0..4 {
        world.step(&pack.tables());
    }
    assert!(!world.objects()[0].material().runs());
    let last = world.objects()[0].world;
    world.step(&pack.tables());
    assert_eq!(
        world.objects()[0].world,
        last,
        "after its last frame the matrix stays until the object is placed again"
    );
}

#[test]
fn a_gates_halves_shrink_as_it_opens_and_grow_as_it_closes() {
    const HALVES: [usize; 2] = [3, 4];
    let pack = Pack::round(&[]);
    let mut gate = placed(0, [8 * ONE, 0, 6 * ONE], [1, 0]);
    put_place(&mut gate, 4, [8 * ONE, 0, 6 * ONE], 2, [0; 3]);
    let mut world = world_of(
        super::machine::wide_map(),
        &[(Array::Gates, &[&gate])],
        &[],
        &pack,
    )
    .unwrap();
    let tables = pack.tables();
    assert_eq!(frames(&world, HALVES), [None; 2]);

    world.ask_gate(0, true);
    world.step(&tables);
    assert_eq!(frames(&world, HALVES), [Some(59); 2], "animation 9, a frame on");
    let size = turn_scale(&world, HALVES[0]);
    assert!(size.iter().all(|side| (ONE..=66_191).contains(side)), "{size:?}");
    for _ in 0..17 {
        world.step(&tables);
    }
    assert_eq!(frames(&world, HALVES), [None; 2], "over with the swing");
    world.step(&tables);
    let size = turn_scale(&world, HALVES[1]);
    assert!(
        size.iter().all(|side| (3_800..=4_296).contains(side)),
        "an open gate's halves stay at the last frame's size: {size:?}"
    );
    let tower = turn_scale(&world, 1);
    assert!(
        tower.iter().all(|side| (65_000..=ONE).contains(side)),
        "{tower:?}"
    );

    world.ask_gate(0, false);
    world.step(&tables);
    assert_eq!(frames(&world, HALVES), [Some(41); 2], "animation 8");
    let size = turn_scale(&world, HALVES[0]);
    assert!(size.iter().all(|side| (256..=655).contains(side)), "{size:?}");
}

#[test]
fn a_bubbles_model_is_held_at_its_half_side_in_whole_map_points() {
    let pack = Pack::round(&[(575, [-300, 0, -300], [300, 600, 300])]);
    let boulder = placed(0, [5 * ONE, 0, 5 * ONE], [0, 0]);
    let mut world = world_of(
        map(|_, _| 0),
        &[(Array::BouldersAndSheep, &[&boulder])],
        &[],
        &pack,
    )
    .unwrap();
    world.close_object(0, &pack.tables());
    let bubble = &world.objects()[1];
    let half = bubble.bounds().highest[0].0;
    assert_eq!(half >> 16, 4, "a half side of {half}");
    assert_eq!(bubble.material().number(), MaterialNumber::held_at(4));
    world.step(&pack.tables());
    world.step(&pack.tables());
    let size = turn_scale(&world, 1);
    assert!(
        size.iter().all(|side| (4 * ONE - 2_048..=4 * ONE).contains(side)),
        "four times its size, less what the factors' low bits cost: {size:?}"
    );
    let held = turn_scale(&world, 0);
    assert!(
        held.iter().all(|side| (ONE - 512..=ONE).contains(side)),
        "what it holds is no child of the model and keeps its size: {held:?}"
    );
    for _ in 0..100 {
        world.step(&pack.tables());
    }
    assert_eq!(world.objects()[1].material().frame(), Some(80), "and it is held");
}

#[test]
fn the_hopper_takes_animation_3_which_scales_across_its_turn_and_keeps_its_place() {
    let part = loose_part(LOOSE, [2 * ONE, 2 * 12_612 + ONE, 20 * ONE], [0; 3], 0, 0);
    let mut made = machine_among(&record(0, 1, &[]), &[(Array::LooseParts, &[&part])]);
    let hopper = made.hopper;
    assert!(!made.world.objects()[hopper].material().runs());
    made.touch(0, hopper);
    assert_eq!(
        made.world.objects()[hopper].material().number(),
        Some(MaterialNumber::SWALLOWS)
    );

    let tables = made.pack.tables();
    made.world.step(&tables);
    let object = &made.world.objects()[hopper];
    let parent = made.world.objects()[object.parent().unwrap().index()].world;
    let frame = Matrix::new([[ONE, 0, 0, 0], [0, 42_598, 0, 0], [0, 0, ONE, 0]]);
    let turned = frame
        .turn_product(&object.own)
        .with_translation(object.own.translation());
    assert_eq!(object.world, parent.product(&turned));
    for _ in 0..3 {
        made.world.step(&tables);
    }
    assert!(
        !made.world.objects()[hopper].material().runs(),
        "three frames and it is over"
    );
}

#[test]
fn a_tank_that_sets_off_starts_the_animation_of_its_engines_era() {
    use tt_formats::objects::{Part, WheelFlags};

    use crate::order::{Action, Order};

    let (pack, mut world) =
        super::tanks::driving_world_of(WheelFlags::GROUNDED, |_, _| 0, &[[3 * ONE, 0, 3 * ONE]]);
    let engine = world
        .objects()
        .iter()
        .position(|object| matches!(object.kind(), Kind::Part(Part::Engine(_))))
        .unwrap();
    let tank = ObjectNumber::new(0).unwrap();
    assert!(world.give(Order {
        player: Player::new(0),
        object: tank.raw(),
        action: Action::MoveToPlace {
            x: 6 * 256,
            z: 3 * 256,
            distance: 0,
        },
    }));
    let tables = pack.tables();
    let started = (0..20).find(|_| {
        world.step(&tables);
        world.driver(tank).unwrap().engines_started()
    });
    assert!(started.is_some(), "the follower takes its first call");
    assert_eq!(
        world.objects()[engine].material().number(),
        Some(MaterialNumber::SHAKES_HARD),
        "engine 0 is of the stone age"
    );
    let wheels = world.objects()[tank.index()].parts()[0];
    assert!(!world.objects()[wheels.index()].material().runs());
}
