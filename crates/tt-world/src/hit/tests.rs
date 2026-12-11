use tt_formats::Parse as _;
use tt_formats::objects::ObjectClass;
use tt_formats::testutil::trig_item_with;

use super::grid::{Grid, Span};
use super::rules::{
    BoulderOrSheepHit, Handler, HopperHit, Landing, MachineHit, PartHit, PickupHit, TankHit, kind_allows,
    owner_allows,
};
use super::*;
use crate::object::ObjectNumber;

/// Test tables whose sine rises by 64 an angle and whose arccosine falls by 8 an entry
/// from a quarter turn, less 8, to 0.
fn trig() -> TrigTable {
    let last = u16::try_from(TrigTable::INVERSE_SCALE).unwrap();
    let arccosine = |entry| if entry == last { 0 } else { (last + 1 - entry) * 8 };
    TrigTable::parse(&trig_item_with(|_| 0, arccosine)).unwrap()
}

fn ball(position: [i32; 3], reach: i32) -> HitShape {
    HitShape {
        position,
        y_axis: [0, Fixed::ONE.0, 0],
        reach,
        across: reach,
        along: reach,
    }
}

#[test]
fn spheres_touch_up_to_the_sum_of_their_reaches() {
    let at = |x: i32| ball([x, 0, 0], Fixed::ONE.0 / 2);
    assert!(spheres_touch(&at(0), &at(Fixed::ONE.0)));
    assert!(!spheres_touch(&at(0), &at(Fixed::ONE.0 + 512)));
    assert!(spheres_touch(
        &ball([0; 3], Fixed::ONE.0),
        &ball([Fixed::ONE.0, Fixed::ONE.0, 0], Fixed::ONE.0 / 2)
    ));
    assert!(!spheres_touch(
        &ball([0; 3], Fixed::ONE.0),
        &ball([Fixed::ONE.0, Fixed::ONE.0, Fixed::ONE.0], Fixed::ONE.0 / 2)
    ));
}

#[test]
fn an_ellipse_reaches_r1_across_its_axis_and_r2_along_it() {
    let trig = trig();
    let shape = HitShape {
        across: 3 * Fixed::ONE.0,
        along: Fixed::ONE.0,
        ..ball([0; 3], 0)
    };
    assert_eq!(
        ellipse_reach(&shape, [0, Fixed::ONE.0, 0], &trig),
        Fixed::ONE.0,
        "along the axis"
    );
    assert_eq!(
        ellipse_reach(&shape, [0, -Fixed::ONE.0, 0], &trig),
        Fixed::ONE.0,
        "and back along it"
    );
    assert_eq!(
        ellipse_reach(&shape, [Fixed::ONE.0, 0, 0], &trig),
        3 * Fixed::ONE.0,
        "across it"
    );
    let round = HitShape {
        across: 2 * Fixed::ONE.0,
        along: 2 * Fixed::ONE.0,
        ..shape
    };
    let slant = [46_341, 46_341, 0];
    assert_eq!(
        ellipse_reach(&round, slant, &trig),
        2 * Fixed::ONE.0,
        "a ball reaches the same every way"
    );
    let flat = HitShape { along: 0, ..shape };
    assert_eq!(
        ellipse_reach(&flat, [0, Fixed::ONE.0, 0], &trig),
        0,
        "nothing under the root"
    );
}

#[test]
fn ellipses_touch_within_the_first_reach_or_the_two_together() {
    let trig = trig();
    let wide = HitShape {
        across: 2 * Fixed::ONE.0,
        along: Fixed::ONE.0 / 4,
        ..ball([0; 3], 0)
    };
    let at = |position: [i32; 3]| HitShape { position, ..wide };
    assert!(
        ellipses_touch(&wide, &at([2 * Fixed::ONE.0, 0, 0]), &trig),
        "inside the first"
    );
    assert!(
        ellipses_touch(&wide, &at([4 * Fixed::ONE.0, 0, 0]), &trig),
        "the two reaches meet"
    );
    assert!(!ellipses_touch(&wide, &at([4 * Fixed::ONE.0 + 512, 0, 0]), &trig));
    assert!(
        ellipses_touch(&wide, &at([0, Fixed::ONE.0 / 2, 0]), &trig),
        "stacked"
    );
    assert!(
        !ellipses_touch(&wide, &at([0, Fixed::ONE.0, 0]), &trig),
        "too far above"
    );
}

