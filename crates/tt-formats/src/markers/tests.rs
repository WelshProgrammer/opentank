use super::*;

fn plain(number: usize) -> (char, [u8; 4]) {
    ('O', [u8::try_from(number).unwrap(), 3, 8, 16])
}

/// The text of 123 markers with `line` in the place of its first line.
fn with_first_line(line: &str) -> Vec<u8> {
    let rest = String::from_utf8(text(plain)).unwrap();
    rest.replacen("MARKER_0,O,0,3,8,16", line, 1).into_bytes()
}

#[test]
fn a_line_is_a_marker_whatever_its_name_says() {
    let table = MarkerTable::parse(&text(plain)).unwrap();
    assert_eq!(table.markers().len(), 123);
    let marker = table.get(117).unwrap();
    assert_eq!(
        marker.rectangle,
        Rectangle {
            u0: 117,
            v0: 3,
            u1: 124,
            v1: 18
        }
    );
    assert_eq!(table.get(123), None);
}

#[test]
fn each_letter_gives_a_markers_flags_which_are_not_a_frames() {
    let letters = ['O', '/', 'H', 'C', '^', 'D', '+', 'S', '-'];
    let table = MarkerTable::parse(&text(|number| (letters[number % 9], [0, 0, 1, 1]))).unwrap();
    let flags: Vec<Option<u16>> = table.markers()[..9]
        .iter()
        .map(|marker| marker.flags().map(|flags| flags.bits()))
        .collect();
    let given = [18, 8_218, 8_218, 16_410, 16_410, 24_602, 4_114, 4_114].map(Some);
    assert_eq!(flags[..8], given);
    assert_eq!(flags[8], None, "kind 5 leaves the record's flags as they were");
}

#[test]
fn the_last_group_of_a_line_stands_and_a_line_with_none_is_refused() {
    let table = MarkerTable::parse(&with_first_line("TWO, O,1,2,3,4,^,10,20,30,40")).unwrap();
    let first = table.markers()[0];
    assert_eq!(first.kind, FrameKind::Blend2);
    assert_eq!(
        first.rectangle,
        Rectangle {
            u0: 10,
            v0: 20,
            u1: 39,
            v1: 59
        }
    );
    assert_eq!(table.markers()[1].rectangle.u0, 1, "the second line is marker 1");

    assert_eq!(MarkerTable::parse(&with_first_line("NAME")), Err(Error::Empty(0)));
}

#[test]
fn a_malformed_text_is_refused() {
    let fault = |line: &str| MarkerTable::parse(&with_first_line(line));
    let at_0 = |fault: Fault| Err(Error::Line { line: 0, fault });
    assert_eq!(fault("N,Q,1,2,3,4"), at_0(Fault::Letter));
    assert_eq!(fault("N,O,1,2,3"), at_0(Fault::Short));
    assert_eq!(fault("N,O,1,2,x,4"), at_0(Fault::Number));
    let off_the_page = Fault::Rectangle {
        x: 250,
        y: 0,
        width: 7,
        height: 1,
    };
    assert_eq!(fault("N,O,250,0,7,1"), at_0(off_the_page));

    let whole = text(plain);
    assert_eq!(MarkerTable::parse(&whole[..whole.len() - 1]), Err(Error::NoEnd));
    let mut trailing = whole.clone();
    trailing.extend_from_slice(b"\r\nMORE,O,1,1,1,1*");
    assert_eq!(
        MarkerTable::parse(&trailing),
        MarkerTable::parse(&whole),
        "nothing after the end mark is read"
    );
    let short = String::from_utf8(whole).unwrap();
    let short = short.replace("\r\nMARKER_122,O,122,3,8,16*", "*");
    assert_eq!(MarkerTable::parse(short.as_bytes()), Err(Error::Count(122)));
}
