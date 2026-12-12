use serde::Deserialize;

use super::*;

const PLAIN: Kind<0> = Kind {
    magic: *b"TEST",
    format: 1,
    oldest: 1,
    compressed: false,
};

const PACKED: Kind<1> = Kind {
    magic: *b"PACK",
    format: 3,
    oldest: 3,
    compressed: true,
};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Value {
    flag: bool,
    count: u32,
    name: String,
    rows: Vec<u16>,
}

fn value() -> Value {
    Value {
        flag: false,
        count: 1_234,
        name: "A SAVED GAME".to_owned(),
        rows: (0..40).collect(),
    }
}

/// The bytes before the payload of a save of `kind` with no header of its own.
fn header_length<const H: usize>() -> usize {
    MAGIC_LENGTH + FORMAT_LENGTH + H + 1 + ENGINE.len()
}

/// The longest run of positions at which `a` and `b` hold the same byte.
fn longest_equal_run(a: &[u8], b: &[u8]) -> usize {
    let mut longest = 0;
    let mut run = 0;
    for (x, y) in a.iter().zip(b) {
        run = if x == y { run + 1 } else { 0 };
        longest = longest.max(run);
    }
    longest
}

#[test]
fn the_generator_is_splitmix64() {
    let mut stream = SplitMix64(0);
    assert_eq!(stream.next_u64(), 0xE220_A839_7B1D_CDAF);
    assert_eq!(stream.next_u64(), 0x6E78_9E6A_A1B9_65F4);
}

#[test]
fn the_engine_is_the_workspace_version_unless_the_build_names_one() {
    match option_env!("OPENTANK_VERSION") {
        Some(release) => assert_eq!(ENGINE, release),
        None => assert_eq!(ENGINE, env!("CARGO_PKG_VERSION")),
    }
}

#[test]
fn a_save_of_each_kind_comes_back_with_its_header_and_the_engine_s_version() {
    let bytes = PLAIN.seal([], &value()).unwrap();
    assert_eq!(bytes[..6], [&b"TEST"[..], &[1, 0]].concat());
    assert_eq!(usize::from(bytes[6]), ENGINE.len());
    let opened = PLAIN.open(&bytes).unwrap();
    assert_eq!((opened.format, opened.engine.as_str()), (1, ENGINE));
    assert_eq!(opened.decode::<Value>().unwrap(), value());

    let bytes = PACKED.seal([27], &value()).unwrap();
    assert_eq!(bytes[..7], [&b"PACK"[..], &[3, 0, 27]].concat());
    let opened = PACKED.open(&bytes).unwrap();
    assert_eq!(opened.header, [27]);
    assert_eq!(opened.decode::<Value>().unwrap(), value());
}

#[test]
fn a_save_by_another_version_of_the_engine_opens() {
    for other in ["0.1.0", "0.1.0-rc3", "9.9.9-rc1"] {
        let mut bytes = PLAIN.magic.to_vec();
        bytes.extend_from_slice(&PLAIN.format.to_le_bytes());
        bytes.push(u8::try_from(other.len()).unwrap());
        bytes.extend_from_slice(other.as_bytes());
        let mut payload = postcard::to_stdvec(&value()).unwrap();
        let checksum = checksum(&bytes, &payload);
        scramble(&mut payload, checksum);
        bytes.extend_from_slice(&payload);
        bytes.extend_from_slice(&checksum.to_le_bytes());
        let opened = PLAIN.open(&bytes).unwrap();
        assert_eq!(opened.engine, other);
        assert_eq!(opened.decode::<Value>().unwrap(), value());
    }
}

#[test]
fn the_payload_is_not_left_in_the_clear() {
    let bytes = PLAIN.seal([], &value()).unwrap();
    let clear = postcard::to_stdvec(&value()).unwrap();
    assert!(
        !bytes
            .windows(4)
            .any(|window| clear.windows(4).any(|part| part == window))
    );
    assert!(!bytes.windows(4).any(|window| window == b"SAVE"));
}

/// Checks that a save of `kind` with any one byte changed does not open.
fn every_change_is_refused<const H: usize>(kind: &Kind<H>, header: [u8; H]) {
    let bytes = kind.seal(header, &value()).unwrap();
    for at in 0..bytes.len() {
        for flip in [1, 128, 255] {
            let mut changed = bytes.clone();
            changed[at] ^= flip;
            assert!(kind.open(&changed).is_err(), "byte {at} taken by {flip}");
        }
    }
}

#[test]
fn a_save_with_any_one_byte_changed_is_refused() {
    every_change_is_refused(&PLAIN, []);
    every_change_is_refused(&PACKED, [5]);
}

