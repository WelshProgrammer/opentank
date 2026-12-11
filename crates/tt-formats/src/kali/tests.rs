use super::*;
use crate::testutil::kali;

const HEADER_BYTES: usize = 16;
const ENTRY_BYTES: usize = 12;

fn sample() -> Vec<u8> {
    kali(
        &[&[b"panel"], &[b"trig tables"], &[], &[b"a", b"", b"ccc"]],
        &[b"level zero", b"level one"],
    )
}

fn level(number: u8) -> LevelNumber {
    LevelNumber::try_from(number).unwrap()
}

/// A value that parses from bytes of an even length.
#[derive(Debug, PartialEq)]
struct Even(usize);

impl Parse<'_> for Even {
    type Error = usize;

    fn parse(bytes: &[u8]) -> Result<Self, usize> {
        if bytes.len().is_multiple_of(2) {
            Ok(Self(bytes.len()))
        } else {
            Err(bytes.len())
        }
    }
}

#[test]
fn items_and_levels_come_back_by_position() {
    let bytes = sample();
    let pack = Pack::parse(&bytes).unwrap();
    assert_eq!(pack.item(Chunk::PanelArt, 0), Some(&b"panel"[..]));
    assert_eq!(pack.item(Chunk::Trig, 0), Some(&b"trig tables"[..]));
    assert_eq!(pack.item_count(Chunk::HitPoints), 0);
    assert_eq!(pack.item(Chunk::HitPoints, 0), None);
    let items: Vec<&[u8]> = pack.items(Chunk::Armour).collect();
    assert_eq!(items, [&b"a"[..], b"", b"ccc"]);
    assert_eq!(pack.item(Chunk::Armour, 3), None);
    assert_eq!(pack.item_count(Chunk::Unused36), 0);
    assert_eq!(pack.level(level(1)), b"level one");
    assert_eq!(pack.level(level(39)), b"");
}

#[test]
fn items_parse_through_the_shared_trait() {
    let bytes = kali(&[&[b"ab", b"", b"abcd"], &[b"ab", b"abc", b"a"]], &[]);
    let pack = Pack::parse(&bytes).unwrap();
    assert_eq!(pack.parse_item::<Even>(Chunk::PanelArt, 2), Ok(Even(4)));
    assert_eq!(
        pack.parse_items::<Even>(Chunk::PanelArt),
        Ok(vec![Even(2), Even(0), Even(4)])
    );
    assert_eq!(pack.parse_items::<Even>(Chunk::Unused36), Ok(Vec::new()));
    let failed = |item, source| ItemError {
        chunk: Chunk::Trig,
        item,
        source,
    };
    assert_eq!(
        pack.parse_item::<Even>(Chunk::Trig, 3),
        Err(failed(3, ItemFailure::Missing))
    );
    assert_eq!(
        pack.parse_item::<Even>(Chunk::Trig, 2),
        Err(failed(2, ItemFailure::Malformed(1)))
    );
    assert_eq!(
        pack.parse_items::<Even>(Chunk::Trig),
        Err(failed(1, ItemFailure::Malformed(3)))
    );
    let truncated = ItemError {
        chunk: Chunk::Trig,
        item: 1,
        source: ItemFailure::Malformed(crate::bytes::Truncated { offset: 0, needed: 2 }),
    };
    assert_eq!(
        truncated.to_string(),
        "item 1 of the Trig chunk: input truncated: needed 2 bytes at offset 0"
    );
}

#[derive(Debug, PartialEq)]
struct Third(Even);

impl Parse<'_> for Third {
    type Error = usize;

    fn parse(bytes: &[u8]) -> Result<Self, usize> {
        Even::parse(bytes).map(Self)
    }
}

impl PackItem<'_> for Third {
    const CHUNK: Chunk = Chunk::PanelArt;
    const ITEM: usize = 2;
}

impl PackItem<'_> for Even {
    const CHUNK: Chunk = Chunk::Trig;
}

#[test]
fn a_pack_item_is_read_from_its_own_chunk_and_item() {
    let bytes = kali(&[&[b"ab", b"", b"abcd"], &[b"abc"]], &[]);
    let pack = Pack::parse(&bytes).unwrap();
    assert_eq!(pack.read::<Third>(), Ok(Third(Even(4))));
    assert_eq!(
        pack.read::<Even>(),
        Err(ItemError {
            chunk: Chunk::Trig,
            item: 0,
            source: ItemFailure::Malformed(3)
        })
    );
}

#[test]
fn a_malformed_level_is_reported_by_its_position() {
    let bytes = kali(&[], &[]);
    let pack = Pack::parse(&bytes).unwrap();
    let error = pack.parse_levels().unwrap_err();
    assert_eq!(error.level, 0);
    assert!(matches!(error.source, crate::level::Error::Truncated(_)));
}

