//! Parses `tankdata.bin` from a player's own image of the retail CD. The tests are ignored unless
//! asked for, and take the image from `OPENTANK_IMAGE`, the path of an `.mds` descriptor or a
//! `.cue` sheet:
//!
//! ```sh
//! OPENTANK_IMAGE=/path/to/TANKTICS.mds cargo test -p tt-formats -- --ignored
//! ```
//!
//! Only counts, tallies and hashes of what was parsed are asserted; no game data lives here.

mod common;

use std::collections::BTreeMap;

use common::{pin, tally};
use tt_disc::testutil::real::pack;
use tt_formats::era::EraSet;
use tt_formats::fixed::Fixed;
use tt_formats::font::Font;
use tt_formats::frames::FrameTable;
use tt_formats::image::IndexedImage;
use tt_formats::kali::{Chunk, FrontEndBitmap, Language, LevelNumber, Pack, PackItem};
use tt_formats::level::{Band, Era};
use tt_formats::markers::MarkerTable;
use tt_formats::model::{FaceFlags, Model, ModelSet};
use tt_formats::objects::{
    ArmourTable, EngineNumber, EngineTable, Eras, FireEnvelopeTable, HitPointTable, MassTable, Part,
    ProjectileTable, SurfaceNumber, SurfaceTable, WeaponFlags, WeaponNumber, WeaponTable, WheelFlags,
    WheelNumber, WheelTable,
};
use tt_formats::palette::{COLOURS, Colour, Palette};
use tt_formats::pictures::{PictureNumber, PictureTable, Rectangle};
use tt_formats::shade::{FULL_BRIGHTNESS, LIGHT_TABLES, LightTable, SHADE_TABLES, ShadeTable};
use tt_formats::sound::SoundBank;
use tt_formats::text::{NameList, StringTable, TextItem};
use tt_formats::texture::{LiquidTexture, TexturePage};
use tt_formats::tiles::{Ground, Other, Piece, SQUARE_WIDTH, Square, SquareShape, TileArt, TileSetNumber};
use tt_formats::trig::{QUARTER_TURN, TURN, TrigTable};
use tt_formats::waves::WavePresets;

/// How many weapon records start each material animation, by its number: every number is one
/// of the 21 the game has.
const MATERIAL_ANIMATIONS_OF_WEAPONS: [(u8, usize); 1] = [(2, 2)];

/// How many frames of the picture animations have each face flags value.
const FRAME_KINDS: [(u16, usize); 5] = [(16, 537), (4_112, 22), (8_216, 16), (24_600, 48), (32_792, 8)];

/// How many markers, from the first, are copied as they are. The rest are blended through
/// entry 2.
const MARKERS_COPIED: usize = 117;

/// How many models and faces each item of the model chunk has.
const MODEL_ITEMS: [(usize, usize); EraSet::ALL.len()] = [
    (421, 18_846),
    (134, 9_562),
    (149, 10_085),
    (139, 5_822),
    (137, 5_854),
];
const TEXTURED_FACES: usize = 35_738;
const MOST_VERTICES: usize = 211;
const MOST_FACES: usize = 183;

/// How many items each of the pack's 37 chunks has.
const CHUNK_ITEMS: [usize; Chunk::COUNT] = [
    1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 28, 47, 5, 5, 8, 8, 7, 4, 4, 1, 1, 1, 1, 1, 1, 1, 6, 6, 25, 1, 2, 0, 0, 47,
    0, 6, 0,
];
const FONTS: usize = 8;

/// The width of the widest flat picture and the height of the tallest.
const WIDEST_AND_TALLEST_PICTURE: (Option<u16>, Option<u16>) = (Some(74), Some(84));

/// The pages of its own set an era's picture can be on, and those of the shared set a shared
/// picture can.
const ERA_PICTURE_PAGES: &[u8] = &[3, 4];
const SHARED_PICTURE_PAGES: &[u8] = &[1, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14];
const SOUND_BANK_SAMPLES: [usize; 6] = [20, 21, 18, 24, 99, 7];
const LEVEL_MESSAGES: usize = 16;
const FRONT_END_STRINGS: usize = 546;
const STATUS_STRINGS: usize = 14;

/// How many variants each tile set of an era has.
const SET_VARIANTS: [usize; TileSetNumber::COUNT] = [2, 4, 4, 2, 4, 4, 2, 4, 4, 2, 4, 4, 2];