#[test]
fn boxes_overlap_when_they_meet_on_every_axis() {
    let cube = |at: i32| ([at; 3], [at + 10; 3]);
    assert!(boxes_overlap(cube(0), cube(10)), "sharing a corner counts");
    assert!(!boxes_overlap(cube(0), cube(11)));
    assert!(!boxes_overlap(([0; 3], [10; 3]), ([5, 5, 11], [8, 8, 12])));
}

#[test]
fn a_collision_shares_the_speed_by_weight_and_gives_some_back() {
    assert_eq!(
        collide((Fixed::ONE.0, 1_001_000), (65_536_000, 0), 0),
        (1_000, 1_000),
        "a wall"
    );
    assert_eq!(
        collide((Fixed::ONE.0, 100_000), (Fixed::ONE.0, 0), 0),
        (50_000, 50_000),
        "nothing given back"
    );
    assert_eq!(
        collide((Fixed::ONE.0, 100_000), (Fixed::ONE.0, 0), Fixed::ONE.0),
        (0, 100_000),
        "all of it given back"
    );
    let (first, second) = collide((Fixed::ONE.0, 100_000), (Fixed::ONE.0, 0), BOUNCE);
    assert_eq!((first, second), (9_501, 90_499), "0.81 of it");
    assert_eq!(collide((0, 7), (0, 9), 0), (0, 0), "no weight, nothing shared");
}

#[test]
fn a_bounce_passes_the_speed_along_the_line_and_keeps_the_speed_across() {
    let trig = trig();
    let mover = Body {
        position: [0; 3],
        velocity: [Fixed::ONE.0, 0, 0],
        weight: Fixed::ONE.0,
        heavy: false,
    };
    let still = Body {
        position: [Fixed::ONE.0, 0, 0],
        velocity: [0; 3],
        ..mover
    };
    let head_on = bounce(mover, still, &trig);
    assert_eq!(head_on.impact, Fixed::ONE.0);
    assert_eq!(head_on.velocities, [[6_227, 0, 0], [59_310, 0, 0]]);

    let heavy = Body { heavy: true, ..still };
    let off_a_wall = bounce(mover, heavy, &trig);
    assert!(
        off_a_wall.velocities[0][0] < -50_000,
        "thrown back by something 256 times its weight"
    );
    assert!(off_a_wall.velocities[1][0] < 1_000);

    let across = Body {
        velocity: [0, 0, Fixed::ONE.0],
        ..mover
    };
    let grazed = bounce(across, still, &trig);
    assert_eq!(grazed.impact, 0);
    assert_eq!(grazed.velocities[0][2], Fixed::ONE.0, "the speed across is kept");
    assert_eq!(grazed.velocities[1], [0; 3]);
}

#[test]
fn the_push_apart_lifts_and_pushes_away_or_draws_a_push_for_one_spot() {
    let mut random = Random::new(Random::LEVEL_SEED);
    let pushed = push_apart(
        [10, 20, 30],
        [Fixed::ONE.0, 0, 0],
        [0, 5 * Fixed::ONE.0, 0],
        &mut random,
    );
    assert_eq!(
        pushed,
        [10 + 6_553, 20 + 6_553, 30],
        "height does not come into it"
    );
    assert_eq!(random, Random::new(Random::LEVEL_SEED), "nothing drawn");

    let mut again = Random::new(Random::LEVEL_SEED);
    let x = i32::try_from(again.below(13_107)).unwrap() - 6_553;
    let z = i32::try_from(again.below(13_107)).unwrap() - 6_553;
    let drawn = push_apart([0; 3], [7, 0, 9], [7, 3, 9], &mut random);
    assert_eq!(drawn, [x, 6_553, z], "x drawn first");
}