#[test]
fn malformed_packs_are_errors() {
    let bytes = sample();
    assert_eq!(Pack::parse(b"KAL"), Err(Error::Magic));
    assert_eq!(Pack::parse(b"IFF pack"), Err(Error::Magic));
    for len in 4..bytes.len() {
        assert!(Pack::parse(&bytes[..len]).is_err(), "length {len}");
    }
    let mut longer = bytes.clone();
    longer.push(0);
    assert_eq!(Pack::parse(&longer), Err(Error::Trailing(1)));

    let mut fewer_chunks = bytes.clone();
    fewer_chunks[4] = 36;
    assert_eq!(
        Pack::parse(&fewer_chunks),
        Err(Error::Counts {
            chunks: 36,
            levels: 40
        })
    );
    let mut more_levels = bytes.clone();
    more_levels[8] = 41;
    assert_eq!(
        Pack::parse(&more_levels),
        Err(Error::Counts {
            chunks: 37,
            levels: 41
        })
    );
    let mut table = bytes.clone();
    table[12] += 1;
    assert_eq!(Pack::parse(&table), Err(Error::TableLength(925)));

    let mut id = bytes.clone();
    id[HEADER_BYTES + 2 * ENTRY_BYTES + 4] = 3;
    assert_eq!(Pack::parse(&id), Err(Error::EntryId { entry: 2, id: 3 }));
    let mut level_id = bytes.clone();
    level_id[HEADER_BYTES + 37 * ENTRY_BYTES + 4] = 37;
    assert_eq!(Pack::parse(&level_id), Err(Error::EntryId { entry: 37, id: 37 }));

    let mut size = bytes.clone();
    size[HEADER_BYTES + 8] += 1;
    assert_eq!(
        Pack::parse(&size),
        Err(Error::ChunkSize {
            chunk: 0,
            stated: 6,
            actual: 5
        })
    );
    let mut gap = bytes.clone();
    gap[HEADER_BYTES + ENTRY_BYTES] += 1;
    assert!(matches!(Pack::parse(&gap), Err(Error::Gap { entry: 1, .. })));

    let mut items = bytes.clone();
    let first_chunk = HEADER_BYTES + 77 * ENTRY_BYTES;
    items[first_chunk..first_chunk + 4].copy_from_slice(&u32::MAX.to_le_bytes());
    assert!(matches!(
        Pack::parse(&items),
        Err(Error::ItemCount { chunk: 0, .. })
    ));
}

#[test]
fn a_chunk_holds_at_most_50_items() {
    let full: Vec<&[u8]> = vec![b"x"; Pack::MAX_ITEMS];
    let pack = kali(&[&full], &[]);
    assert_eq!(
        Pack::parse(&pack).unwrap().item_count(Chunk::PanelArt),
        Pack::MAX_ITEMS
    );
    let crowded: Vec<&[u8]> = vec![b"x"; Pack::MAX_ITEMS + 1];
    assert_eq!(
        Pack::parse(&kali(&[&crowded], &[])),
        Err(Error::ItemCount { chunk: 0, items: 51 })
    );
}

#[test]
fn levels_are_numbered_through_the_modes() {
    let index = |mode: u8, number| {
        GameMode::try_from(mode)
            .unwrap()
            .level(number)
            .map(LevelNumber::get)
    };
    assert_eq!(index(0, 0), Some(0));
    assert_eq!(index(1, 2), Some(8));
    assert_eq!(index(3, 5), Some(23));
    assert_eq!(index(3, 6), None);
    assert_eq!(index(4, 0), Some(24));
    assert_eq!(index(5, 7), Some(39));
    assert_eq!(index(5, 8), None);
    assert!(GameMode::try_from(6).is_err());
    assert_eq!(
        GameMode::ALL
            .iter()
            .map(|mode| usize::from(mode.level_count()))
            .sum::<usize>(),
        LevelNumber::COUNT
    );
}

#[test]
fn chunks_and_languages_follow_their_numbers() {
    assert_eq!(Chunk::COUNT, 37);
    for (number, chunk) in (0..).zip(Chunk::ALL) {
        assert_eq!(Chunk::try_from(number), Ok(chunk));
    }
    assert!(Chunk::try_from(37).is_err());
    assert_eq!(
        Language::try_from(3).map(Language::chunk),
        Ok(Chunk::UsEnglishText)
    );
    assert_eq!(
        Language::try_from(1).map(|language| language.chunk().index()),
        Ok(31)
    );
    assert!(Language::try_from(0).is_err());
    assert!(Language::try_from(5).is_err());
}