/// The brightest a 6-bit colour component is once scaled for display.
const BRIGHTEST: u8 = Colour::MAX_COMPONENT * Colour::DISPLAY_SCALE;

/// Stable hashes of what the retail pack parses to.
mod pins {
    pub const FONTS: &str = "ba256eaf811c4af385c88435e493c0ab104a68b052828c0e6bfe266dc95c28d6";
    pub const SOUND_BANKS: &str = "4fbcb1a54eb433543c63576444670898e55dd9e9481d17ee4ecc942b6ecad900";
    pub const STRING_TABLES: &str = "0d7ebf97d4164594b92ccc9ac651cb74058251e2f8d163ff19a746a8783fa9d0";
    pub const NAME_LISTS: &str = "aaf5b48dd3cd86f531259bdea42ea9771c0c15736bb068222ad180033b88ad3f";
    pub const TRIG: &str = "dc42519310cc38a93293199686e520daa8822441f6dd75410da3734c9d9c9087";
    pub const FRONT_END_PALETTE: &str = "8d70e6ad8f2a4cfce3a8a54717db03c212afe602b2b3a5b6a431be07004ccd6c";
    pub const FRONT_END_BITMAPS: &str = "1751cefa5612bcde6f84f67a041b34752a5f675a521a324f78d146ecb6bf217a";
    pub const HIT_POINTS: &str = "aac0088a97787e56c2e7b0a2ded6910b0af46c7df855b3f2afd35bfcce25aed9";
    pub const ARMOUR: &str = "52fa9c3a05586e1e46db7b8a76ed7991da82c87cab04f08b0b95b53e2962dd87";
    pub const MASSES: &str = "6ffbda3ad2b3ad99e8fcde48fd20a559bef04dcf63dc618ef660ac1b9c8840ef";
    pub const WHEELS: &str = "4c357ed1762f60c7414bd9066ef464037db9e52836b84387dd9cbbadb3364a81";
    pub const ENGINES: &str = "939499c87f54c32c54d3c06837a224a9cad46a870b91489e3ffeb4513b94f756";
    pub const WEAPONS: &str = "cd8f9dc3deedfbfab90f2b35e7124c20325539b5b654a492de477f3ef43fe574";
    pub const FIRE_ENVELOPES: &str = "f9a2fa80b4fa17b0881ffd0f2a408e0b0b21b69bd2c42ee7fba7f67f5f6efc00";
    pub const PROJECTILES: &str = "c706a5e040b495ac6e70370d2125605b32915d96dfda611fcdb57f39b0ae7288";
    pub const SURFACES: &str = "8e7000a7c11e1e14b3aff231309445f5d57b68fff46fb2d38009ee694c2c527b";
    pub const ERAS: &str = "68ab7e44ce0a024e12fcd79ff3b7227eb15d3bca24a6df6fae8028dc87c2cdc1";
    pub const TILE_ART: &str = "de49c32cd65b2ecc18abe5ab61d81e153122b04dd499d248512fbfe285f6c684";
    pub const SHADE_TABLES: &str = "599ea668c23bdf2602f8ff0da69c95cd7aeb72dc40b7cb61f71df11c641daeef";
    pub const LIGHT_TABLES: &str = "ac1a8d2ad783b0e3e25c8b271dacf3e98f735facf4e1117b5996fa4459c15656";
    pub const TEXTURE_PAGES: &str = "b2d11c15c5464b4502dff69b73b9378b0e759adb99d12dc793f7693d9830f1a5";
    pub const MODELS: &str = "fdf0818e4fec2418466e215dfe9999dead63f81558b994d1120589b13cee2348";
    pub const PICTURES: &str = "2c920bf7602ff1940baa86467179c0ff3218cdaf16817964923fd31409014347";
    pub const LIQUID_TEXTURES: &str = "2e3ba3bbcb4ff4a430b126ccbbd148bf35c92eabd0daed0ad07a7db5f98b9b70";
}

fn item(pack: &Pack<'static>, chunk: Chunk, item: usize) -> &'static [u8] {
    pack.item(chunk, item)
        .unwrap_or_else(|| panic!("{chunk:?} has an item {item}"))
}

/// The one item of `T`'s chunk, parsed.
fn table<T: PackItem<'static>>(pack: &Pack<'static>) -> T
where
    T::Error: std::fmt::Display,
{
    assert_eq!(pack.item_count(T::CHUNK), 1, "{:?}", T::CHUNK);
    pack.read().unwrap_or_else(|error| panic!("{error}"))
}