#[test]
fn the_rules_keep_the_flyer_out_and_let_the_two_unset_answers_through() {
    assert!(!owner_allows(ObjectClass::Carrier, ObjectClass::Flyer));
    assert!(owner_allows(ObjectClass::Flyer, ObjectClass::Carrier));
    assert!(owner_allows(ObjectClass::Tank, ObjectClass::Tank));

    assert!(!kind_allows(ObjectClass::Flyer, ObjectClass::Tank));
    assert!(!kind_allows(ObjectClass::TankPart, ObjectClass::Flyer));
    assert!(
        kind_allows(ObjectClass::Projectile, ObjectClass::Flyer),
        "the shot's owner is the caller's to look at"
    );
    assert!(!kind_allows(ObjectClass::Projectile, ObjectClass::Projectile));
    assert!(
        kind_allows(ObjectClass::Projectile, ObjectClass::Funnel),
        "the funnel's holder is the caller's to look at"
    );
    assert!(
        kind_allows(ObjectClass::Drop, ObjectClass::Pickup),
        "the drop's record is the caller's"
    );
    assert!(kind_allows(ObjectClass::Tank, ObjectClass::Tank));
    assert!(kind_allows(ObjectClass::TankPart, ObjectClass::TurretBase));
}

#[test]
fn a_hit_is_answered_by_the_lower_kind() {
    assert_eq!(
        Handler::of(ObjectClass::TankPart, ObjectClass::Tank),
        Handler::Part
    );
    assert_eq!(Handler::of(ObjectClass::Tank, ObjectClass::Tank), Handler::Tank);
    assert_eq!(
        Handler::of(ObjectClass::BoulderOrSheep, ObjectClass::Carrier),
        Handler::BoulderOrSheep
    );
    assert_eq!(
        Handler::of(ObjectClass::Carrier, ObjectClass::TurretBase),
        Handler::Carrier
    );
    assert_eq!(
        Handler::of(ObjectClass::Wall, ObjectClass::Wall),
        Handler::Nothing
    );
    assert_eq!(
        Handler::of(ObjectClass::Wall, ObjectClass::Crate),
        Handler::Bounce
    );
    assert_eq!(
        Handler::of(ObjectClass::Projectile, ObjectClass::Tank),
        Handler::Shot
    );
    assert_eq!(PartHit::of(ObjectClass::Projectile), PartHit::Shot);
    assert_eq!(
        Handler::of(ObjectClass::Machine, ObjectClass::Pickup),
        Handler::Machine
    );
    assert_eq!(
        Handler::of(ObjectClass::Pickup, ObjectClass::Wall),
        Handler::Pickup
    );
    assert_eq!(
        Handler::of(ObjectClass::GateHolder, ObjectClass::Crate),
        Handler::GateHolder
    );
    assert_eq!(
        Handler::of(ObjectClass::BubbleHolder, ObjectClass::Crate),
        Handler::Bounce,
        "a bubble holder only bounces"
    );
}

#[test]
fn a_part_o_matic_goes_by_its_piece_and_its_hopper_by_what_touched_it() {
    assert_eq!(MachineHit::of(ObjectClass::Hopper), MachineHit::Hopper);
    assert_eq!(MachineHit::of(ObjectClass::Ring), MachineHit::Ring);
    assert_eq!(MachineHit::of(ObjectClass::Machine), MachineHit::Bounce);
    for recycled in [
        ObjectClass::TankPart,
        ObjectClass::BoulderOrSheep,
        ObjectClass::Crate,
    ] {
        assert_eq!(HopperHit::of(recycled), HopperHit::Recycle);
    }
    assert_eq!(HopperHit::of(ObjectClass::Pickup), HopperHit::Pickup);
    assert_eq!(HopperHit::of(ObjectClass::TurretTop), HopperHit::TurretTop);
    assert_eq!(HopperHit::of(ObjectClass::Tank), HopperHit::Bounce);
    assert_eq!(PickupHit::of(ObjectClass::Receiver), PickupHit::PushApart);
    assert_eq!(PickupHit::of(ObjectClass::Wall), PickupHit::Bounce);
}

