use std::collections::BTreeSet;

use super::*;

/// A text in which picture `n` is on page 3 at (n, 2 × n mod 100), 9 wide and 5 high.
fn plain() -> Vec<u8> {
    text(
        |_| 3,
        |number| [u16::from(number), u16::from(number) * 2 % 100, 9, 5],
    )
}

fn fault(line: &str) -> Result<Picture, Fault> {
    PictureTable::line(PictureNumber::FIRST, line)
}

#[test]
fn the_text_gives_215_rectangles_in_order() {
    let table = PictureTable::parse(&plain()).unwrap();
    assert_eq!(table.pictures().len(), 215);
    let picture = table.get(PictureNumber::new(120).unwrap());
    assert_eq!(picture.name(), "PICTURE_120");
    assert_eq!(picture.number().get(), 120);
    assert_eq!(picture.page(), 3);
    assert_eq!(
        picture.rectangle(),
        Rectangle {
            u0: 120,
            v0: 40,
            u1: 128,
            v1: 44
        }
    );
    assert_eq!(
        (picture.rectangle().width(), picture.rectangle().height()),
        (9, 5)
    );
    assert_eq!(picture.set(), EraSet::Modern);
}

#[test]
fn fields_take_padding_and_the_text_ends_at_its_mark_or_the_end_of_the_item() {
    let mut item = plain();
    assert_eq!(item.pop(), Some(b'*'));
    let unmarked = PictureTable::parse(&item).unwrap();
    assert_eq!(unmarked, PictureTable::parse(&plain()).unwrap());

    let spaced = String::from_utf8(plain()).unwrap().replace(',', " ,\t ");
    assert_eq!(PictureTable::parse(spaced.as_bytes()).unwrap(), unmarked);
    let blank_lines = String::from_utf8(plain()).unwrap().replace("\r\n", "\n \t\n\n");
    assert_eq!(PictureTable::parse(blank_lines.as_bytes()).unwrap(), unmarked);

    let mut followed = plain();
    followed.extend(b"\r\n \t");
    assert_eq!(PictureTable::parse(&followed).unwrap(), unmarked);
    followed.extend(b"X,1,1,1,1,1");
    assert_eq!(PictureTable::parse(&followed), Err(Error::Trailing));
}

#[test]
fn a_text_of_another_length_or_alphabet_is_refused() {
    let text = String::from_utf8(plain()).unwrap();
    let (_, short) = text.split_once('\n').unwrap();
    assert_eq!(PictureTable::parse(short.as_bytes()), Err(Error::Count(214)));
    let long = format!("EXTRA,1,1,1,1,1\r\n{text}");
    assert_eq!(PictureTable::parse(long.as_bytes()), Err(Error::Count(216)));
    assert_eq!(PictureTable::parse(&[]), Err(Error::Count(0)));

    let mut item = plain();
    item[4] = 200;
    assert_eq!(PictureTable::parse(&item), Err(Error::NotAscii(4)));

    let broken = text.replacen("PICTURE_7 \t,3,", "PICTURE_7 \t,x,", 1);
    assert_eq!(
        PictureTable::parse(broken.as_bytes()),
        Err(Error::Line {
            line: 7,
            fault: Fault::Number("page")
        })
    );
}

#[test]
fn a_line_is_a_name_and_five_whole_numbers() {
    assert!(fault("TREE,3,10,20,30,40").is_ok());
    assert_eq!(fault("TREE,3,10,20,30"), Err(Fault::Fields(5)));
    assert_eq!(fault("TREE,3,10,20,30,40,50"), Err(Fault::Fields(7)));
    assert_eq!(fault(",3,10,20,30,40"), Err(Fault::Name));
    assert_eq!(fault("A TREE,3,10,20,30,40"), Err(Fault::Name));
    assert_eq!(fault("TREE,+3,10,20,30,40"), Err(Fault::Number("page")));
    assert_eq!(fault("TREE,3,,20,30,40"), Err(Fault::Number("x")));
    assert_eq!(fault("TREE,3,10,-2,30,40"), Err(Fault::Number("y")));
    assert_eq!(fault("TREE,3,10,20,3 0,40"), Err(Fault::Number("width")));
    assert_eq!(fault("TREE,3,10,20,30,70000"), Err(Fault::Number("height")));
}

#[test]
fn a_page_must_be_one_of_the_pictures_set() {
    let stone_age = PictureNumber::FIRST;
    let shared = PictureNumber::new(64).unwrap();
    assert!(PictureTable::line(stone_age, "A,5,0,0,1,1").is_ok());
    assert_eq!(
        PictureTable::line(stone_age, "A,6,0,0,1,1"),
        Err(Fault::Page { page: 6, count: 6 })
    );
    assert!(PictureTable::line(shared, "A,20,0,0,1,1").is_ok());
    assert_eq!(
        PictureTable::line(shared, "A,300,0,0,1,1"),
        Err(Fault::Page { page: 300, count: 21 })
    );
}

