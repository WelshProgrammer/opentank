use super::fold::{BOTTOM_LOWERED, BOTTOM_RAISED, SIDES_LOWERED, SIDES_RAISED, TOP_LOWERED};
use super::*;
use crate::testutil::{plain, shapes};

/// The height of the top corner in the two-by-two grids, with room to fall.
const BASE: u8 = 5;

/// The shape of the one square of a grid whose corners lie as given.
fn shape_of(right: i8, bottom: i8, left: i8) -> Result<u8, NoShape> {
    let corner = |rise: i8| BASE.checked_add_signed(rise).unwrap();
    let map = plain(2, 2, |x, z| match (x, z) {
        (0, 0) => BASE,
        (1, 0) => corner(right),
        (1, 1) => corner(bottom),
        _ => corner(left),
    })?;
    Ok(map.at(0, 0).shape().get())
}

fn setting(left: u8, right: u8, above: u8) -> Setting {
    Setting {
        first_column: false,
        zero_height: false,
        left: shape(left),
        right: shape(right),
        above: shape(above),
    }
}

/// The shape a fold picks for the shapes of the three neighbours.
fn chosen(fold: &Fold, left: u8, right: u8, above: u8) -> u8 {
    fold.choose(setting(left, right, above)).get()
}

/// The shape a fold picks in the first column, whatever the neighbours are.
fn in_first_column(fold: &Fold, left: u8, right: u8) -> u8 {
    let setting = Setting {
        first_column: true,
        ..setting(left, right, 0)
    };
    fold.choose(setting).get()
}

#[test]
fn a_square_that_does_not_fold_has_the_shape_of_how_its_corners_lie() {
    assert_eq!(shape_of(0, 0, 0), Ok(0));
    assert_eq!(shape_of(1, 2, 1), Ok(1));
    assert_eq!(shape_of(1, 1, 0), Ok(2));
    assert_eq!(shape_of(1, 0, -1), Ok(3));
    assert_eq!(shape_of(0, -1, -1), Ok(4));
    assert_eq!(shape_of(-1, -1, 0), Ok(6));
    assert_eq!(shape_of(-1, 0, 1), Ok(7));
    assert_eq!(shape_of(0, 1, 1), Ok(8));
    assert_eq!(shape_of(1, 0, 0), Ok(31));
    assert_eq!(shape_of(0, 0, 1), Ok(32));
    assert_eq!(shape_of(0, 0, -1), Ok(33));
    assert_eq!(shape_of(-1, 0, 0), Ok(34));
    assert_eq!(shape_of(-1, -1, -1), Ok(39));
}

#[test]
fn a_bottom_corner_two_below_the_top_is_shape_5_whatever_the_others_do() {
    assert_eq!(shape_of(-1, -2, -1), Ok(5));
    assert_eq!(shape_of(0, -2, 0), Ok(5));
    assert_eq!(shape_of(3, -2, -4), Ok(5));
}

#[test]
fn corners_no_shape_fits_are_an_error() {
    let steep = Rise {
        right: 2,
        bottom: 0,
        left: 0,
    };
    assert_eq!(
        shape_of(2, 0, 0),
        Err(NoShape {
            x: 0,
            z: 0,
            rise: steep
        })
    );
    assert!(shape_of(1, 2, 0).is_err());
    assert!(shape_of(0, 2, 0).is_err());
    assert!(shape_of(-1, 1, -1).is_err());

    let far = plain(4, 3, |x, z| if (x, z) == (3, 1) { BASE + 2 } else { BASE }).unwrap_err();
    assert_eq!((far.x, far.z), (2, 0));
    assert_eq!(
        far.to_string(),
        "the square at (2, 0) has its right, bottom and left corners +0, +2 and +0 levels from its top \
         corner, which no shape fits"
    );
}

#[test]
fn a_fold_in_a_one_square_grid_takes_its_first_column_shape() {
    assert_eq!(shape_of(0, 1, 0), Ok(35));
    assert_eq!(shape_of(1, 1, 1), Ok(37));
    assert_eq!(shape_of(0, -1, 0), Ok(41));
    assert_eq!(shape_of(-1, 0, -1), Ok(44));
    assert_eq!(shape_of(1, 0, 1), Ok(45));
}