#[test]
#[ignore = "needs OPENTANK_IMAGE"]
fn the_pack_has_the_retail_chunks() {
    let pack = pack();
    assert_eq!(Chunk::ALL.map(|chunk| pack.item_count(chunk)), CHUNK_ITEMS);
    assert!(LevelNumber::all().all(|level| !pack.level(level).is_empty()));
}

#[test]
#[ignore = "needs OPENTANK_IMAGE"]
fn every_font_ends_on_the_last_byte_of_its_glyphs() {
    let pack = pack();
    assert_eq!(pack.item_count(Chunk::FontTables), FONTS);
    let fonts: Vec<Font<'_>> = (0..FONTS)
        .map(|index| {
            let glyph_data = item(&pack, Chunk::FontGlyphs, index);
            let font =
                Font::parse(item(&pack, Chunk::FontTables, index), glyph_data).expect("the font parses");
            assert!((256..=264).contains(&font.glyphs().len()), "font {index}");
            let last = font.glyphs().last().expect("a font has glyphs");
            assert_eq!(
                last.pixels.as_ptr_range().end,
                glyph_data.as_ptr_range().end,
                "font {index}"
            );
            font
        })
        .collect();
    pin("fonts", &fonts, pins::FONTS);
}

#[test]
#[ignore = "needs OPENTANK_IMAGE"]
fn every_sound_bank_is_its_samples_end_to_end() {
    let pack = pack();
    let banks: Vec<SoundBank<'_>> = SOUND_BANK_SAMPLES
        .into_iter()
        .enumerate()
        .map(|(index, expected)| {
            let bank = item(&pack, Chunk::SoundBanks, index);
            let parsed =
                SoundBank::parse(item(&pack, Chunk::SoundDirectories, index), bank).expect("the bank parses");
            assert_eq!(parsed.samples().len(), expected, "bank {index}");
            let mut at = bank.as_ptr();
            for sample in parsed.samples() {
                assert_eq!(sample.data.as_ptr(), at, "bank {index}");
                assert!((3_000..=22_050).contains(&sample.rate), "bank {index}");
                at = sample.data.as_ptr_range().end;
            }
            assert_eq!(at, bank.as_ptr_range().end, "bank {index}");
            parsed
        })
        .collect();
    pin("sound banks", &banks, pins::SOUND_BANKS);
}

#[test]
#[ignore = "needs OPENTANK_IMAGE"]
fn the_string_tables_and_name_lists_parse() {
    let pack = pack();
    let filled: Vec<Language> = Language::ALL
        .into_iter()
        .filter(|language| pack.item_count(language.chunk()) != 0)
        .collect();
    assert_eq!(filled, [Language::UsEnglish]);
    let chunk = Language::UsEnglish.chunk();
    assert_eq!(pack.item_count(chunk), TextItem::COUNT);
    let strings = |item: TextItem| -> StringTable {
        pack.parse_item(chunk, item.index())
            .unwrap_or_else(|error| panic!("{error}"))
    };
    let names = |item: TextItem| -> NameList {
        pack.parse_item(chunk, item.index())
            .unwrap_or_else(|error| panic!("{error}"))
    };
    let messages: Vec<StringTable> = LevelNumber::all()
        .map(|level| strings(TextItem::LevelMessages(level)))
        .collect();
    assert_eq!(messages[0].strings.len(), LEVEL_MESSAGES);
    let front_end = strings(TextItem::FrontEnd);
    assert_eq!(front_end.strings.len(), FRONT_END_STRINGS);
    let status = strings(TextItem::Status);
    assert_eq!(status.strings.len(), STATUS_STRINGS);
    pin(
        "string tables",
        &(messages, front_end, status),
        pins::STRING_TABLES,
    );

    let weapons = Era::ALL.map(|era| names(TextItem::WeaponNames(era)));
    assert!(
        weapons
            .iter()
            .all(|list| list.names.len() == NameList::WEAPON_NAMES)
    );
    let shared = names(TextItem::SharedNames);
    assert_eq!(shared.names.len(), NameList::SHARED_NAMES);
    pin("name lists", &(weapons, shared), pins::NAME_LISTS);
}

