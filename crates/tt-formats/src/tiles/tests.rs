use super::*;

const SETS: usize = TileSetNumber::COUNT;

fn chunk(id: &str, data: &[u8]) -> Vec<u8> {
    let mut out = id.as_bytes().to_vec();
    out.extend(u32::try_from(data.len()).unwrap().to_be_bytes());
    out.extend(data);
    out
}

fn form(chunks: &[Vec<u8>]) -> Vec<u8> {
    chunk("FORM", &[b"CDAT".to_vec(), chunks.concat()].concat())
}

fn wrapped(id: &str, data: &[u8]) -> Vec<u8> {
    chunk(id, &chunk("BODY", data))
}

/// A variant whose byte at `offset` is `offset + seed`, cut to a byte.
fn variant(seed: usize) -> Vec<u8> {
    (0..VARIANT_BYTES)
        .map(|offset| u8::try_from((offset + seed) % 256).unwrap())
        .collect()
}

fn palette(first: u8) -> Vec<u8> {
    let mut colours = vec![first, 0, 63];
    colours.resize(768, 7);
    colours
}

/// One era's form: sets of one variant each, except set 1, which has two, then the palette.
fn era_form(seed: usize, sets: usize, palette: &[u8]) -> Vec<u8> {
    let mut chunks: Vec<Vec<u8>> = (0..sets)
        .map(|set| {
            let mut body = variant(seed + set);
            if set == 1 {
                body.extend(variant(seed + 100));
            }
            wrapped("TILE", &body)
        })
        .collect();
    chunks.push(wrapped("CPAL", palette));
    form(&chunks)
}

fn tile_art(eras: &[(&str, Vec<u8>)]) -> Vec<u8> {
    let chunks: Vec<Vec<u8>> = eras.iter().map(|(id, inner)| wrapped(id, inner)).collect();
    form(&chunks)
}

fn sample_eras() -> Vec<(&'static str, Vec<u8>)> {
    vec![
        ("STON", era_form(0, SETS, &palette(1))),
        ("MEDI", era_form(20, SETS, &palette(2))),
        ("MODN", era_form(40, SETS, &palette(3))),
        ("FUTU", era_form(60, SETS, &palette(4))),
    ]
}

#[test]
fn each_era_has_its_sets_and_its_palette() {
    let item = tile_art(&sample_eras());
    let art = TileArt::parse(&item).unwrap();
    for (era, seed, first) in [(Era::StoneAge, 0, 1), (Era::Future, 60, 4)] {
        let tiles = art.era(era);
        let variants: Vec<usize> = tiles.sets().iter().map(|set| set.variants().len()).collect();
        assert_eq!(variants, [1, 2, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1]);
        assert_eq!(tiles.sets()[5].variants()[0][..], variant(seed + 5)[..]);
        assert_eq!(tiles.sets()[1].variants()[1][..], variant(seed + 100)[..]);
        assert_eq!(tiles.palette().colour(0).red, first);
    }
    let medieval = art.era(Era::Medieval);
    assert_eq!(
        medieval.variant(Ground(4), Other::new(3)).unwrap()[..],
        variant(21)[..]
    );
    assert_eq!(
        medieval.variant(Ground(4 + 1), Other::new(3)).unwrap()[..],
        variant(120)[..]
    );
    assert_eq!(medieval.variant(Ground(4 + 2), Other::new(3)), None);
    assert_eq!(medieval.variant(Ground(1), Other::new(2)), None);
    assert_eq!(medieval.variant(Ground(32), Other::new(2)), None);
}

#[test]
fn chunks_other_than_tiles_and_the_palette_are_passed_over() {
    let mut eras = sample_eras();
    let inner = form(&[
        chunk("NOTE", b"even"),
        wrapped("TILE", &variant(9)),
        era_form(0, SETS - 1, &palette(5))[12..].to_vec(),
    ]);
    eras[0].1 = inner;
    let item = tile_art(&eras);
    let art = TileArt::parse(&item).unwrap();
    assert_eq!(art.era(Era::StoneAge).sets()[0].variants()[0][..], variant(9)[..]);
    assert_eq!(art.era(Era::StoneAge).palette().colour(0).red, 5);
}

