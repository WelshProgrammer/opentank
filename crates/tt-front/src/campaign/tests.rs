use super::*;

fn text(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

fn campaign(tough: bool) -> Campaign {
    let mut progress = Progress::new();
    for level in 0..4 {
        progress.advance(Mode::Medieval, level);
    }
    progress.advance(Mode::TimeTrial, 5);
    Campaign {
        tough,
        progress,
        mode: Mode::Medieval,
        name: Name::of(&text("KNIGHTS")),
        cheated: false,
    }
}

/// [`campaign`] after cheat mode has been on in one of its levels.
fn cheated(tough: bool) -> Campaign {
    Campaign {
        cheated: true,
        ..campaign(tough)
    }
}

/// A save in the original's layout of `campaign`.
fn original(campaign: &Campaign) -> Vec<u8> {
    let mut bytes = vec![u8::from(campaign.tough)];
    bytes.extend_from_slice(&campaign.progress.to_bytes());
    bytes.push(campaign.mode.raw());
    for character in campaign.name.characters() {
        bytes.extend_from_slice(&character.to_le_bytes());
    }
    bytes.resize(ORIGINAL_SIZE, 0);
    bytes
}

/// The bytes of a campaign save before its payload: the magic, the format and the engine's
/// version after its length.
fn header_length() -> usize {
    7 + tt_formats::envelope::ENGINE.len()
}

#[test]
fn a_campaign_comes_back_as_it_was_saved() {
    for saved in [campaign(false), campaign(true), cheated(false), cheated(true)] {
        let bytes = saved.seal().unwrap();
        assert_eq!(bytes[..6], [&b"OTCS"[..], &[2, 0]].concat());
        assert_eq!(Campaign::open(&bytes), Ok(saved));
    }
}

#[test]
fn a_campaign_save_with_any_one_byte_changed_is_refused() {
    let bytes = campaign(true).seal().unwrap();
    for at in 0..bytes.len() {
        for flip in [1, 255] {
            let mut changed = bytes.clone();
            changed[at] ^= flip;
            assert!(Campaign::open(&changed).is_err(), "byte {at} taken by {flip}");
        }
    }
}

#[test]
fn two_saves_that_differ_in_one_value_do_not_line_up() {
    let a = campaign(false).seal().unwrap();
    let b = campaign(true).seal().unwrap();
    assert_eq!(a.len(), b.len());
    let mut run = 0;
    for (x, y) in a[header_length()..].iter().zip(&b[header_length()..]) {
        run = if x == y { run + 1 } else { 0 };
        assert!(run < 3, "{run} bytes in a row are the same");
    }
}

#[test]
fn a_save_of_a_format_this_build_does_not_read_is_refused_as_another_version() {
    let mut bytes = campaign(false).seal().unwrap();
    bytes[4] = 3;
    assert_eq!(
        Campaign::open(&bytes),
        Err(Refused::Format {
            found: 3,
            oldest: 1,
            newest: 2
        })
    );
}

#[test]
fn a_name_holds_at_most_20_characters_and_no_0() {
    assert!(Name::try_from(vec![65; 20]).is_ok());
    assert!(Name::try_from(vec![65; 21]).is_err());
    assert!(Name::try_from(vec![65, 0, 65]).is_err());
    assert_eq!(Name::of(&[66, 67, 0, 68]).characters(), [66, 67]);
}

#[test]
fn an_original_save_imports_with_every_value_it_holds() {
    let bytes = original(&campaign(true));
    assert_eq!(bytes.len(), 72);
    assert_eq!(Campaign::from_original(&bytes), Ok(campaign(true)));
    let mut name_of_20 = bytes.clone();
    for at in (NAME_AT..ORIGINAL_SIZE).step_by(2) {
        name_of_20[at] = b'Z';
    }
    assert_eq!(
        Campaign::from_original(&name_of_20).unwrap().name.characters(),
        [u16::from(b'Z'); 20]
    );
    let mut tough_of_7 = bytes;
    tough_of_7[TOUGH_AT] = 7;
    assert!(Campaign::from_original(&tough_of_7).unwrap().tough);
}

#[test]
fn an_original_save_of_another_size_or_mode_is_not_imported() {
    let bytes = original(&campaign(false));
    assert!(Campaign::from_original(&bytes[..71]).is_err());
    assert!(Campaign::from_original(&[bytes.clone(), vec![0]].concat()).is_err());
    assert!(Campaign::from_original(&[]).is_err());
    let mut mode_6 = bytes;
    mode_6[MODE_AT] = 6;
    assert_eq!(Campaign::from_original(&mode_6), Err("mode 6".to_owned()));
}

/// A save of format 1 of `campaign`, as a build from before cheat mode wrote it.
fn format_1(campaign: &Campaign) -> Vec<u8> {
    let Campaign {
        tough,
        progress,
        mode,
        name,
        cheated: _,
    } = campaign.clone();
    let before = CampaignBeforeCheats {
        tough,
        progress,
        mode,
        name,
    };
    Kind {
        format: BEFORE_CHEATS,
        ..CAMPAIGN
    }
    .seal([], &before)
    .unwrap()
}

#[test]
fn a_save_of_format_1_loads_as_a_game_that_has_not_cheated() {
    for tough in [false, true] {
        let bytes = format_1(&campaign(tough));
        assert_eq!(bytes[4..6], [1, 0]);
        assert_eq!(Campaign::open(&bytes), Ok(campaign(tough)));
    }
}
