use super::*;

#[test]
fn a_value_is_rounded_to_single_precision_before_it_is_rounded_to_a_whole_number() {
    assert_eq!(rounded(2.5), 2);
    assert_eq!(rounded(3.5), 4);
    assert_eq!(rounded(-2.5), -2);
    assert_eq!(
        rounded(16_777_217.0),
        16_777_216,
        "single precision holds 24 bits"
    );
    assert_eq!(rounded(2_147_483_520.0), 2_147_483_520);
    assert_eq!(rounded(-2_147_483_648.0), i32::MIN);
}

#[test]
fn a_rounding_past_32_bits_or_of_no_number_gives_the_lowest_value() {
    assert_eq!(rounded(2_147_483_648.0), i32::MIN, "past i32::MAX");
    assert_eq!(rounded(2_147_483_600.0), i32::MIN, "past i32::MAX once single");
    assert_eq!(rounded(1e12), i32::MIN);
    assert_eq!(rounded(-2_147_483_904.0), i32::MIN, "below i32::MIN");
    assert_eq!(rounded(-1e12), i32::MIN);
    assert_eq!(rounded(f64::INFINITY), i32::MIN);
    assert_eq!(rounded(f64::NEG_INFINITY), i32::MIN);
    assert_eq!(rounded(f64::NAN), i32::MIN);
}

#[test]
fn a_truncation_cuts_toward_0_and_keeps_the_low_32_bits() {
    assert_eq!(truncated(2.9), 2);
    assert_eq!(truncated(-2.9), -2);
    assert_eq!(truncated(2_147_483_647.9), i32::MAX);
    assert_eq!(truncated(2_147_483_648.0), i32::MIN, "past i32::MAX it wraps");
    assert_eq!(truncated(4_294_967_301.5), 5);
    assert_eq!(truncated(-2_147_483_649.0), i32::MAX, "below i32::MIN it wraps");
}

#[test]
fn a_truncation_past_64_bits_or_of_no_number_gives_0() {
    assert_eq!(truncated(9_223_372_036_854_775_808.0), 0);
    assert_eq!(truncated(-1e19), 0);
    assert_eq!(truncated(f64::INFINITY), 0);
    assert_eq!(truncated(f64::NEG_INFINITY), 0);
    assert_eq!(truncated(f64::NAN), 0);
}

#[test]
fn the_products_round_the_operands_their_names_say_first() {
    let (odd, three) = (16_777_217, 3 * 65_536);
    assert_eq!(float_term(odd, three), 50_331_652);
    assert_eq!(float_term_by_single(odd, three), 50_331_652);
    assert_eq!(float_term_by_single(three, odd), 50_331_648);
    assert_eq!(float_term_of_singles(odd, three), 50_331_648);
    assert_eq!(float_term(65_536 * 300, 65_536 * 300), i32::MIN, "past 32 bits");
}

#[test]
fn a_ratio_is_the_quotient_in_16_16_rounded_once() {
    assert_eq!(float_ratio(1, 2), 32_768);
    assert_eq!(float_ratio(1, 3), 21_845);
    assert_eq!(float_ratio(-2, 3), -43_691);
    assert_eq!(float_ratio(65_536, 65_536), 65_536);
    assert_eq!(float_ratio(1, 0), i32::MIN, "a quotient of no number");
    assert_eq!(float_ratio(0, 0), i32::MIN);
}
