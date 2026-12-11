use super::*;

#[test]
fn a_product_drops_the_low_byte_of_each_factor() {
    let a = Matrix::new([[511, 256, 0, 7], [-1, 0, 0, 0], [0, 0, 65_536, -9]]);
    let b = Matrix::new([[512, 0, 0, 1_024], [0, 768, 0, 255], [0, 0, 131_072, -256]]);
    assert_eq!(
        a.product(&b),
        Matrix::new([[2, 3, 0, 11], [-2, 0, 0, -4], [0, 0, 131_072, -265]])
    );
}

#[test]
fn only_the_first_matrix_keeps_the_low_byte_of_its_translation() {
    let m = Matrix::new([
        [256, -512, 768, 5],
        [65_536, 0, -256, -6],
        [1_024, 2_048, 4_096, 7],
    ]);
    assert_eq!(m.product(&Matrix::IDENTITY), m);
    assert_eq!(
        Matrix::IDENTITY.product(&m),
        Matrix::new([
            [256, -512, 768, 0],
            [65_536, 0, -256, -256],
            [1_024, 2_048, 4_096, 0]
        ])
    );
}

#[test]
fn a_turn_product_reads_and_writes_no_fourth_column() {
    let scale = Matrix::new([
        [2 * Fixed::ONE.0, 0, 0, 77],
        [0, Fixed::ONE.0 / 2, 0, 88],
        [0, 0, Fixed::ONE.0, 99],
    ]);
    let turn = Matrix::new([
        [0, Fixed::ONE.0 + 255, 0, 5],
        [-Fixed::ONE.0, 0, 0, 6],
        [0, 0, Fixed::ONE.0, 7],
    ]);
    assert_eq!(
        scale.turn_product(&turn),
        Matrix::new([
            [0, 2 * Fixed::ONE.0, 0, 0],
            [-Fixed::ONE.0 / 2, 0, 0, 0],
            [0, 0, Fixed::ONE.0, 0]
        ])
    );
    assert_eq!(
        turn.turn_product(&scale),
        Matrix::new([
            [0, Fixed::ONE.0 / 2, 0, 0],
            [-2 * Fixed::ONE.0, 0, 0, 0],
            [0, 0, Fixed::ONE.0, 0]
        ]),
        "the first is on the left"
    );
}

#[test]
fn sums_wrap_at_32_bits() {
    let big = Matrix::new([[i32::MAX, 0, 0, i32::MAX], [0; 4], [0; 4]]);
    let [[first, .., last], ..] = *big.product(&big).rows();
    let f = factor(i32::MAX);
    assert_eq!(first, f.wrapping_mul(f));
    assert_eq!(last, i32::MAX.wrapping_add(f.wrapping_mul(f)));
}

#[test]
fn a_float_term_is_rounded_twice_with_ties_to_even() {
    assert_eq!(float_term(Fixed::ONE.0, 46_336), 46_336);
    assert_eq!(float_term(1, 32_768), 0);
    assert_eq!(float_term(3, 32_768), 2);
    assert_eq!(float_term(-3, 32_768), -2);
    assert_eq!(float_term(5, 32_768), 2);
    assert_eq!(float_term(384, -65_152), -382);
    // 2,147,483,647 × 46,336 / 65,536 is 1,518,338,047.29, which no single-precision float
    // holds: the nearest is 1,518,338,048.
    assert_eq!(float_term(i32::MAX, 46_336), 1_518_338_048);
}

#[test]
fn a_translation_replaces_the_fourth_column_and_nothing_else() {
    let matrix = Matrix::new([[1, 2, 3, 4], [5, 6, 7, 8], [9, 10, 11, 12]]);
    assert_eq!(matrix.translation(), [4, 8, 12]);
    let moved = matrix.with_translation([-1, 0, 70_000]);
    assert_eq!(
        moved,
        Matrix::new([[1, 2, 3, -1], [5, 6, 7, 0], [9, 10, 11, 70_000]])
    );
    assert_eq!(moved.translation(), [-1, 0, 70_000]);
}

#[test]
fn a_point_turns_about_y_towards_x_and_an_angle_of_0_leaves_it() {
    assert_eq!(turn_about_y((7, -9), 0, (Fixed::ONE.0, 0)), (7, -9));
    assert_eq!(turn_about_y((0, 1_000), 1_024, (Fixed::ONE.0, 0)), (1_000, 0));
    assert_eq!(turn_about_y((1_000, 0), 1_024, (Fixed::ONE.0, 0)), (0, -1_000));
    assert_eq!(turn_about_y((300, 500), 2_048, (0, -Fixed::ONE.0)), (-300, -500));
    // Halves round to the even number, each product on its own.
    assert_eq!(
        turn_about_y((3, 5), 512, (Fixed::ONE.0 / 2, Fixed::ONE.0 / 2)),
        (2 + 2, 2 - 2)
    );
    // z is rounded to a single-precision float first: 16,777,217 becomes 16,777,216.
    assert_eq!(
        turn_about_y((0, 16_777_217), 1_024, (Fixed::ONE.0, 0)),
        (16_777_216, 0)
    );
}