/// An angle in radians as the inverse tables hold it: in units of 4,096 to the turn, rounded
/// down and capped just short of a quarter turn.
fn table_angle(radians: f64) -> u16 {
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        clippy::cast_precision_loss,
        reason = "the angles are from 0 to 1,024"
    )]
    let units = (radians * TURN as f64 / std::f64::consts::TAU).floor() as usize;
    u16::try_from(units.min(QUARTER_TURN - 1)).expect("a quarter turn fits 16 bits")
}

#[test]
#[ignore = "needs OPENTANK_IMAGE"]
#[expect(
    clippy::disallowed_methods,
    reason = "the tables are checked against the float trig functions"
)]
fn the_trig_tables_are_sines_and_inverse_tables() {
    let table: TrigTable = table(&pack());
    assert_eq!(table.sin(0), Fixed::ZERO);
    assert_eq!(table.sin(QUARTER_TURN), Fixed::ONE);
    assert_eq!(table.sines()[TURN], Fixed::ZERO);
    assert_eq!(table.cos(0), Fixed::ONE);
    assert_eq!(table.sines().len(), TrigTable::SINE_ENTRIES);
    for (angle, value) in table.sines().iter().enumerate() {
        #[expect(clippy::cast_precision_loss, reason = "an angle is below 5,120")]
        let exact = (angle as f64 * std::f64::consts::TAU / TURN as f64).sin();
        assert!((value.to_f64() - exact).abs() < 0.0001, "entry {angle}");
    }

    let scale = f64::from(u8::try_from(TrigTable::INVERSE_SCALE).unwrap());
    for index in 0..TrigTable::INVERSE_ENTRIES {
        let entry = f64::from(u8::try_from(index).unwrap());
        let ratio = entry / scale;
        assert_eq!(
            table.arcsines()[index],
            table_angle(ratio.asin()),
            "arcsine {index}"
        );
        assert_eq!(
            table.arccosines()[index],
            table_angle(ratio.acos()),
            "arccosine {index}"
        );
        let low = if index == TrigTable::INVERSE_SCALE {
            u16::try_from(QUARTER_TURN / 2 - 1).unwrap()
        } else {
            table_angle(ratio.atan())
        };
        assert_eq!(table.low_arctangents()[index], low, "low arctangent {index}");
        let high = table_angle((1.0 + (entry + 1.0) * 9.0 / (scale + 1.0)).atan());
        assert_eq!(table.high_arctangents()[index], high, "high arctangent {index}");
    }
    pin("trig tables", &table, pins::TRIG);
}

#[test]
#[ignore = "needs OPENTANK_IMAGE"]
fn the_front_end_palette_and_screens_parse() {
    let pack = pack();
    assert_eq!(pack.item_count(Chunk::FrontEndPalette), 1);
    let palette: Palette = pack
        .parse_item(Chunk::FrontEndPalette, 0)
        .unwrap_or_else(|error| panic!("{error}"));
    assert_eq!(palette.colours().len(), COLOURS);
    assert_eq!(palette.to_display().into_iter().flatten().max(), Some(BRIGHTEST));
    pin("front end palette", &palette, pins::FRONT_END_PALETTE);

    assert_eq!(pack.item_count(Chunk::FrontEndBitmaps), FrontEndBitmap::ALL.len());
    let bitmap = |bitmap: FrontEndBitmap| item(&pack, Chunk::FrontEndBitmaps, bitmap.index());
    let mut bitmaps = vec![
        IndexedImage::bar_step(bitmap(FrontEndBitmap::BarStep)).expect("the bar step parses"),
        IndexedImage::cursor_sheet(bitmap(FrontEndBitmap::Cursor)).expect("the cursors parse"),
    ];
    bitmaps.extend(
        [
            FrontEndBitmap::LoadingLogo,
            FrontEndBitmap::SmallExplosions,
            FrontEndBitmap::MediumExplosions,
            FrontEndBitmap::LargeExplosions,
        ]
        .map(|screen| IndexedImage::screen(bitmap(screen)).expect("the screen parses")),
    );
    pin("front end bitmaps", &bitmaps, pins::FRONT_END_BITMAPS);
}