#[test]
fn a_raised_bottom_corner_is_35_at_height_0_in_column_0_or_beside_a_listed_neighbour() {
    let fold = &BOTTOM_RAISED;
    assert_eq!(chosen(fold, 1, 1, 0), 36);
    let at_zero = Setting {
        zero_height: true,
        ..setting(1, 1, 0)
    };
    assert_eq!(fold.choose(at_zero).get(), 35);
    assert_eq!(in_first_column(fold, 1, 1), 35);
    for left in [0, 6, 28, 29, 32, 33, 37, 38, 39, 40] {
        assert_eq!(chosen(fold, left, 1, 0), 35, "left {left}");
    }
    for right in [0, 4, 27, 29, 30, 31, 34, 37, 38, 39, 40] {
        assert_eq!(chosen(fold, 1, right, 0), 35, "right {right}");
    }
    assert_eq!(chosen(fold, 4, 6, 0), 36);
    assert_eq!(chosen(fold, 27, 28, 39), 36);
}

#[test]
fn a_lowered_bottom_corner_is_42_only_between_shapes_6_and_4() {
    let fold = &BOTTOM_LOWERED;
    assert_eq!(chosen(fold, 6, 4, 0), 42);
    assert_eq!(chosen(fold, 4, 6, 0), 41);
    assert_eq!(chosen(fold, 6, 0, 0), 41);
    assert_eq!(chosen(fold, 0, 4, 0), 41);
    assert_eq!(in_first_column(fold, 0, 4), 41);
}

#[test]
fn a_lowered_top_corner_is_37_in_column_0_or_beside_a_listed_neighbour() {
    let fold = &TOP_LOWERED;
    assert_eq!(chosen(fold, 0, 0, 0), 38);
    assert_eq!(in_first_column(fold, 0, 0), 37);
    assert_eq!(chosen(fold, 7, 3, 0), 37);
    assert_eq!(chosen(fold, 8, 2, 0), 37);
    assert_eq!(chosen(fold, 8, 0, 0), 38);
    assert_eq!(chosen(fold, 0, 2, 0), 38);
    for left in [1, 7, 30, 34, 35, 36, 43, 44] {
        assert_eq!(chosen(fold, left, 0, 0), 37, "left {left}");
    }
    for right in [1, 3, 29, 33, 35, 36, 43, 44] {
        assert_eq!(chosen(fold, 0, right, 0), 37, "right {right}");
    }
    assert_eq!(chosen(fold, 3, 7, 1), 38);
}

#[test]
fn raised_sides_take_the_first_rule_that_fits() {
    let fold = &SIDES_RAISED;
    assert_eq!(in_first_column(fold, 44, 44), 45, "rule 1");
    assert_eq!(chosen(fold, 44, 44, 0), 46, "rule 2");
    for (left, right) in [(34, 3), (7, 33), (34, 33), (43, 3), (7, 43)] {
        assert_eq!(chosen(fold, left, right, 0), 45, "rule 3, {left} and {right}");
    }
    assert_eq!(chosen(fold, 43, 44, 0), 46, "rule 4");
    assert_eq!(chosen(fold, 44, 43, 45), 46, "rule 4");
    assert_eq!(chosen(fold, 43, 44, 46), 45, "rule 7 once rule 4 is ruled out");
    assert_eq!(chosen(fold, 44, 43, 46), 45, "rule 9 once rule 4 is ruled out");
    assert_eq!(chosen(fold, 43, 33, 0), 45, "rule 5");
    assert_eq!(chosen(fold, 34, 43, 0), 45, "rule 5");
    assert_eq!(chosen(fold, 43, 43, 45), 45, "rule 6");
    assert_eq!(chosen(fold, 43, 43, 0), 46, "rule 7 once rule 6 is ruled out");
    for left in [1, 8, 30, 34, 35, 36, 37, 43] {
        assert_eq!(chosen(fold, left, 44, 46), 45, "rule 7, left {left}");
        assert_eq!(chosen(fold, left, 0, 0), 46, "rule 7, left {left}");
    }
    assert_eq!(chosen(fold, 0, 0, 0), 45, "rule 8");
    for right in [1, 2, 29, 33, 35, 36, 38, 43] {
        assert_eq!(chosen(fold, 0, right, 0), 46, "rule 10, right {right}");
        assert_eq!(chosen(fold, 44, right, 46), 45, "rule 9, right {right}");
    }
}

