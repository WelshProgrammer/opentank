use super::*;

/// A UTF-16 unit that is only valid as the first of a pair.
const LONE_SURROGATE: u16 = 55_296;

fn parse(item: &[u8]) -> Result<Vec<String>, Error> {
    StringTable::parse(item).map(|table| table.strings)
}

fn names(item: &[u8]) -> Result<Vec<String>, NamesError> {
    NameList::parse(item).map(|list| list.names)
}

#[test]
fn items_are_numbered_through_the_chunk() {
    let level = LevelNumber::try_from(39).unwrap();
    assert_eq!(TextItem::LevelMessages(level).index(), 39);
    assert_eq!(TextItem::FrontEnd.index(), 40);
    assert_eq!(TextItem::Status.index(), 41);
    assert_eq!(TextItem::WeaponNames(Era::StoneAge).index(), 42);
    assert_eq!(TextItem::WeaponNames(Era::Future).index(), 45);
    assert_eq!(TextItem::SharedNames.index(), 46);
    assert_eq!(TextItem::COUNT, 47);
}

fn table(strings: &[&str]) -> Vec<u8> {
    let mut body = Vec::new();
    for string in strings {
        let units: Vec<u16> = string.encode_utf16().chain([0]).collect();
        body.extend(u32::try_from(units.len()).unwrap().to_le_bytes());
        body.extend(units.into_iter().flat_map(u16::to_le_bytes));
    }
    let mut out = u32::try_from(strings.len()).unwrap().to_le_bytes().to_vec();
    out.extend(u32::try_from(body.len()).unwrap().to_le_bytes());
    out.extend(body);
    out
}

#[test]
fn strings_come_back_without_their_terminators() {
    let bytes = table(&["Ready", "", "Dépêche-toi"]);
    assert_eq!(parse(&bytes).unwrap(), ["Ready", "", "Dépêche-toi"]);
    assert_eq!(parse(&table(&[])).unwrap(), [] as [&str; 0]);
}

fn units(units: &[u16]) -> Vec<u8> {
    units.iter().copied().flat_map(u16::to_le_bytes).collect()
}

fn text(text: &str) -> Vec<u8> {
    units(&text.encode_utf16().collect::<Vec<_>>())
}

#[test]
fn names_are_lines_up_to_the_star() {
    assert_eq!(
        names(&text("ONE\r\nTWO WORDS\r\n\n\r\n*NOT THIS\n")).unwrap(),
        ["ONE", "TWO WORDS", ""]
    );
    assert_eq!(names(&text("ONE\nTWO")).unwrap(), ["ONE"]);
    assert_eq!(names(&text("ONE\n\n\nTWO\n")).unwrap(), ["ONE", "TWO"]);
    assert_eq!(names(&text("*")).unwrap().len(), 0);
    assert_eq!(names(&[]).unwrap().len(), 0);
}

#[test]
fn stray_units_after_a_name_are_dropped() {
    let stray = [
        u16::from(b'A'),
        u16::from(b'B'),
        2573,
        3328,
        10,
        u16::from(b'C'),
        13,
        10,
    ];
    assert_eq!(names(&units(&stray)).unwrap(), ["AB", "C"]);
    let inside = [u16::from(b'A'), 233, u16::from(b'B'), 13, 10];
    assert_eq!(names(&units(&inside)).unwrap(), ["AéB"]);
}

#[test]
fn malformed_name_lists_are_errors() {
    assert_eq!(names(&[65, 0, 10]), Err(NamesError::OddLength(3)));
    let mut long = vec![u16::from(b'X'); NameList::LINE_UNITS];
    long.push(10);
    assert_eq!(names(&units(&long)).unwrap()[0].len(), NameList::LINE_UNITS);
    long.insert(0, u16::from(b'X'));
    assert_eq!(names(&units(&long)), Err(NamesError::LineTooLong(0)));
    let surrogate = [u16::from(b'A'), 10, LONE_SURROGATE, u16::from(b'B'), 10];
    assert_eq!(names(&units(&surrogate)), Err(NamesError::Encoding(1)));
}

#[test]
fn malformed_tables_are_errors() {
    let bytes = table(&["one", "two"]);
    for len in 0..bytes.len() {
        assert!(parse(&bytes[..len]).is_err(), "length {len}");
    }
    let mut longer = bytes.clone();
    longer.extend([0, 0]);
    assert!(matches!(parse(&longer), Err(Error::Length { .. })));
    let mut fewer = bytes.clone();
    fewer[0] = 1;
    assert_eq!(parse(&fewer), Err(Error::Trailing(12)));
    let mut more = bytes.clone();
    more[0] = 3;
    assert!(matches!(parse(&more), Err(Error::Truncated(_))));
    let mut unterminated = bytes.clone();
    unterminated[8 + 4 + 6] = b'!';
    assert_eq!(parse(&unterminated), Err(Error::Unterminated(0)));
    let mut empty = table(&[""]);
    empty[8] = 0;
    empty[4] = 4;
    empty.truncate(12);
    assert_eq!(parse(&empty), Err(Error::Unterminated(0)));
    let mut surrogate = bytes;
    surrogate[8 + 4..8 + 6].copy_from_slice(&LONE_SURROGATE.to_le_bytes());
    assert_eq!(parse(&surrogate), Err(Error::Encoding(0)));
}

#[test]
fn a_table_holds_at_most_1024_strings() {
    let full = vec![""; StringTable::MAX_STRINGS];
    assert_eq!(parse(&table(&full)).map(|strings| strings.len()), Ok(1024));
    let crowded = vec![""; StringTable::MAX_STRINGS + 1];
    assert_eq!(parse(&table(&crowded)), Err(Error::TooMany(1025)));
}