#[test]
fn a_landing_goes_by_the_kind_that_lands() {
    assert_eq!(Landing::of(ObjectClass::TankPart), Landing::Lands);
    assert_eq!(Landing::of(ObjectClass::Pickup), Landing::Lands);
    assert_eq!(Landing::of(ObjectClass::Drop), Landing::Drop);
    assert_eq!(Landing::of(ObjectClass::Projectile), Landing::Shot);
    assert_eq!(Landing::of(ObjectClass::Flyer), Landing::Flyer);
}

#[test]
fn each_handler_goes_by_the_kind_of_the_other_object() {
    assert_eq!(PartHit::of(ObjectClass::TankPart), PartHit::Part);
    assert_eq!(PartHit::of(ObjectClass::Tank), PartHit::Tank);
    assert_eq!(PartHit::of(ObjectClass::BoulderOrSheep), PartHit::BoulderOrSheep);
    assert_eq!(PartHit::of(ObjectClass::Flyer), PartHit::Flyer);
    assert_eq!(PartHit::of(ObjectClass::Carrier), PartHit::Carrier);
    assert_eq!(PartHit::of(ObjectClass::Receiver), PartHit::PushApart);
    assert_eq!(PartHit::of(ObjectClass::ReceiverBase), PartHit::PushApart);
    assert_eq!(PartHit::of(ObjectClass::ReceiverCore), PartHit::PushApart);
    assert_eq!(PartHit::of(ObjectClass::TurretHolder), PartHit::Bounce);
    assert_eq!(PartHit::of(ObjectClass::TurretBase), PartHit::Bounce);
    assert_eq!(PartHit::of(ObjectClass::Drop), PartHit::Drop);
    assert_eq!(PartHit::of(ObjectClass::GateHolder), PartHit::GateHolder);
    assert_eq!(PartHit::of(ObjectClass::Machine), PartHit::Machine);

    assert_eq!(TankHit::of(ObjectClass::BoulderOrSheep), TankHit::BoulderOrSheep);
    assert_eq!(TankHit::of(ObjectClass::Carrier), TankHit::Carrier);
    assert_eq!(TankHit::of(ObjectClass::Machine), TankHit::Bounce);
    assert_eq!(TankHit::of(ObjectClass::Crate), TankHit::LoadPart);
    assert_eq!(TankHit::of(ObjectClass::Tank), TankHit::Load);
    assert_eq!(TankHit::of(ObjectClass::TurretBase), TankHit::Load);
    assert_eq!(TankHit::of(ObjectClass::Transmitter), TankHit::Load);
    assert_eq!(TankHit::of(ObjectClass::Drop), TankHit::Drop);
    assert_eq!(TankHit::of(ObjectClass::Pickup), TankHit::Pickup);
    assert_eq!(TankHit::of(ObjectClass::GateHolder), TankHit::GateHolder);

    assert_eq!(BoulderOrSheepHit::of(ObjectClass::Tank), BoulderOrSheepHit::Tank);
    assert_eq!(
        BoulderOrSheepHit::of(ObjectClass::BoulderOrSheep),
        BoulderOrSheepHit::BoulderOrSheep
    );
    assert_eq!(
        BoulderOrSheepHit::of(ObjectClass::Carrier),
        BoulderOrSheepHit::Carrier
    );
    for pushed in [
        ObjectClass::Hopper,
        ObjectClass::Transmitter,
        ObjectClass::GateTower,
        ObjectClass::Wall,
        ObjectClass::BubbleHolder,
        ObjectClass::Receiver,
        ObjectClass::ReceiverBase,
        ObjectClass::ReceiverPetals,
        ObjectClass::ReceiverCore,
    ] {
        assert_eq!(
            BoulderOrSheepHit::of(pushed),
            BoulderOrSheepHit::BounceAndPush,
            "{pushed:?}"
        );
    }
    assert_eq!(
        BoulderOrSheepHit::of(ObjectClass::Switch),
        BoulderOrSheepHit::Bounce
    );
    assert_eq!(
        BoulderOrSheepHit::of(ObjectClass::TurretBase),
        BoulderOrSheepHit::Bounce
    );
    assert_eq!(BoulderOrSheepHit::of(ObjectClass::Drop), BoulderOrSheepHit::Drop);
    assert_eq!(
        BoulderOrSheepHit::of(ObjectClass::GateHolder),
        BoulderOrSheepHit::GateHolder
    );
    assert_eq!(
        BoulderOrSheepHit::of(ObjectClass::Machine),
        BoulderOrSheepHit::Machine
    );
}