#[test]
fn two_saves_that_differ_in_one_value_differ_all_through_the_payload() {
    let header = header_length::<0>();
    let a = PLAIN.seal([], &value()).unwrap();
    let changed = Value {
        flag: true,
        ..value()
    };
    let b = PLAIN.seal([], &changed).unwrap();
    assert_eq!(a.len(), b.len());
    assert_eq!(a[..header], b[..header]);
    assert!(longest_equal_run(&a[header..], &b[header..]) < 3);

    let header = header_length::<1>();
    let a = PACKED.seal([0], &value()).unwrap();
    let b = PACKED.seal([0], &changed).unwrap();
    assert!(longest_equal_run(&a[header..], &b[header..]) < 3);
}

#[test]
fn the_same_value_seals_to_the_same_bytes() {
    assert_eq!(
        PACKED.seal([9], &value()).unwrap(),
        PACKED.seal([9], &value()).unwrap()
    );
}

#[test]
fn a_format_outside_the_kind_s_range_is_refused_from_its_header_alone() {
    let mut bytes = PLAIN.seal([], &value()).unwrap();
    bytes[4] = 2;
    bytes.truncate(6);
    assert_eq!(
        PLAIN.open(&bytes),
        Err(Refused::Format {
            found: 2,
            oldest: 1,
            newest: 1
        })
    );
    bytes[4] = 0;
    assert!(matches!(
        PLAIN.open(&bytes),
        Err(Refused::Format { found: 0, .. })
    ));
}

#[test]
fn a_kind_reads_the_older_formats_it_keeps() {
    let older = Kind { format: 1, ..PLAIN };
    let newer = Kind {
        format: 2,
        oldest: 1,
        ..PLAIN
    };
    let opened = newer.open(&older.seal([], &value()).unwrap()).unwrap();
    assert_eq!(opened.format, 1);
    assert_eq!(opened.decode::<Value>().unwrap(), value());
    assert!(matches!(
        older.open(&newer.seal([], &value()).unwrap()),
        Err(Refused::Format { found: 2, .. })
    ));
}

#[test]
fn a_file_of_another_kind_or_too_short_is_no_save() {
    let bytes = PLAIN.seal([], &value()).unwrap();
    assert_eq!(PACKED.open(&bytes), Err(Refused::NotASave));
    assert_eq!(PLAIN.open(b"TES"), Err(Refused::NotASave));
    assert_eq!(
        PLAIN.open(&bytes[..header_length::<0>() + 3]),
        Err(Refused::NotASave)
    );
}

#[test]
fn a_payload_that_does_not_decode_or_has_bytes_left_over_is_broken() {
    let bytes = PLAIN.seal([], &(value(), 7_u8)).unwrap();
    let opened = PLAIN.open(&bytes).unwrap();
    assert_eq!(
        opened.decode::<Value>(),
        Err(Refused::Broken(
            "the value leaves 1 of the payload's bytes unread".to_owned()
        ))
    );
    let bytes = PLAIN.seal([], &[255_u8; 3]).unwrap();
    assert!(matches!(
        PLAIN.open(&bytes).unwrap().decode::<Value>(),
        Err(Refused::Broken(_))
    ));
}

/// What format 1 of [`Named`]'s kind holds: the value without its name.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Unnamed(u32);

/// A value whose kind has two formats and a header of one byte.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Named(u32, String);

impl Save<1> for Named {
    const KIND: Kind<1> = Kind {
        magic: *b"NAME",
        format: 2,
        oldest: 1,
        compressed: false,
    };

    fn from_older(opened: &Opened<1>) -> Result<Self, Refused> {
        let Unnamed(count) = opened.decode()?;
        Ok(Self(count, "UNNAMED".to_owned()))
    }
}

impl Save for Value {
    const KIND: Kind<0> = PLAIN;
}

#[test]
fn a_value_seals_and_opens_as_its_kind_does() {
    let bytes = value().seal([]).unwrap();
    assert_eq!(bytes, PLAIN.seal([], &value()).unwrap());
    assert_eq!(Value::open(&bytes), Ok(value()));
    assert_eq!(Value::open(b"TES"), Err(Refused::NotASave));
    let other = PLAIN.seal([], &[255_u8; 3]).unwrap();
    assert!(matches!(Value::open(&other), Err(Refused::Broken(_))));
}

#[test]
fn a_value_of_an_older_format_comes_through_its_own_reading_of_it() {
    let named = Named(7, "SEVEN".to_owned());
    let bytes = named.seal([4]).unwrap();
    let opened = Named::KIND.open(&bytes).unwrap();
    assert_eq!(opened.header, [4]);
    assert_eq!(Named::of(&opened), Ok(named));
    assert_eq!(Named::open(&bytes), Ok(Named(7, "SEVEN".to_owned())));

    let format_1 = Kind {
        format: 1,
        ..Named::KIND
    };
    let older = format_1.seal([4], &Unnamed(7)).unwrap();
    assert_eq!(Named::open(&older), Ok(Named(7, "UNNAMED".to_owned())));
    let newest_as_older = format_1.seal([4], &Named(7, "SEVEN".to_owned())).unwrap();
    assert!(matches!(Named::open(&newest_as_older), Err(Refused::Broken(_))));
}
