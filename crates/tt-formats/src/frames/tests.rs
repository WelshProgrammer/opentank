use super::*;

fn plain(number: usize) -> (char, [u8; 4]) {
    let low = u8::try_from(number % 200).unwrap();
    ('O', [low, 3, 8, 16])
}

#[test]
fn frames_are_numbered_across_the_lines_whatever_the_header_says() {
    let table = FrameTable::parse(&text(7, plain)).unwrap();
    assert_eq!(table.frames().len(), 631);
    let frame = table.get(207).unwrap();
    assert_eq!(
        frame.rectangle,
        Rectangle {
            u0: 7,
            v0: 3,
            u1: 14,
            v1: 18
        }
    );
    assert_eq!(table.get(631), None);
}

#[test]
fn each_letter_gives_its_kinds_flags() {
    let letters = ['O', '/', 'H', 'C', '^', 'D', '+', 'S', '-'];
    let table = FrameTable::parse(&text(9, |number| (letters[number % 9], [0, 0, 1, 1]))).unwrap();
    let flags: Vec<u16> = table.frames()[..9]
        .iter()
        .map(|frame| frame.kind.flags().bits())
        .collect();
    assert_eq!(
        flags,
        [16, 8_216, 8_216, 16_408, 16_408, 4_112, 24_600, 24_600, 32_792]
    );
}

/// The text of 631 frames with `line` as its first line, which is to hold one frame.
fn with_first_line(line: &str) -> Vec<u8> {
    let rest = String::from_utf8(text(630, plain)).unwrap();
    let rest = rest.replace(",O,30,3,8,16*", "*");
    format!("{line}\r\n{rest}").into_bytes()
}

#[test]
fn spaces_before_a_letter_or_a_number_are_passed_over() {
    let table = FrameTable::parse(&with_first_line("a b\tc,  S, 10,020,  3,4")).unwrap();
    let first = table.frames()[0];
    assert_eq!(first.kind, FrameKind::Blend3);
    assert_eq!(
        first.rectangle,
        Rectangle {
            u0: 10,
            v0: 20,
            u1: 12,
            v1: 23
        }
    );
}

#[test]
fn a_line_with_no_comma_adds_no_frames() {
    let mut item = b"no frames here\r\n\r\n".to_vec();
    item.extend(text(40, plain));
    assert_eq!(FrameTable::parse(&item).unwrap().frames().len(), 631);
}

#[test]
fn what_the_game_would_misread_is_refused() {
    let refused = |line: &str| FrameTable::parse(&with_first_line(line)).unwrap_err();
    let at_line_0 = |fault: Fault| Error::Line { line: 0, fault };
    assert_eq!(refused("h,Q,1,2,3,4"), at_line_0(Fault::Letter));
    assert_eq!(refused("h,OO,1,2,3,4"), at_line_0(Fault::Letter));
    assert_eq!(refused("h,O,1,2,3"), at_line_0(Fault::Short));
    assert_eq!(refused("h,O,1,2,3,4,"), at_line_0(Fault::Short));
    assert_eq!(refused("h,O,1,2,3,4x"), at_line_0(Fault::Number));
    assert_eq!(refused("h,O,256,2,3,4"), at_line_0(Fault::Number));
    assert_eq!(
        refused("h,O,250,2,7,4"),
        at_line_0(Fault::Rectangle {
            x: 250,
            y: 2,
            width: 7,
            height: 4
        })
    );
    assert_eq!(
        refused("h,O,1,2,0,4"),
        at_line_0(Fault::Rectangle {
            x: 1,
            y: 2,
            width: 0,
            height: 4
        })
    );

    let whole = text(40, plain);
    assert_eq!(FrameTable::parse(&whole[..whole.len() - 1]), Err(Error::NoEnd));
    let mut trailing = whole.clone();
    trailing.extend(b"\r\n");
    assert_eq!(FrameTable::parse(&trailing), Err(Error::Trailing));
    let short = String::from_utf8(whole).unwrap().replace(",O,30,3,8,16*", "*");
    assert_eq!(FrameTable::parse(short.as_bytes()), Err(Error::Count(630)));
}
