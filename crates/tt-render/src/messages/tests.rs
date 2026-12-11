use super::*;

fn text(characters: &str) -> Vec<u16> {
    characters.encode_utf16().collect()
}

fn typing(typed: &str, next: Option<char>) -> Line {
    Line::Typing {
        typed: text(typed),
        next: next.map(|next| u16::try_from(u32::from(next)).unwrap()),
    }
}

#[test]
fn a_text_types_itself_out_two_characters_a_frame_with_a_click_each() {
    let mut messages = Messages::default();
    assert_eq!(messages.pass(), 0);
    assert_eq!(messages.drawn(), []);
    messages.put(&text("GO NOW"));
    assert_eq!(messages.pass(), 1);
    assert_eq!(messages.drawn(), [typing("", Some('G'))]);
    assert_eq!(messages.pass(), 1);
    assert_eq!(messages.drawn(), [typing("GO", Some(' '))]);
    assert_eq!(messages.pass(), 1);
    assert_eq!(
        messages.drawn(),
        [typing("GO N", Some('O'))],
        "4 + 2 is not below 6"
    );
    assert_eq!(messages.pass(), 0);
    assert_eq!(messages.drawn(), [Line::Whole(text("GO NOW"))]);
}

#[test]
fn the_box_stays_200_frames_after_the_last_text_and_goes_on_the_frame_after() {
    let mut messages = Messages::default();
    messages.put(&text("A"));
    messages.pass();
    for _ in 0..200 {
        messages.pass();
        assert_eq!(messages.drawn().len(), 1);
    }
    assert_eq!(messages.last, Some(0));
    messages.pass();
    assert_eq!(messages.drawn(), []);
    assert_eq!(messages.last, None, "emptied on the frame after");
    messages.put(&[]);
    messages.pass();
    assert_eq!(
        messages.drawn(),
        [typing("", None)],
        "an empty text shows the box again"
    );
}

#[test]
fn a_line_waits_for_those_above_it_and_a_fifth_moves_the_others_up() {
    let mut messages = Messages::default();
    for line in ["AAAA", "BBB", "CCC", "DDD"] {
        messages.put(&text(line));
    }
    messages.pass();
    assert_eq!(messages.drawn(), [typing("", Some('A'))]);
    messages.pass();
    assert_eq!(
        messages.drawn(),
        [typing("AA", Some('A')), typing("", Some('B'))],
        "line 1 starts on the frame line 0 ends"
    );
    messages.pass();
    messages.pass();
    assert_eq!(messages.last, Some(3));
    assert_eq!(messages.done, [true, true, true, false]);
    assert_eq!(messages.counts[3], 2);
    messages.put(&text("EEEEEE"));
    messages.pass();
    assert_eq!(
        messages
            .lines
            .map(|line| String::from_utf16(text_of(&line)).unwrap()),
        ["BBB", "CCC", "DDD", "EEEEEE"]
    );
    assert_eq!(
        messages.drawn(),
        [
            Line::Whole(text("BBB")),
            Line::Whole(text("CCC")),
            Line::Whole(text("DDD")),
            typing("EE", Some('E')),
        ],
        "the counts and flags stay with their places, so EEEEEE goes on from DDD's 2"
    );
}

#[test]
fn the_ring_holds_19_texts_of_149_characters_and_gives_one_a_frame() {
    let mut messages = Messages::default();
    for _ in 0..20 {
        messages.put(&[u16::from(b'X'); 200]);
    }
    assert_eq!(messages.ring.len(), 19);
    assert!(messages.ring.iter().all(|text| text.len() == 149));
    messages.pass();
    assert_eq!(messages.ring.len(), 18);
}

#[test]
fn emptying_the_box_keeps_the_counts_and_the_flags() {
    let mut messages = Messages::default();
    messages.put(&text("ABCDEF"));
    messages.pass();
    messages.pass();
    messages.empty();
    assert_eq!((messages.last, messages.timer, messages.counts[0]), (None, 0, 4));
    messages.put(&text("WXYZ"));
    messages.pass();
    assert_eq!(messages.drawn(), [typing("WXYZ", None)], "typing goes on from 4");
    messages.pass();
    assert_eq!(messages.drawn(), [Line::Whole(text("WXYZ"))]);
}

#[test]
fn a_line_keeps_what_an_older_longer_text_left_past_its_end() {
    let mut messages = Messages::default();
    messages.put(&text("ABCDEFG"));
    for _ in 0..4 {
        messages.pass();
    }
    assert!(messages.done[0]);
    messages.empty();
    assert_eq!(
        text_of(&messages.lines[0]),
        [],
        "only the first character is cleared"
    );
    assert_eq!(messages.lines[0][1], u16::from(b'B'));
    messages.counts[0] = 4;
    messages.done[0] = false;
    messages.put(&text("XY"));
    messages.pass();
    assert_eq!(
        messages.drawn(),
        [typing("XY", Some('E'))],
        "a count past the new text's end shows it whole and the old text's character there"
    );
    assert_eq!((messages.counts[0], messages.done[0]), (0, true));
}
