use tt_formats::objects::WheelFlags;

use super::tanks::driving_world_of;
use super::*;
use crate::hit::grid::Span;
use crate::object::Reaches;
use crate::order::{Action, Order};

/// Half the side of a tank's box.
const HALF: i32 = ONE / 2;

/// Two tanks on flat ground, the second 2 squares up x from the first.
fn two_tanks() -> (Pack, World) {
    driving_world_of(
        WheelFlags::GROUNDED,
        |_, _| 0,
        &[[3 * ONE, 0, 3 * ONE], [5 * ONE, 0, 3 * ONE]],
    )
}

fn place(world: &World, index: usize) -> [i32; 3] {
    world.objects()[index].position().map(|part| part.0)
}

fn overlap(world: &World) -> bool {
    let (first, second) = (place(world, 0), place(world, 3));
    (first[0] - second[0]).abs() < 2 * HALF && (first[2] - second[2]).abs() < 2 * HALF
}

#[test]
fn a_tank_weighs_record_980_and_its_parts_and_takes_its_box_on_the_first_step() {
    let (pack, mut world) = two_tanks();
    let tank = &world.objects()[0];
    assert_eq!(tank.weight(), Fixed(3 * ONE));
    assert_eq!(
        tank.bounds(),
        Bounds::default(),
        "no box until the mover refills it"
    );
    world.step(&pack.tables());
    let tank = &world.objects()[0];
    let top = (60 + 10 + 40) * 256;
    assert_eq!(
        tank.bounds(),
        Bounds {
            lowest: [-HALF, -20 * 256, -HALF].map(Fixed),
            highest: [HALF, top, HALF].map(Fixed),
        },
        "half a map point each way, from the wheels' lowest to the engine's highest"
    );
    let reaches = Reaches {
        sphere: Fixed(HALF),
        across: Fixed(HALF),
        along: Fixed(top),
    };
    assert_eq!(tank.reaches(), reaches);
    let wheels = &world.objects()[1];
    assert_eq!(
        wheels.reaches().across,
        Fixed(PART_REACH),
        "a part's own box, widened"
    );
}

#[test]
fn an_object_with_no_parent_is_filed_where_it_is_placed() {
    let (pack, mut world) = two_tanks();
    let number = |index: usize| ObjectNumber::new(index).unwrap();
    let at = |cell: u16| Span {
        x0: cell,
        x1: cell,
        z0: 1,
        z1: 1,
    };
    assert_eq!(world.sim.grid.span(number(0)), at(1));
    assert_eq!(world.sim.grid.span(number(3)), at(2));
    assert_eq!(world.sim.grid.cell_at(1, 1), [number(0)]);
    assert_eq!(
        world.sim.grid.span(number(1)),
        Span::NONE,
        "a part is found through its tank"
    );

    world.step(&pack.tables());
    let wide = Span {
        x0: 1,
        x1: 1,
        z0: 1,
        z1: 1,
    };
    assert_eq!(
        world.sim.grid.span(number(0)),
        wide,
        "placed before its box is refilled"
    );
}

#[test]
fn two_tanks_touch_by_their_parts_once_their_boxes_overlap() {
    let (pack, mut world) = two_tanks();
    let tables = pack.tables();
    world.step(&tables);
    assert_eq!(world.touch(0, 3, tables.trig), None, "two squares apart");

    let near = Pose {
        position: [4 * ONE + 100, 5_120, 3 * ONE].map(Fixed),
        ..world.objects()[0].pose
    };
    world.place(0, near, tables.trig);
    assert_eq!(
        world.touch(0, 3, tables.trig),
        Some((2, 5)),
        "the part put on last of each, the first parts tried"
    );
    assert_eq!(world.touch(3, 0, tables.trig), Some((5, 2)));
    assert_eq!(
        world.touch(1, 3, tables.trig),
        Some((1, 5)),
        "a part against a tank"
    );

    let above = Pose {
        position: [5 * ONE, 3 * ONE, 3 * ONE].map(Fixed),
        ..near
    };
    world.place(0, above, tables.trig);
    assert_eq!(world.touch(0, 3, tables.trig), None, "the boxes miss in y");
}