#[test]
fn lowered_sides_take_the_first_rule_that_fits() {
    let fold = &SIDES_LOWERED;
    assert_eq!(in_first_column(fold, 45, 46), 44, "rule 1");
    assert_eq!(chosen(fold, 46, 46, 0), 44, "rule 2");
    assert_eq!(chosen(fold, 45, 46, 0), 43, "rule 3");
    assert_eq!(chosen(fold, 46, 45, 44), 43, "rule 3");
    assert_eq!(chosen(fold, 45, 46, 43), 44, "rule 9 once rule 3 is ruled out");
    assert_eq!(chosen(fold, 46, 45, 43), 44, "rule 12 once rule 3 is ruled out");
    for left in [31, 45, 46] {
        assert_eq!(chosen(fold, left, 32, 43), 43, "rule 4, left {left}");
    }
    assert_eq!(chosen(fold, 31, 45, 43), 43, "rule 5");
    assert_eq!(chosen(fold, 31, 46, 43), 43, "rule 5");
    assert_eq!(chosen(fold, 45, 2, 43), 43, "rule 6");
    assert_eq!(chosen(fold, 46, 2, 43), 43, "rule 6");
    assert_eq!(chosen(fold, 45, 45, 44), 44, "rule 7");
    for left in [4, 5, 27, 31, 41, 42, 45] {
        assert_eq!(chosen(fold, left, 6, 0), 43, "rule 9, left {left}");
        assert_eq!(chosen(fold, left, 7, 0), 43, "rule 9, left {left}");
        assert_eq!(chosen(fold, left, 0, 0), 44, "rule 9, left {left}");
    }
    assert_eq!(chosen(fold, 0, 0, 0), 43, "rule 10");
    for right in [5, 6, 28, 32, 41, 42, 45] {
        assert_eq!(chosen(fold, 0, right, 0), 44, "rule 12, right {right}");
        assert_eq!(chosen(fold, 3, right, 0), 43, "rule 11, right {right}");
    }
}

#[test]
fn lowered_sides_between_two_45s_are_43_without_reading_ahead() {
    assert_eq!(chosen(&SIDES_LOWERED, 45, 45, 0), 43);
    assert_eq!(chosen(&SIDES_LOWERED, 45, 45, 43), 43);
}

/// A grid with one point raised and one lowered, far enough apart to leave each alone.
fn bump_and_dip(x: u8, z: u8) -> u8 {
    match (x, z) {
        (2, 2) => BASE + 1,
        (5, 5) => BASE - 1,
        _ => BASE,
    }
}

#[test]
fn the_squares_round_a_bump_and_a_dip_take_their_shapes_row_by_row() {
    let map = plain(8, 8, bump_and_dip).unwrap();
    insta::assert_snapshot!(shapes(&map));
}

#[test]
fn a_fold_reads_the_shapes_the_pass_gave_to_earlier_squares() {
    let ridge = plain(6, 6, |x, z| if x == z { BASE + 1 } else { BASE }).unwrap();
    insta::assert_snapshot!(shapes(&ridge));
}

#[test]
fn the_last_column_and_row_have_no_shape() {
    let map = plain(4, 4, |_, _| BASE).unwrap();
    let sloped = plain(4, 4, |x, z| x + z).unwrap();
    for i in 0..4 {
        assert_eq!(sloped.at(3, i).shape().get(), 0);
        assert_eq!(sloped.at(i, 3).shape().get(), 0);
        assert_eq!(map.at(3, i).shape().get(), 0);
    }
    assert_eq!(sloped.at(2, 2).shape().get(), 1);
}

#[test]
fn a_set_holds_the_shapes_it_was_given_and_its_inverse_the_rest() {
    let set = ShapeSet::of(&[0, 7, 46]);
    let held: Vec<u8> = SquareShape::all()
        .filter(|shape| set.holds(*shape))
        .map(SquareShape::get)
        .collect();
    assert_eq!(held, [0, 7, 46]);
    assert!(SquareShape::all().all(|shape| set.holds(shape) != set.inverse().holds(shape)));
    assert!(SquareShape::all().all(|shape| ShapeSet::ALL.holds(shape)));
}