#[test]
#[ignore = "needs OPENTANK_IMAGE"]
fn the_tables_by_type_number_parse() {
    let pack = pack();
    let hits: HitPointTable = table(&pack);
    assert_eq!(
        tally(hits.records().iter().map(|hits| hits.0)),
        BTreeMap::from([(10, 1), (1_024, 908), (2_048, 60), (6_144, 12), (10_240, 1)])
    );
    pin("hit points", &hits, pins::HIT_POINTS);

    let armour: ArmourTable = table(&pack);
    assert!(
        armour
            .records()
            .iter()
            .all(|armour| armour.0[0] == 0 && armour.0[1] <= 6)
    );
    assert_eq!(
        armour.records().iter().filter(|armour| armour.0[1] == 0).count(),
        697
    );
    pin("armour", &armour, pins::ARMOUR);

    let masses: MassTable = table(&pack);
    assert_eq!(
        masses
            .records()
            .iter()
            .filter(|mass| mass.0 == Fixed::ONE)
            .count(),
        631
    );
    assert_eq!(tally(masses.records().iter().map(|mass| mass.0)).len(), 10);
    pin("masses", &masses, pins::MASSES);
}

#[test]
#[ignore = "needs OPENTANK_IMAGE"]
fn the_part_tables_parse() {
    let pack = pack();
    let wheels: WheelTable = table(&pack);
    let unset: Vec<u8> = WheelNumber::all()
        .filter(|&wheel| !wheels.get(wheel).flags.contains(WheelFlags::GROUNDED))
        .map(WheelNumber::get)
        .collect();
    assert_eq!(unset, [14, 20, 24]);
    let first = wheels.records()[0].unread;
    assert!(wheels.records().iter().all(|wheel| wheel.unread == first));
    pin("wheels", &wheels, pins::WHEELS);

    let engines: EngineTable = table(&pack);
    let in_use = &engines.records()[..EngineNumber::COUNT - 1];
    let powers: Vec<u8> = in_use.iter().map(|engine| engine.power).collect();
    assert_eq!(powers, [1, 2, 4, 1, 2, 4, 1, 2, 4, 1, 2, 4, 8]);
    let exhausts: Vec<usize> = in_use.iter().map(|engine| engine.exhaust_points.len()).collect();
    assert_eq!(exhausts, [1, 2, 4, 1, 2, 4, 1, 2, 4, 1, 2, 4, 0]);
    pin("engines", &engines, pins::ENGINES);

    let weapons: WeaponTable = table(&pack);
    let flagged: Vec<u8> = WeaponNumber::all()
        .filter(|&weapon| weapons.get(weapon).flags.contains(WeaponFlags::SOUND_PER_BURST))
        .map(WeaponNumber::get)
        .collect();
    assert_eq!(flagged, [2, 4, 19, 32, 48]);
    pin("weapons", &weapons, pins::WEAPONS);
    let started = weapons.records().iter().flat_map(|weapon| {
        let used = [WeaponFlags::FIRST_MATERIAL, WeaponFlags::SECOND_MATERIAL];
        let numbers = used.into_iter().zip(weapon.materials);
        numbers.filter_map(|(flag, number)| weapon.flags.contains(flag).then_some(number))
    });
    assert_eq!(tally(started), BTreeMap::from(MATERIAL_ANIMATIONS_OF_WEAPONS));

    let envelopes: FireEnvelopeTable = table(&pack);
    let steps: Vec<(bool, u8)> = envelopes.records()[1]
        .steps
        .iter()
        .map(|step| (step.firing, step.length))
        .collect();
    assert_eq!(steps, [(false, 2), (true, 1), (false, 77)]);
    pin("fire envelopes", &envelopes, pins::FIRE_ENVELOPES);

    let projectiles: ProjectileTable = table(&pack);
    assert_eq!(projectiles.records().len(), 61);
    pin("projectiles", &projectiles, pins::PROJECTILES);

    let surfaces: SurfaceTable = table(&pack);
    let last = SurfaceNumber::all().last().expect("there are surfaces");
    assert_eq!(surfaces.get(last).0[1], Fixed::ONE);
    pin("surfaces", &surfaces, pins::SURFACES);

    let eras: Eras = table(&pack);
    let kinds = tally(eras.records().iter().map(|record| record.part.kind().raw()));
    assert_eq!(kinds, BTreeMap::from([(0, 26), (1, 13), (2, 80)]));
    let set = |kind, number| eras.set_of(Part::new(kind, number).expect("the part exists"));
    assert_eq!(set(0, 4), Some(EraSet::Medieval));
    assert_eq!(set(0, 24), Some(EraSet::Shared));
    assert_eq!(set(1, 12), Some(EraSet::Shared));
    assert_eq!(set(2, 19), Some(EraSet::Medieval));
    pin("eras", &eras, pins::ERAS);
}