#[test]
fn a_rectangle_lies_on_its_page_and_is_at_most_128_a_side() {
    assert_eq!(
        Rectangle::new(128, 200, 128, 56),
        Some(Rectangle {
            u0: 128,
            v0: 200,
            u1: 255,
            v1: 255
        })
    );
    assert_eq!(Rectangle::new(129, 0, 128, 1), None);
    assert_eq!(Rectangle::new(0, 255, 1, 2), None);
    assert_eq!(Rectangle::new(0, 0, 129, 1), None);
    assert_eq!(Rectangle::new(0, 0, 1, 129), None);
    assert_eq!(Rectangle::new(0, 0, 0, 1), None);
    assert_eq!(Rectangle::new(0, 0, 1, 0), None);
    assert_eq!(Rectangle::new(256, 0, 1, 1), None);
    assert_eq!(
        fault("A,3,250,0,7,1"),
        Err(Fault::Rectangle {
            x: 250,
            y: 0,
            width: 7,
            height: 1
        })
    );
}

#[test]
fn the_era_pictures_are_in_their_eras_sets_and_eight_pictures_are_blended() {
    let set = |number: u8| PictureNumber::new(number).unwrap().set();
    let count = |wanted: EraSet| {
        PictureNumber::all()
            .filter(|number| number.set() == wanted)
            .count()
    };
    assert_eq!(
        EraSet::ALL.map(count),
        [17, 19, 25, 29, 125],
        "stone age, medieval, modern, future, shared"
    );
    assert_eq!([set(0), set(72), set(86), set(189)], [EraSet::StoneAge; 4]);
    assert_eq!([set(1), set(2), set(109), set(190)], [EraSet::Medieval; 4]);
    assert_eq!([set(4), set(113), set(117), set(191)], [EraSet::Modern; 4]);
    assert_eq!([set(5), set(7), set(164), set(192)], [EraSet::Future; 4]);
    assert_eq!(
        [set(8), set(71), set(87), set(114), set(214)],
        [EraSet::Shared; 5]
    );

    let flags = |number: u8| PictureNumber::new(number).unwrap().flags().bits();
    let blended: Vec<u8> = (0..215).filter(|number| flags(*number) == 26).collect();
    assert_eq!(blended, [8, 42, 43, 48, 55, 63, 213, 214]);
    assert!((0..215).all(|number| [18, 26].contains(&flags(number))));
}

#[test]
fn two_hundred_and_nine_types_have_a_picture_and_208_pictures_a_type() {
    let pictures: Vec<(u16, u8)> = TypeNumber::all()
        .filter_map(|number| Some((number.get(), number.picture()?.get())))
        .collect();
    assert_eq!(pictures.len(), 209);
    let different: BTreeSet<u8> = pictures.iter().map(|(_, picture)| *picture).collect();
    assert_eq!(different.len(), 208);
    let of = |number: u16| {
        TypeNumber::try_from(number)
            .unwrap()
            .picture()
            .map(PictureNumber::get)
    };
    assert_eq!(
        [of(56), of(70), of(85), of(99)],
        [Some(0), Some(189), Some(72), Some(86)]
    );
    assert_eq!([of(570), of(725)], [Some(173); 2]);
    assert_eq!(
        [of(654), of(655), of(657), of(679), of(685)],
        [62, 64, 65, 63, 66].map(Some)
    );
    assert_eq!(
        [of(890), of(895), of(932), of(979)],
        [188, 194, 209, 214].map(Some)
    );
    assert_eq!([of(0), of(100), of(656), of(892), of(980)], [None; 5]);
    for run in TYPE_PICTURES.windows(2) {
        assert!(
            run[0].last < run[1].first,
            "the runs of types are in order and apart"
        );
    }
}

#[test]
fn every_sprite_type_but_49_has_a_model_with_a_picture() {
    let model = |number: u8| SpriteType::new(number).unwrap().model().map(TypeNumber::get);
    assert_eq!(model(49), None);
    assert_eq!(SpriteType::new(123), None);
    assert_eq!(
        [0, 15, 16, 20, 21, 28, 29, 36, 37, 48].map(model),
        [577, 592, 85, 89, 224, 231, 357, 364, 488, 499].map(Some)
    );
    assert_eq!(
        [50, 77, 78, 87, 88, 95, 96, 109, 110, 122].map(model),
        [697, 724, 90, 99, 232, 239, 365, 378, 500, 512].map(Some)
    );
    let with_model: Vec<SpriteType> = SpriteType::all()
        .filter(|sprite| sprite.model().is_some())
        .collect();
    assert_eq!(with_model.len(), 122);
    assert!(
        with_model
            .iter()
            .all(|sprite| sprite.model().and_then(TypeNumber::picture).is_some())
    );
}