#[test]
fn malformed_tile_art_is_an_error() {
    let item = tile_art(&sample_eras());
    for len in (0..item.len()).step_by(997) {
        assert!(TileArt::parse(&item[..len]).is_err(), "length {len}");
    }

    let mut eras = sample_eras();
    eras.remove(2);
    assert_eq!(
        TileArt::parse(&tile_art(&eras)),
        Err(Error::Iff(iff::Error::Missing(Id(*b"MODN"))))
    );

    for (sets, found) in [(SETS - 1, 12), (SETS + 1, 14)] {
        let mut eras = sample_eras();
        eras[1].1 = era_form(0, sets, &palette(0));
        assert_eq!(
            TileArt::parse(&tile_art(&eras)),
            Err(Error::SetCount {
                era: Era::Medieval,
                found
            })
        );
    }

    let mut eras = sample_eras();
    let mut short = variant(0);
    short.pop();
    eras[3].1 = form(&[wrapped("TILE", &variant(0)), wrapped("TILE", &short)]);
    assert_eq!(
        TileArt::parse(&tile_art(&eras)),
        Err(Error::SetSize {
            era: Era::Future,
            set: 1,
            bytes: 5183
        })
    );

    let mut eras = sample_eras();
    eras[0].1 = era_form(0, SETS, &palette(64));
    assert!(matches!(
        TileArt::parse(&tile_art(&eras)),
        Err(Error::Palette {
            era: Era::StoneAge,
            ..
        })
    ));

    let mut eras = sample_eras();
    let sets: Vec<Vec<u8>> = (0..SETS).map(|set| wrapped("TILE", &variant(set))).collect();
    eras[0].1 = form(&sets);
    assert_eq!(
        TileArt::parse(&tile_art(&eras)),
        Err(Error::Iff(iff::Error::Missing(Id(*b"CPAL"))))
    );
}

#[test]
fn the_terrain_byte_and_the_other_number_pick_a_set_and_a_variant() {
    let choose = |ground, other| {
        Choice::of(Ground(ground), Other::new(other)).map(|choice| (choice.set.get(), choice.variant))
    };
    let set = |ground, other| choose(ground, other).map(|(set, _)| set);
    assert_eq!(choose(0, 2), Some((0, 0)));
    assert_eq!(choose(2 * 4 + 3, 4), Some((8, 3)));
    let by_band: Vec<Vec<Option<u8>>> = (0..5)
        .map(|band| (2..=6).map(|other| set(band * 4, other)).collect())
        .collect();
    let expected = [
        [0, 0, 2, 12, 11],
        [3, 1, 5, 12, 10],
        [6, 4, 8, 12, 10],
        [9, 7, 11, 12, 10],
        [10, 10, 10, 12, 10],
    ];
    assert_eq!(by_band, expected.map(|row| row.map(Some).to_vec()));
    assert_eq!(set(64 + 4, 3), Some(1));
    assert_eq!(set(32, 2), None);
    assert_eq!(set(32 + 4 + 1, 3), None);
    assert_eq!(set(5 * 4, 2), None);
    assert_eq!(set(7 * 4, 2), None);
    for band in 0..4 {
        for other in [0, 1, 7, 15, 255] {
            assert_eq!(set(band * 4, other), None, "band {band}, other {other}");
        }
    }
    for other in [0, 1, 7, 15, 255] {
        assert_eq!(set(4 * 4, other), Some(10), "other {other}");
    }
    assert_eq!(set(4 * 4 + 3, 5), Some(12));
    assert_eq!(set(32 + 4 * 4, 0), None);
}

#[test]
fn the_packed_bytes_split_into_their_fields() {
    let band = |number: u8| Band::try_from(number).unwrap();
    let ground = Ground::new(band(3), 2);
    assert_eq!(ground, Ground(14));
    assert_eq!(
        (ground.band(), ground.variant(), ground.has_tile()),
        (Some(band(3)), 2, true)
    );
    assert_eq!(Ground::new(band(4), 7), Ground(19));
    assert!(!Ground(32 + 14).has_tile());
    assert_eq!(Ground(5 * 4).band(), None);
    assert_eq!(Ground(128 + 64 + 4).band(), Some(band(1)));
    let flagged = Ground(128 + 32 + 14);
    assert_eq!(flagged.terrain(), 14);
    assert_eq!(
        flagged.flags(),
        GroundFlags::NO_TILE | GroundFlags::from_bits_retain(128)
    );
    assert_eq!(flagged.with_terrain(32 + 5), Ground(128 + 32 + 5));
    let pair = OtherPair(6 * 16 + 2);
    assert_eq!((pair.low(), pair.high()), (Other::new(2), Other::new(6)));
    assert_eq!(pair.with_low(Other::new(16 + 3)), OtherPair(6 * 16 + 3));
    assert_eq!(pair.with_high(Other::new(16 + 4)), OtherPair(4 * 16 + 2));
}

#[test]
fn the_test_builder_makes_tile_art_with_a_known_byte_at_every_place() {
    let item = crate::testutil::tile_art(|byte| {
        u8::try_from((byte.era * 50 + byte.set * 10 + byte.variant + byte.offset) % 256).unwrap()
    });
    let art = TileArt::parse(&item).unwrap();
    for era in Era::ALL {
        let tiles = art.era(era);
        let counts = tiles.sets().map(|set| set.variants().len());
        assert_eq!(counts, [2, 4, 4, 2, 4, 4, 2, 4, 4, 2, 4, 4, 2]);
        assert_eq!(tiles.palette().colour(70).to_display(), [24; 3]);
    }
    let variant = &art.era(Era::Modern).sets()[7].variants()[3];
    assert_eq!(variant[0], 173);
    assert_eq!(variant[5_183], u8::try_from((173 + 5_183) % 256).unwrap());
}
