use super::*;

fn chunk(id: &str, data: &[u8]) -> Vec<u8> {
    let mut out = id.as_bytes().to_vec();
    out.extend(u32::try_from(data.len()).unwrap().to_be_bytes());
    out.extend(data);
    if data.len() % 2 == 1 {
        out.push(0);
    }
    out
}

fn form(chunks: &[Vec<u8>]) -> Vec<u8> {
    chunk("FORM", &[b"CDAT".to_vec(), chunks.concat()].concat())
}

fn words(values: &[u16]) -> Vec<u8> {
    values.iter().flat_map(|value| value.to_be_bytes()).collect()
}

/// An item of `kind` and `id` at `place`, with one picture of each fill, an empty `BODY`
/// for a fill of 0, and `text` when given.
fn item(name: &str, kind: u8, id: u16, place: [u16; 4], fills: &[u8], text: Option<&[u8]>) -> Vec<u8> {
    let mut data = vec![0, kind];
    data.extend(words(&[id]));
    data.extend(words(&place));
    data.extend([0, 10]);
    data.extend(words(&[7, 9]));
    data.extend([0, 0]);
    let area = usize::from(place[2]) * usize::from(place[3]);
    let mut chunks = vec![chunk("DATA", &data)];
    for fill in fills {
        let body = if *fill == 0 {
            Vec::new()
        } else {
            vec![*fill; area + 2]
        };
        chunks.push(chunk("BODY", &body));
    }
    if let Some(text) = text {
        chunks.push(chunk("TEXT", text));
    }
    chunk(name, &chunks.concat())
}

fn screen() -> Vec<u8> {
    form(&[
        chunk(
            "PANL",
            &[chunk("DATA", &words(&[0, 0, 4, 3])), chunk("BODY", &[5; 12])].concat(),
        ),
        item("FEND", 0, 2, [10, 20, 3, 2], &[1, 2, 3, 0], None),
        item("NEND", 7, 104, [1, 1, 2, 2], &[4], None),
        item("FEND", 16, 332, [90, 424, 2, 1], &[6], Some(b"AB")),
        chunk("OFFS", &[0; 4]),
    ])
}

#[test]
fn a_screen_has_its_background_and_two_lists_in_the_reverse_of_the_files_order() {
    let bytes = screen();
    let screen = Screen::parse(&bytes).unwrap();
    assert_eq!(
        screen.background.place,
        Place {
            x: 0,
            y: 0,
            w: 4,
            h: 3
        }
    );
    assert_eq!(screen.background.pixels, [5; 12]);
    assert_eq!(
        screen.front.iter().map(|item| item.id).collect::<Vec<_>>(),
        [332, 2]
    );
    assert_eq!(screen.back.len(), 1);
    let button = &screen.front[1];
    assert_eq!(
        (button.kind, button.frames, button.kept),
        (ItemKind::Button, 10, [7, 9])
    );
    assert_eq!(
        button.place,
        Place {
            x: 10,
            y: 20,
            w: 3,
            h: 2
        }
    );
    assert_eq!(button.pictures.len(), 4);
    assert_eq!(button.picture(1), Some([2; 6].as_slice()), "cut to its area");
    assert_eq!(button.picture(3), None, "an empty BODY gives no picture");
    assert_eq!(button.picture(9), None);
    assert_eq!(screen.front[0].text, Some(b"AB".as_slice()));
    assert_eq!(screen.back[0].kind, ItemKind::SliderTrack);
}

#[test]
fn a_placeholder_or_a_short_picture_is_an_error() {
    assert!(Screen::parse(&[0, 0]).is_err());
    let short = form(&[chunk(
        "PANL",
        &[chunk("DATA", &words(&[0, 0, 4, 3])), chunk("BODY", &[5; 10])].concat(),
    )]);
    assert!(matches!(
        Screen::parse(&short),
        Err(Error::Iff(iff::Error::ShortPicture { .. }))
    ));
}

#[test]
fn a_type_is_known_by_its_number_and_any_other_is_kept() {
    let named = [0, 1, 2, 4, 5, 6, 7, 8, 12, 13, 14, 15, 16, 17, 18];
    for raw in 0..=u8::MAX {
        let kind = ItemKind::from(raw);
        assert_eq!(kind.raw(), raw);
        assert_eq!(matches!(kind, ItemKind::Other(_)), !named.contains(&raw), "{raw}");
    }
    assert_eq!(ItemKind::from(3), ItemKind::Other(3));
    assert_eq!(ItemKind::from(17), ItemKind::Kind17);
}