#[test]
fn the_grid_files_an_object_under_each_cell_its_box_covers() {
    let number = |index: usize| ObjectNumber::new(index).unwrap();
    let mut grid = Grid::default();
    assert_eq!(grid.span(number(3)), Span::NONE);

    grid.file(
        number(0),
        (3 * Fixed::ONE.0, 5 * Fixed::ONE.0),
        (4 * Fixed::ONE.0 + 1, 5 * Fixed::ONE.0 + 9),
    );
    let span = Span {
        x0: 1,
        x1: 2,
        z0: 2,
        z1: 2,
    };
    assert_eq!(grid.span(number(0)), span);
    assert_eq!(grid.cell_at(1, 2), [number(0)]);
    assert_eq!(grid.cell_at(2, 2), [number(0)]);
    assert_eq!(grid.cell_at(1, 3), []);

    grid.file(
        number(1),
        (2 * Fixed::ONE.0, 4 * Fixed::ONE.0),
        (2 * Fixed::ONE.0, 4 * Fixed::ONE.0),
    );
    assert_eq!(
        grid.cell_at(1, 2),
        [number(1), number(0)],
        "the last filed is first"
    );

    grid.file(number(2), (0, 0), (4 * Fixed::ONE.0, Fixed::ONE.0));
    assert_eq!(grid.span(number(2)), Span::NONE, "three cells across is too wide");
    assert_eq!(grid.cell_at(0, 0), []);

    grid.file(
        number(3),
        (-Fixed::ONE.0, 126 * Fixed::ONE.0),
        (Fixed::ONE.0, 129 * Fixed::ONE.0),
    );
    assert_eq!(
        grid.cell_at(0, 63),
        [number(3)],
        "the cell past the side is passed over"
    );

    let seen: Vec<ObjectNumber> = grid.candidates(number(0)).collect();
    assert_eq!(seen, [number(1), number(0), number(0)], "itself too, once a cell");

    grid.take_out(number(0));
    assert_eq!(grid.span(number(0)), Span::NONE);
    assert_eq!(grid.cell_at(1, 2), [number(1)]);
    assert_eq!(grid.cell_at(2, 2), []);
    assert_eq!(
        grid.candidates(number(0)).count(),
        0,
        "an object not filed looks in cell (0, 0)"
    );
}

#[test]
fn a_landing_on_a_slope_comes_back_out_along_the_normal() {
    use tt_map::Slope;

    let trig = trig();
    let half = Fixed::ONE.0 / 2;
    let into = ground::normal(Slope::RisesX).map(i32::wrapping_neg);
    assert_eq!(
        ground::landed(into, Slope::RisesX, half, &trig),
        [-8_734, 31_694, 0],
        "straight into the slope: half the normal back"
    );
    assert_eq!(
        ground::landed([0, -Fixed::ONE.0, 0], Slope::RisesX, half, &trig),
        [-9_116, 29_990, 0],
        "straight down: up again and a little downhill"
    );
    assert_eq!(ground::landed([0; 3], Slope::RisesX, half, &trig), [0; 3]);
    assert_eq!(
        ground::landed([0, -Fixed::ONE.0, 0], Slope::RisesX, 0, &trig),
        [-792, -218, 0],
        "with nothing given back only the part across the normal is left"
    );
}