#[test]
#[ignore = "needs OPENTANK_IMAGE"]
fn the_tile_art_holds_13_sets_and_a_palette_for_each_era() {
    let pack = pack();
    let art: TileArt<'_> = table(&pack);
    let first = art.era(Era::StoneAge);
    for era in Era::ALL {
        let tiles = art.era(era);
        assert_eq!(
            tiles.sets().each_ref().map(|set| set.variants().len()),
            SET_VARIANTS,
            "{era:?}"
        );
        assert_eq!(tiles.palette(), first.palette(), "{era:?}");
        for band in Band::all() {
            for other in 2..=6 {
                assert!(
                    tiles.variant(Ground::new(band, 0), Other::new(other)).is_some(),
                    "{era:?}"
                );
                assert!(
                    tiles.variant(Ground::new(band, 1), Other::new(other)).is_some(),
                    "{era:?}"
                );
            }
        }
    }
    let brightest = first.palette().to_display().into_iter().flatten().max();
    assert!(brightest.is_some_and(|component| component <= BRIGHTEST));
    pin("tile art", &art, pins::TILE_ART);
}

#[test]
#[ignore = "needs OPENTANK_IMAGE"]
fn every_square_shape_cuts_from_the_grass_set() {
    let pack = pack();
    let art: TileArt<'_> = table(&pack);
    let grass = art.era(Era::StoneAge).sets()[3].variants();
    let covered: Vec<usize> = SquareShape::all()
        .map(|shape| {
            let square = Square::cut([&grass[0], &grass[1], &grass[0], &grass[1]], shape);
            let in_spans: usize = square.spans().iter().map(|span| span.pixels.len()).sum();
            let pixels = square.pixels();
            assert_eq!(pixels.len(), SQUARE_WIDTH * square.height(), "{shape:?}");
            assert_eq!(pixels.iter().flatten().count(), in_spans, "{shape:?}");
            in_spans
        })
        .collect();
    let piece = SQUARE_WIDTH * SQUARE_WIDTH / (2 * Piece::ALL.len());
    assert_eq!(
        (covered[0], covered[1], covered[5]),
        (2 * piece, piece, 3 * piece)
    );
    assert_eq!(covered[9..27], [&covered[..9], &covered[..9]].concat());
}

#[test]
#[ignore = "needs OPENTANK_IMAGE"]
fn the_shade_and_light_tables_parse() {
    let pack = pack();
    assert_eq!(pack.item_count(Chunk::ShadeTables), SHADE_TABLES);
    let shades: Vec<ShadeTable<'_>> = pack
        .parse_items(Chunk::ShadeTables)
        .expect("the shade tables parse");
    let unchanged = (0..=u8::MAX)
        .filter(|&colour| shades[0].shade(FULL_BRIGHTNESS, colour) == Some(colour))
        .count();
    assert_eq!(unchanged, 241);
    pin("shade tables", &shades, pins::SHADE_TABLES);

    assert_eq!(pack.item_count(Chunk::LightTables), LIGHT_TABLES);
    let lights: Vec<LightTable<'_>> = pack
        .parse_items(Chunk::LightTables)
        .expect("the light tables parse");
    pin("light tables", &lights, pins::LIGHT_TABLES);
}

#[test]
#[ignore = "needs OPENTANK_IMAGE"]
fn the_texture_pages_and_liquid_textures_parse() {
    let pack = pack();
    let sets = EraSet::ALL;
    let count: usize = sets.into_iter().map(TexturePage::count).sum();
    assert_eq!(pack.item_count(Chunk::Textures), count);
    for set in sets {
        let last = TexturePage::count(set) - 1;
        assert!(
            TexturePage::item(set, last).is_some_and(|item| item < count),
            "{set:?}"
        );
        assert_eq!(TexturePage::item(set, last + 1), None, "{set:?}");
    }
    let pages: Vec<TexturePage<'_>> = pack.parse_items(Chunk::Textures).expect("the pages parse");
    pin("texture pages", &pages, pins::TEXTURE_PAGES);

    assert_eq!(pack.item_count(Chunk::LiquidTextures), LiquidTexture::COUNT);
    let strips: Vec<LiquidTexture<'_>> = pack
        .parse_items(Chunk::LiquidTextures)
        .expect("the liquid textures parse");
    assert_eq!(tally(strips[0].0.pixels().iter().copied()).len(), 9);
    pin("liquid textures", &strips, pins::LIQUID_TEXTURES);
}

