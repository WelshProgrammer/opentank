use super::*;

fn chunk(id: &str, data: &[u8]) -> Vec<u8> {
    let mut out = id.as_bytes().to_vec();
    out.extend(u32::try_from(data.len()).unwrap().to_be_bytes());
    out.extend(data);
    out
}

fn form(chunks: &[Vec<u8>]) -> Vec<u8> {
    chunk("FORM", &[b"CDAT".to_vec(), chunks.concat()].concat())
}

fn words(values: &[u16]) -> Vec<u8> {
    values.iter().flat_map(|value| value.to_be_bytes()).collect()
}

fn picture(id: &str, place: [u16; 4], fill: u8) -> Vec<u8> {
    let area = usize::from(place[2]) * usize::from(place[3]);
    let mut body = vec![fill; area];
    body.resize(area.next_multiple_of(4), 0);
    chunk(
        id,
        &[chunk("DATA", &words(&place)), chunk("BODY", &body)].concat(),
    )
}

/// An item numbered `number` at `place` with the first id `id`, whose frames 0 and 2 have
/// pictures of `fill` and `fill + 1`.
fn item(name: &str, number: u8, place: [u16; 4], id: u16, fill: u8) -> Vec<u8> {
    let mut data = vec![0, number, 0, 0, 0, 0];
    data.extend(words(&place));
    data.extend(words(&[id, 0, 0, 0, 0]));
    let area = usize::from(place[2]) * usize::from(place[3]);
    let bodies = [
        vec![fill; area],
        Vec::new(),
        vec![fill + 1; area],
        Vec::new(),
        Vec::new(),
        Vec::new(),
    ];
    let mut chunks = vec![chunk("DATA", &data)];
    chunks.extend(bodies.iter().map(|body| chunk("BODY", body)));
    chunk(name, &chunks.concat())
}

fn era(version: u16, colour: u8) -> Vec<u8> {
    form(&[
        chunk("IVER", &chunk("DATA", &words(&[version, 0]))),
        picture("PANL", [0, 0, 4, 3], 9),
        picture("BRDP", [168, 0, 3, 1], 1),
        picture("BRDN", [0, 0, 5, 1], 2),
        picture("BRDN", [0, 2, 5, 1], 3),
        chunk("TBGC", &chunk("DATA", &[0, colour, 0, 5, 0, 3, 0, 0])),
        item("BUTT", 0, [11, 183, 2, 2], 2, 20),
        item("BUTT", 1, [38, 182, 2, 1], 3, 30),
        item("TABG", 12, [45, 247, 1, 1], 0, 40),
        item("BHGR", 21, [9, 245, 1, 1], 0, 50),
        chunk(
            "HLTK",
            &chunk(
                "DATA",
                &[
                    [0, 23, 0, 0, 0, 0].as_slice(),
                    &words(&[88, 251, 32, 3]),
                    &[0; 22],
                ]
                .concat(),
            ),
        ),
    ])
}

fn art(versions: [u16; 4]) -> Vec<u8> {
    let eras = ["STON", "MEDI", "MODN", "FUTU"]
        .iter()
        .zip(versions)
        .enumerate()
        .map(|(index, (id, version))| {
            chunk(
                id,
                &chunk("BODY", &era(version, 92 + u8::try_from(index).unwrap())),
            )
        })
        .collect::<Vec<_>>();
    form(&[eras, vec![chunk("YYYY", &[1, 2])]].concat())
}

#[test]
fn each_era_has_its_picture_borders_shadow_and_two_lists_in_the_reverse_of_the_files_order() {
    let bytes = art([4; 4]);
    let panels = PanelArt::parse(&bytes).unwrap();
    let panel = panels.era(Era::Medieval);
    assert_eq!(panel.version, 4);
    assert_eq!(
        panel.picture.place,
        Place {
            x: 0,
            y: 0,
            w: 4,
            h: 3
        }
    );
    assert_eq!(panel.picture.pixels, [9; 12], "the padding is left out");
    assert_eq!(panel.borders_shown.len(), 1);
    assert_eq!(
        panel
            .borders_hidden
            .iter()
            .map(|border| (border.place.y, border.pixels[0]))
            .collect::<Vec<_>>(),
        [(0, 2), (2, 3)]
    );
    assert_eq!(panel.shadow, [93, 5, 3]);
    let numbers = |items: &[Item<'_>]| items.iter().map(|item| item.number).collect::<Vec<_>>();
    assert_eq!(numbers(&panel.front), [1, 0]);
    assert_eq!(numbers(&panel.back), [23, 12], "BHGR is not read");
    let button = panel.front[1];
    assert_eq!(
        button.place,
        Place {
            x: 11,
            y: 183,
            w: 2,
            h: 2
        }
    );
    assert_eq!(button.ids, [2, 0, 0, 0, 0]);
    assert!(!button.hidden);
    assert_eq!(
        button.frames.map(|frame| frame.map(|pixels| pixels[0])),
        [Some(20), None, Some(21), None, None, None]
    );
    assert_eq!(panel.back[0].frames, [None; 6], "HLTK has no pictures");
}

#[test]
fn a_version_other_than_0_or_4_is_refused() {
    assert_eq!(PanelArt::parse(&art([4, 0, 4, 4])).map(|_| ()), Ok(()));
    assert_eq!(
        PanelArt::parse(&art([4, 4, 5, 4])).unwrap_err(),
        Error::Version(5)
    );
}