#[test]
fn a_tank_ordered_onto_anothers_square_backs_off_and_knocks_it_on() {
    let (pack, mut world) = two_tanks();
    let tables = pack.tables();
    world.own(ObjectNumber::new(0).unwrap(), Player::new(2));
    let order = Order {
        player: Player::new(2),
        object: 0,
        action: Action::MoveToPlace {
            x: 5 * 256,
            z: 3 * 256,
            distance: 0,
        },
    };
    assert!(world.give(order));
    world.step(&tables);
    assert_eq!(
        world.objects()[3].velocity().map(|part| part.0),
        [0, 4_096, 0],
        "both land on their first step"
    );
    for _ in 1..9 {
        world.step(&tables);
        assert!(world.objects()[3].velocity() == [Fixed::ZERO; 3] && !overlap(&world));
    }
    let before = place(&world, 0);
    world.step(&tables);
    let [mover, _, _, other, ..] = world.objects() else {
        panic!("two tanks of two parts");
    };
    assert_eq!(
        [before, place(&world, 0)],
        [[256_444, 5_120, 199_375]; 2],
        "it touches halfway along its step too, and is put back where it began"
    );
    assert!(mover.flags().contains(Flags::TOUCHED | Flags::PLACE_AGAIN));
    assert!(
        !mover.is_aloft(),
        "the bounce takes it off the ground and the last check puts it back"
    );
    assert_eq!(
        mover.velocity().map(|part| part.0),
        [1_266, 0, -49],
        "most of its speed is passed on"
    );
    assert_eq!(
        place(&world, 3),
        [5 * ONE + 18_618, 5_120 + 6_553, 3 * ONE - 723],
        "moved in the same step, being the higher number"
    );
    assert!(
        !other.is_aloft() && other.flags().contains(Flags::PLACE_AGAIN),
        "a hop of under 8,192 counts as on the ground"
    );

    world.step(&tables);
    let other = &world.objects()[3];
    assert_eq!(
        place(&world, 3),
        [5 * ONE + 18_618, 5_120, 3 * ONE - 723],
        "rested on the ground again"
    );
    assert_eq!(
        other.velocity(),
        [Fixed::ZERO; 3],
        "a tank told to stand still does"
    );

    let mut knocks = 1;
    for _ in 0..200 {
        let [x, _, _] = place(&world, 3);
        world.step(&tables);
        assert!(!overlap(&world));
        knocks += usize::from(place(&world, 3)[0] != x);
    }
    assert_eq!(knocks, 3);
    assert_eq!(place(&world, 0), [303_798, 5_120, 198_649]);
    assert_eq!(
        place(&world, 3),
        [377_498, 5_120, 194_309],
        "knocked on three times, to more than a square from the first"
    );
    assert_eq!(world.objects()[0].velocity(), [Fixed::ZERO; 3]);
    assert_eq!(
        world.driver(ObjectNumber::new(0).unwrap()).unwrap().flags,
        super::tanks::SETTLED,
        "and the first has arrived"
    );
}

#[test]
fn a_tank_of_player_0_is_refused_the_squares_under_another_tank_and_routes_round_them() {
    let (pack, mut world) = two_tanks();
    let tables = pack.tables();
    let order = Order {
        player: Player::new(0),
        object: 0,
        action: Action::MoveToPlace {
            x: 5 * 256,
            z: 3 * 256,
            distance: 0,
        },
    };
    assert!(world.give(order));
    for _ in 0..3 {
        world.step(&tables);
    }
    let tank = ObjectNumber::new(0).unwrap();
    assert_eq!(world.route(tank).unwrap().also_shut, [(4, 2), (4, 3)]);
    for _ in 0..9 {
        world.step(&tables);
        assert!(!overlap(&world));
    }
}