#[test]
#[ignore = "needs OPENTANK_IMAGE"]
fn the_models_parse() {
    let pack = pack();
    let sets: Vec<ModelSet> = pack.parse_items(Chunk::Models).expect("the model items parse");
    let counts: Vec<(usize, usize)> = sets
        .iter()
        .map(|set| {
            let faces = set.models().iter().map(|model| model.faces().len()).sum();
            (set.models().len(), faces)
        })
        .collect();
    assert_eq!(counts, MODEL_ITEMS);
    for set in EraSet::ALL {
        assert!(ModelSet::item(set) < sets.len(), "{set:?}");
    }
    let models = || sets.iter().flat_map(ModelSet::models);
    let faces = || models().flat_map(Model::faces);
    assert_eq!(
        tally(faces().map(|face| face.flags.bits())),
        BTreeMap::from([
            (FaceFlags::empty().bits(), faces().count() - TEXTURED_FACES),
            (FaceFlags::TEXTURED.bits(), TEXTURED_FACES)
        ])
    );
    assert!(models().all(|model| model.flag_mask() == FaceFlags::all()));
    assert_eq!(
        models().map(|model| model.vertices().len()).max(),
        Some(MOST_VERTICES)
    );
    assert_eq!(models().map(|model| model.faces().len()).max(), Some(MOST_FACES));
    pin("models", &sets, pins::MODELS);
}

#[test]
#[ignore = "needs OPENTANK_IMAGE"]
fn the_picture_text_gives_215_rectangles_on_the_pages_of_their_sets() {
    let pack = pack();
    let pictures: PictureTable = pack.read().unwrap_or_else(|error| panic!("{error}"));
    assert_eq!(pictures.pictures().len(), PictureNumber::COUNT);
    let most = |side: fn(&Rectangle) -> u16| {
        let sides = pictures
            .pictures()
            .iter()
            .map(|picture| side(&picture.rectangle()));
        sides.max()
    };
    assert_eq!(
        (most(Rectangle::width), most(Rectangle::height)),
        WIDEST_AND_TALLEST_PICTURE
    );
    for picture in pictures.pictures() {
        let pages = if picture.set() == EraSet::Shared {
            SHARED_PICTURE_PAGES
        } else {
            ERA_PICTURE_PAGES
        };
        assert!(
            pages.contains(&picture.page()),
            "picture {}",
            picture.number().get()
        );
    }
    pin("pictures", &pictures, pins::PICTURES);
}

#[test]
#[ignore = "needs OPENTANK_IMAGE"]
fn the_frame_text_gives_631_frames_of_five_kinds() {
    let frames: FrameTable = pack().read().unwrap_or_else(|error| panic!("{error}"));
    assert_eq!(frames.frames().len(), FrameTable::FRAMES);
    let kinds = tally(frames.frames().iter().map(|frame| frame.kind.flags().bits()));
    assert_eq!(kinds, BTreeMap::from(FRAME_KINDS));
}

#[test]
#[ignore = "needs OPENTANK_IMAGE"]
fn the_wave_text_gives_12_presets_with_a_still_one_first() {
    let presets: WavePresets = pack().read().unwrap_or_else(|error| panic!("{error}"));
    let [still, moving @ ..] = presets.presets();
    assert_eq!((still.x_amplitude, still.z_amplitude), (Fixed::ZERO, Fixed::ZERO));
    assert_eq!((still.x_period.get(), still.z_period.get()), (1, 1));
    assert!(
        moving
            .iter()
            .all(|preset| (preset.x_period.get(), preset.z_period.get()) == (19, 19))
    );
    assert!(moving.iter().all(|preset| preset.x_amplitude > Fixed::ZERO));
    assert!(
        presets
            .presets()
            .iter()
            .all(|preset| (preset.x_angle, preset.z_angle) == (0, 0))
    );
}

