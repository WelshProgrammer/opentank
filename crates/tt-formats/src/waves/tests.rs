use super::*;

fn preset(number: u8) -> WavePreset {
    let period = NonZeroU8::new(1 + number).unwrap();
    WavePreset {
        x_angle: i16::from(number),
        z_angle: -i16::from(number),
        x_speed: 15,
        z_speed: 20 + i16::from(number),
        x_period: period,
        z_period: NonZeroU8::new(19).unwrap(),
        x_amplitude: Fixed(i32::from(number) * Fixed::ONE.0 / 2),
        z_amplitude: Fixed(Fixed::ONE.0 / 4),
    }
}

fn presets() -> [WavePreset; WavePresets::COUNT] {
    std::array::from_fn(|number| preset(u8::try_from(number).unwrap()))
}

fn lines(lines: &[&str]) -> String {
    lines.join("\r\n")
}

fn twelve(line: &str) -> String {
    format!("{}*", lines(&[line; 12]))
}

#[test]
fn twelve_lines_before_the_mark_are_the_presets() {
    let parsed = WavePresets::parse(&text(&presets())).unwrap();
    assert_eq!(parsed.presets(), &presets());
    assert_eq!(parsed, WavePresets::new(presets()));
}

#[test]
fn a_name_ends_at_a_comma_or_at_the_white_space_before_the_numbers() {
    let with_comma = twelve("CALM \t, 0, 0, 15, 15, 1, 19, 2.5, 0");
    let without = twelve("CALM \t\t0, 0, 15, 15, 1, 19, 2.5, 0");
    let parsed = WavePresets::parse(with_comma.as_bytes()).unwrap();
    assert_eq!(WavePresets::parse(without.as_bytes()), Ok(parsed));
    let [first, ..] = parsed.presets();
    assert_eq!(first.x_amplitude, Fixed(163_840));
    assert_eq!(first.z_amplitude, Fixed::ZERO);
    assert_eq!((first.x_period.get(), first.z_period.get()), (1, 19));
}

#[test]
fn what_follows_the_mark_is_not_read() {
    let mut bytes = text(&presets());
    bytes.extend_from_slice(b"\r\nnot, a, preset\r\n\xff");
    assert_eq!(WavePresets::parse(&bytes), Err(Error::NotAscii(bytes.len() - 1)));
    bytes.pop();
    assert!(WavePresets::parse(&bytes).is_ok());
}

#[test]
fn an_amplitude_is_a_decimal_of_whole_65_536ths() {
    let fixed = |text: &str| sixteen_sixteen(text).map(|value| value.0);
    assert_eq!(fixed("0"), Some(0));
    assert_eq!(fixed("4"), Some(262_144));
    assert_eq!(fixed("4.5"), Some(294_912));
    assert_eq!(fixed("0.25"), Some(16_384));
    assert_eq!(fixed("2."), Some(131_072));
    assert_eq!(fixed("0.0000152587890625"), Some(1));
    assert_eq!(fixed("32767.5"), Some(i32::MAX - 32_767));
    assert_eq!(fixed("0.1"), None);
    assert_eq!(fixed("32768"), None);
    assert_eq!(fixed(".5"), None);
    assert_eq!(fixed("-1"), None);
    assert_eq!(fixed("1.2.3"), None);
    assert_eq!(fixed("1e3"), None);
    assert_eq!(fixed(""), None);
}

#[test]
fn a_malformed_text_is_refused() {
    let parse = |text: &str| WavePresets::parse(text.as_bytes());
    let fault = |line: &str| match parse(&twelve(line)) {
        Err(Error::Line { line: 0, fault }) => fault,
        other => panic!("{other:?}"),
    };
    let good = "A, 0, 0, 15, 15, 1, 19, 2.5, 0";
    assert!(parse(&twelve(good)).is_ok());
    assert_eq!(parse(&lines(&[good; 12])), Err(Error::NoEnd));
    assert_eq!(parse(&format!("{}*", lines(&[good; 11]))), Err(Error::Count(11)));
    assert_eq!(parse(&format!("{}*", lines(&[good; 13]))), Err(Error::Count(13)));
    assert_eq!(fault("A, 0, 0, 15, 15, 1, 19, 2.5"), Fault::Fields(8));
    assert_eq!(fault("A, 0, 0, 15, 15, 1, 19, 2.5, 0, 0"), Fault::Fields(10));
    assert_eq!(fault(", 0, 0, 15, 15, 1, 19, 2.5, 0"), Fault::Name);
    assert_eq!(fault("A, x, 0, 15, 15, 1, 19, 2.5, 0"), Fault::Number("x angle"));
    assert_eq!(
        fault("A, 0, 40000, 15, 15, 1, 19, 2.5, 0"),
        Fault::Number("z angle")
    );
    assert_eq!(fault("A, 0, 0, 1.5, 15, 1, 19, 2.5, 0"), Fault::Number("x speed"));
    assert_eq!(fault("A, 0, 0, 15, , 1, 19, 2.5, 0"), Fault::Number("z speed"));
    assert_eq!(fault("A, 0, 0, 15, 15, 0, 19, 2.5, 0"), Fault::Period("x period"));
    assert_eq!(
        fault("A, 0, 0, 15, 15, 1, 256, 2.5, 0"),
        Fault::Period("z period")
    );
    assert_eq!(
        fault("A, 0, 0, 15, 15, 1, 19, 0.3, 0"),
        Fault::Amplitude("x amplitude")
    );
    assert_eq!(
        fault("A, 0, 0, 15, 15, 1, 19, 2.5, -1"),
        Fault::Amplitude("z amplitude")
    );
}