#[test]
#[ignore = "needs OPENTANK_IMAGE"]
fn the_marker_text_gives_123_markers_of_two_kinds() {
    let markers: MarkerTable = pack().read().unwrap_or_else(|error| panic!("{error}"));
    let kinds: Vec<Option<u16>> = markers
        .markers()
        .iter()
        .map(|marker| marker.flags().map(|flags| flags.bits()))
        .collect();
    let (plain, blended) = kinds.split_at(MARKERS_COPIED);
    assert!(plain.iter().all(|kind| *kind == Some(18)));
    assert_eq!(blended, [Some(16_410); MarkerTable::MARKERS - MARKERS_COPIED]);
}

#[test]
#[ignore = "needs OPENTANK_IMAGE"]
fn the_panel_art_has_the_same_items_in_every_era_with_its_own_shadow_colour() {
    use tt_formats::era::Era;
    use tt_formats::panel::{PanelArt, Place};
    let pack = pack();
    let art: PanelArt<'_> = pack.read().unwrap_or_else(|error| panic!("{error}"));
    let place = |(x, y, w, h): (u16, u16, u16, u16)| Place { x, y, w, h };
    let places = |pictures: &[tt_formats::panel::Picture<'_>]| -> Vec<Place> {
        pictures.iter().map(|picture| picture.place).collect()
    };
    let shadows = [92, 94, 186, 133];
    for (era, colour) in Era::ALL.into_iter().zip(shadows) {
        let panel = art.era(era);
        assert_eq!(panel.version, 4, "{era:?}");
        assert_eq!(panel.picture.place, place((0, 0, 168, 480)), "{era:?}");
        assert_eq!(
            places(&panel.borders_shown),
            [(168, 0, 472, 8), (168, 472, 472, 8), (632, 8, 8, 464)].map(place),
            "{era:?}"
        );
        assert_eq!(
            places(&panel.borders_hidden),
            [(0, 0, 640, 8), (0, 472, 640, 8), (0, 8, 8, 464), (632, 8, 8, 464)].map(place),
            "{era:?}"
        );
        assert_eq!(panel.shadow, [colour, 5, 3], "{era:?}");
        let numbers = |items: &[tt_formats::panel::Item<'_>]| {
            let mut numbers: Vec<u8> = items.iter().map(|item| item.number).collect();
            numbers.sort_unstable();
            numbers
        };
        assert_eq!(numbers(&panel.back), [6, 12, 15, 23, 45, 49], "{era:?}");
        let front = numbers(&panel.front);
        for number in [0, 1, 2, 3, 4, 5, 10, 11, 13, 17, 18, 19, 46, 47, 50, 51, 56, 57] {
            assert!(front.contains(&number), "{era:?} has item {number} in front");
        }
        let button = |number: u8| panel.front.iter().find(|item| item.number == number);
        for number in 0..6 {
            let button = button(number).expect("a group button");
            assert_eq!(button.ids[0], u16::from(number) + 2, "{era:?}");
            assert!(
                button.frames[0].is_some() && button.frames[2].is_some(),
                "{era:?}"
            );
        }
    }
    let stone = art.era(Era::StoneAge);
    let at = |number: u8| {
        let items = stone.front.iter().chain(&stone.back);
        items
            .into_iter()
            .find(|item| item.number == number)
            .map(|item| item.place)
    };
    assert_eq!(at(12), Some(place((45, 247, 80, 200))));
    assert_eq!(at(17), Some(place((148, 253, 6, 175))));
    assert_eq!(at(23), Some(place((88, 251, 32, 3))));
    assert_eq!(at(50), Some(place((15, 157, 128, 12))));
    assert_eq!(at(56), Some(place((109, 247, 12, 200))));
}

#[test]
#[ignore = "needs OPENTANK_IMAGE"]
fn the_radar_dots_are_five_pictures_of_the_sizes_the_set_up_reads() {
    use tt_formats::dots::DotPictures;
    let pack = pack();
    let dots = DotPictures::read(pack.items(Chunk::Sprites)).unwrap_or_else(|error| panic!("{error}"));
    for (size, (width, height)) in DotPictures::SIZES.into_iter().enumerate() {
        let (read, pixels) = dots.picture(size).expect("a picture of each size");
        assert_eq!((read, pixels.len()), (width, width * height), "size {size}");
    }
}
