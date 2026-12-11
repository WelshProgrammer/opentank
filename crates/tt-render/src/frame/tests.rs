use tt_formats::Parse as _;
use tt_formats::era::Era;
use tt_formats::frames::text as frame_text;
use tt_formats::level::{Array, Objects, Player, Terrain, Water, object_section};
use tt_formats::liquid::Liquid;
use tt_formats::markers::text as marker_text;
use tt_formats::model::ModelSet;
use tt_formats::objects::{
    ArmourTable, Eras, FireEnvelopeTable, HitPointTable, MassTable, ProjectileTable, SurfaceTable,
    WeaponTable,
};
use tt_formats::pictures::text as picture_text;
use tt_formats::shade::{SHADE_LEVELS, SHADE_TABLES, ShadeTable};
use tt_formats::testutil::{
    TestFace, TestModel, armour_item, eras_item, hit_point_item, mass_item, model_item, surface_item,
    tile_art, trig_item,
};
use tt_formats::texture::{LiquidTexture, TexturePage};
use tt_formats::tiles::TileArt;
use tt_formats::trig::TrigTable;
use tt_formats::waves::WavePresets;
use tt_map::Map;
use tt_world::{Flags, Setting, Tables};

use super::*;

mod instances;
mod layout;
mod markers;
mod shadows;

/// 1.0 in 16.16.
const ONE: i32 = tt_formats::Fixed::ONE.0;

/// The byte every texel of a liquid's strip has.
const LIQUID: u8 = 90;

/// The byte every light table writes for a source other than 0. A source of 0 leaves the
/// surface as it is.
const SHADOW: u8 = 77;

/// The pages the shared set is filled up to with zeros unless a test asks for fewer, so
/// that it has a shadow page.
const SHARED_PAGES: usize = 16;

/// The byte every pixel of the ground has.
const GROUND: u8 = 1;

/// The type of a boulder and of a sheep, which `Array::BouldersAndSheep` makes: models 16 and
/// 34 of the shared set.
const BOULDER: u16 = 575;
const SHEEP: u16 = 593;

/// The view that puts point (4, 4) of a map 9 points a side in the middle of the picture:
/// that point at height 0 is pixel (192, 282) of the map's plane.
const VIEW: ScreenPoint = ScreenPoint {
    x: 192 - 320,
    y: 282 - 240,
};

/// Where the tiles put that point on the surface: the middle of the picture, column 368 of
/// row 276 from the top.
const MIDDLE: (usize, usize) = (368, 276);

/// A level square of half a map point a side about the model's origin, seen from above, in
/// one flat colour that the light does not reach.
fn square(colour: u8) -> TestModel {
    TestModel {
        flag_mask: u16::MAX,
        vertices: vec![[-64, 0, -64], [64, 0, -64], [64, 0, 64], [-64, 0, 64]],
        faces: vec![TestFace {
            colour,
            flags: 0,
            page: 0,
            normal: [0; 3],
            corners: vec![(0, 0, 0), (1, 0, 0), (2, 0, 0), (3, 0, 0)],
        }],
    }
}

/// The width and height of every test picture, whose box reaches 42,479 above and below
/// its middle.
const PICTURE_SIZE: (u16, u16) = (58, 46);

/// The first frame of picture animation 83, which a switch of kind 0 shows from the step
/// it is made. In these tests it is the rectangle of the switch's own picture, copied as
/// the picture is.
const SWITCH_OFF_FRAME: usize = 606;

/// The frames of the tests: each a blended rectangle 8 by 16 whose column is its number,
/// but for the switch's.
fn frame_table() -> FrameTable {
    let column = |frame: usize| u8::try_from(frame % 200).unwrap();
    let [width, height] = [PICTURE_SIZE.0, PICTURE_SIZE.1].map(|side| u8::try_from(side).unwrap());
    let shown = |frame: usize| match frame {
        SWITCH_OFF_FRAME => ('O', [7, 9, width, height]),
        _ => ('S', [column(frame), 3, 8, 16]),
    };
    FrameTable::parse(&frame_text(8, shown)).unwrap()
}

/// The markers of the tests: marker `n` is a copied rectangle 12 by 6 whose column is `n`.
fn marker_table() -> MarkerTable {
    let shown = |marker: usize| {
        (
            'O',
            [u8::try_from(marker).unwrap(), 40, MARKER_SIZE.0, MARKER_SIZE.1],
        )
    };
    MarkerTable::parse(&marker_text(shown)).unwrap()
}

/// The width and height of every test marker.
const MARKER_SIZE: (u8, u8) = (12, 6);

/// The page of its own set every test picture is on.
const PICTURE_PAGE: u8 = 1;

/// A record of `Array::TerrainSprites`: a sprite of `sprite_type` on map point (`x`, `z`).
fn sprite(x: u16, z: u16, sprite_type: u8) -> Vec<u8> {
    let mut record = vec![0; 12];
    record[..2].copy_from_slice(&x.to_le_bytes());
    record[2..4].copy_from_slice(&z.to_le_bytes());
    record[8] = sprite_type;
    record
}

/// A record of `Array::Switches` at `position`: a switch of the stone age, type 70.
fn switch(position: [i32; 3]) -> Vec<u8> {
    let mut record = vec![0; 36];
    record[4..16].copy_from_slice(position.map(i32::to_le_bytes).as_flattened());
    record
}

/// A record of `Array::BouldersAndSheep` at `position`: a boulder, or a sheep when `sheep` is
/// set. The sheep starts infected (bit 1 of its `sheep_start` word), so it chooses no step and
/// its model is the one of its type.
fn placed(position: [i32; 3], sheep: bool) -> Vec<u8> {
    const INFECTED: u8 = 2;
    let mut record = vec![0; 32];
    record[4..16].copy_from_slice(position.map(i32::to_le_bytes).as_flattened());
    if sheep {
        record[29] = 4;
        record[30] = INFECTED;
    }
    record
}

fn slices(records: &[Vec<u8>]) -> Vec<&[u8]> {
    records.iter().map(Vec::as_slice).collect()
}

/// What a test frame is drawn from.
struct Setup {
    /// The models of the types that are not empty.
    models: Vec<(u16, TestModel)>,
    /// The records of `Array::BouldersAndSheep`.
    records: Vec<Vec<u8>>,
    /// The byte that fills each page of each set.
    pages: [Vec<u8>; 5],
    /// The records of `Array::TerrainSprites`.
    sprites: Vec<Vec<u8>>,
    /// The records of `Array::Switches`.
    switches: Vec<Vec<u8>>,
    /// The records of `Array::Cranes`.
    cranes: Vec<Vec<u8>>,
    /// The level's players.
    players: Vec<Player>,
    /// The models of the stone age set, from model 0.
    stone_age: Vec<TestModel>,
    /// The level's water.
    water: Water,
    /// The wave presets.
    waves: WavePresets,
    /// Steps of the world before the frame is drawn.
    steps: usize,
    /// The pages the shared set is filled up to with zeros.
    shared_pages: usize,
    /// How many models of the shared set the frame is drawn from, when fewer than the world
    /// is made with.
    drawn_shared: Option<usize>,
}

impl Setup {
    fn new(models: Vec<(u16, TestModel)>, records: Vec<Vec<u8>>) -> Self {
        Self {
            models,
            records,
            pages: Default::default(),
            sprites: Vec::new(),
            switches: Vec::new(),
            cranes: Vec::new(),
            players: Vec::new(),
            stone_age: Vec::new(),
            water: Water::default(),
            waves: tt_formats::waves::still(),
            steps: 0,
            shared_pages: SHARED_PAGES,
            drawn_shared: None,
        }
    }

    /// Draws the world of the records on a flat map of 9 points a side, seen at `view`, on a
    /// surface cleared to 0. Row `r` of the shade array turns colour `c` into `r + c`.
    fn draw(&self, view: ScreenPoint) -> (Surface, Drawn) {
        self.stage(|art, world, _| {
            let mut surface = Surface::game();
            let drawn = Frame::new(Order::Original).draw(&mut surface, art, world, view);
            (surface, drawn)
        })
    }

    /// The 140 models of the shared set from type 16 below the boulder's: the ones listed,
    /// and empty ones between them.
    fn shared_models(&self) -> Vec<TestModel> {
        const SHARED_MODELS: u16 = 140;
        let first_shared = BOULDER - 16;
        (first_shared..first_shared + SHARED_MODELS)
            .map(|number| {
                let listed = self.models.iter().find(|(listed, _)| *listed == number);
                listed.map_or_else(TestModel::default, |(_, model)| model.clone())
            })
            .collect()
    }

    /// Makes the world of the records on a flat map of 9 points a side and what a frame of
    /// it is drawn from, and gives what `then` makes of them. The models are chromed as
    /// they are for a level with no player. Frame `n` of the picture animations is 8 by 16
    /// at column `n` mod 200 and row 3, and blended through entry 3.
    fn stage<R>(&self, then: impl FnOnce(&Art<'_>, &mut World, &Tables<'_>) -> R) -> R {
        const SIDE: u8 = 9;
        let shared_models = self.shared_models();
        let set = |models: &[TestModel]| ModelSet::parse(&model_item(models)).unwrap();
        let table = |shared: &[TestModel]| {
            ModelTable::new([set(&self.stone_age), set(&[]), set(&[]), set(&[]), set(shared)])
        };
        let mut models = table(&shared_models);
        let chrome = Chromed::of_eras(&mut models, None, false);
        let trig = TrigTable::parse(&trig_item()).unwrap();
        let (width, height) = PICTURE_SIZE;
        let pictures =
            PictureTable::parse(&picture_text(|_| PICTURE_PAGE, |_| [7, 9, width, height])).unwrap();
        let masses = MassTable::parse(&mass_item(65_536)).unwrap();
        let hit_points = HitPointTable::parse(&hit_point_item(1)).unwrap();
        let armour = ArmourTable::parse(&armour_item(0)).unwrap();
        let surfaces = SurfaceTable::parse(&surface_item(0, 0)).unwrap();
        let eras = Eras::parse(&eras_item(|_, _| 0)).unwrap();
        let weapons = WeaponTable::parse(&vec![0; 80 * 24]).unwrap();
        let envelopes = FireEnvelopeTable::parse(&vec![0; 80 * 48]).unwrap();
        let projectiles = ProjectileTable::parse(&vec![0; 61 * 24]).unwrap();
        let tables = Tables {
            models: &models,
            pictures: &pictures,
            trig: &trig,
            waves: &self.waves,
            masses: &masses,
            hit_points: &hit_points,
            armour: &armour,
            surfaces: &surfaces,
            eras: &eras,
            weapons: &weapons,
            envelopes: &envelopes,
            projectiles: &projectiles,
        };

        let points = vec![0; usize::from(SIDE) * usize::from(SIDE)];
        let map = Map::plain(&Terrain::new(SIDE, SIDE, &points, [0, 2, 4, 8, 14]).unwrap()).unwrap();
        let section = object_section(&[
            (Array::BouldersAndSheep, &slices(&self.records)),
            (Array::Switches, &slices(&self.switches)),
            (Array::Cranes, &slices(&self.cranes)),
            (Array::TerrainSprites, &slices(&self.sprites)),
        ]);
        let objects = Objects::parse(&section).unwrap();
        let mut world =
            World::new(map, &self.water, &objects, &self.players, &tables, Setting::Tough).unwrap();
        for _ in 0..self.steps {
            world.step(&tables);
        }

        let art_item = tile_art(|_| GROUND);
        let art = TileArt::parse(&art_item).unwrap();
        let tiles = art.era(Era::StoneAge);
        let mut fills = self.pages.clone();
        let shared = fills[4].len().max(self.shared_pages);
        fills[4].resize(shared, 0);
        let page_items = fills.map(|fills| fills.iter().map(|fill| vec![*fill; 65_536]).collect::<Vec<_>>());
        let pages = TexturePages::new(page_items.each_ref().map(|items| {
            items
                .iter()
                .map(|item| TexturePage::parse(item).unwrap())
                .collect()
        }));
        let shade_item: Vec<u8> = (0..SHADE_LEVELS * 256)
            .map(|at| (at / 256 + at % 256).to_le_bytes()[0])
            .collect();
        let shades = ShadeArray::new([ShadeTable::parse(&shade_item).unwrap(); SHADE_TABLES]);
        let light_item: Vec<u8> = (0..65_536_usize)
            .map(|at| if at < 256 { at.to_le_bytes()[0] } else { SHADOW })
            .collect();
        let lights = [LightTable::parse(&light_item).unwrap(); LIGHT_TABLES];
        let liquid_item = vec![LIQUID; 16_384];
        let strips: Vec<(Liquid, LiquidTexture<'_>)> = Liquid::ALL
            .into_iter()
            .filter(|liquid| self.water.pools().any(|pool| pool.liquid == *liquid))
            .map(|liquid| (liquid, LiquidTexture::parse(&liquid_item).unwrap()))
            .collect();
        let base = vec![0; 65_536];
        let liquids = LiquidPage::new(&TexturePage::parse(&base).unwrap(), &strips).unwrap();
        let pages = pages.with_liquids(liquids.page());
        let frames = frame_table();
        let markers = marker_table();
        let drawn = self.drawn_shared.map(|count| table(&shared_models[..count]));
        let art = Art::new(
            tiles,
            Shapes {
                models: drawn.as_ref().unwrap_or(&models),
                pictures: &pictures,
                frames: &frames,
                markers: &markers,
                chrome: &chrome,
            },
            &pages,
            &liquids,
            &trig,
            Shading { shades, lights },
        );

        then(&art, &mut world, &tables)
    }
}

/// The columns and rows from the top that hold `byte`: the first and last of each, or `None`
/// when no pixel has it.
fn extent(surface: &Surface, byte: u8) -> Option<[(usize, usize); 2]> {
    let width = usize::from(surface.width());
    let places = || {
        let pixels = surface.pixels().iter().enumerate();
        pixels
            .filter(move |(_, pixel)| **pixel == byte)
            .map(move |(at, _)| (at % width, at / width))
    };
    let columns = (places().map(|(x, _)| x).min()?, places().map(|(x, _)| x).max()?);
    let rows = (places().map(|(_, y)| y).min()?, places().map(|(_, y)| y).max()?);
    Some([columns, rows])
}

fn pixel(surface: &Surface, column: usize, row: usize) -> u8 {
    surface.pixels()[row * usize::from(surface.width()) + column]
}

#[test]
fn the_instance_parameters_are_list_three_and_shade_row_0_but_for_ten_models() {
    let of = |number: u16| parameters(TypeNumber::try_from(number).unwrap());
    for number in [62, 70, 215, 223, 339, 347, 477, 485, 895] {
        assert_eq!(of(number), (ListNumber::Under, 0), "model {number}");
    }
    for number in [0, 61, 63, 575, 577, 894, 896, 979] {
        assert_eq!(of(number), (ListNumber::Sorted, 0), "model {number}");
    }
    assert_eq!(of(576), (ListNumber::Sorted, 147));
}

/// The square is a diamond 24 columns wide and 11 rows high. Its middle is half a column to
/// the left of the place the tiles give the point it stands on and 4 rows above it, where the
/// view puts a point of height 0.
#[test]
fn a_model_is_drawn_over_the_ground_a_few_rows_above_its_point_on_the_tiles() {
    let setup = Setup::new(
        vec![(BOULDER, square(200))],
        vec![placed([4 * ONE, 0, 4 * ONE], false)],
    );
    let (surface, drawn) = setup.draw(VIEW);
    assert_eq!(drawn.models, 1);
    assert_eq!(drawn.polygons - drawn.shadows, 1);
    assert_eq!((drawn.pictures, drawn.refused, drawn.refusal), (0, 0, None));
    assert!(!drawn.filled);
    assert!(drawn.squares > 0);

    let [columns, rows] = extent(&surface, 216).expect("the square is drawn at level 16");
    assert_eq!(columns, (MIDDLE.0 - 13, MIDDLE.0 + 10));
    assert_eq!(rows, (MIDDLE.1 - 9, MIDDLE.1 + 1));
    assert_eq!(pixel(&surface, MIDDLE.0, MIDDLE.1 - 4), 216);
    assert_eq!(pixel(&surface, MIDDLE.0, MIDDLE.1 + 4), GROUND);
    assert_eq!(pixel(&surface, MIDDLE.0 + 20, MIDDLE.1 - 4), GROUND);
}

#[test]
fn a_higher_object_is_drawn_31_rows_up_for_each_map_point() {
    let at = |height: i32| {
        let setup = Setup::new(
            vec![(BOULDER, square(200))],
            vec![placed([4 * ONE, height, 4 * ONE], false)],
        );
        extent(&setup.draw(VIEW).0, 216).unwrap()
    };
    let [columns, rows] = at(0);
    let [raised_columns, raised_rows] = at(ONE);
    assert_eq!(raised_columns, columns);
    assert_eq!(raised_rows, (rows.0 - 31, rows.1 - 31));
}

/// A map point is 24 columns and 12 rows to the tiles and 23.96 columns and 11.91 rows to the
/// view, so 48 rows of the ground are 47.64 rows to a model.
#[test]
fn the_models_move_with_the_ground_as_the_view_moves() {
    let setup = Setup::new(
        vec![(BOULDER, square(200))],
        vec![placed([4 * ONE, 0, 4 * ONE], false)],
    );
    let [columns, rows] = extent(&setup.draw(VIEW).0, 216).unwrap();
    let moved = ScreenPoint {
        x: VIEW.x + 96,
        y: VIEW.y - 48,
    };
    let (surface, _) = setup.draw(moved);
    let [moved_columns, moved_rows] = extent(&surface, 216).unwrap();
    assert_eq!(moved_columns, (columns.0 - 96, columns.1 - 96));
    assert_eq!(moved_rows, (rows.0 + 47, rows.1 + 47));
}

/// A step of (1, 0.824, 1) is along the line of sight, so both squares land on the same
/// pixels, and the one further along it is nearer the viewer.
#[test]
fn the_nearer_of_two_models_covers_the_farther_whichever_is_made_first() {
    let far = [4 * ONE, 0, 4 * ONE];
    let near = [5 * ONE, 54_010, 5 * ONE];
    let models = vec![(BOULDER, square(200)), (SHEEP, square(100))];
    let colour_in_the_middle = |records: Vec<Vec<u8>>| {
        let (surface, drawn) = Setup::new(models.clone(), records).draw(VIEW);
        assert_eq!((drawn.models, drawn.polygons - drawn.shadows), (2, 2));
        pixel(&surface, MIDDLE.0, MIDDLE.1 - 4)
    };
    assert_eq!(
        colour_in_the_middle(vec![placed(far, false), placed(near, true)]),
        116
    );
    assert_eq!(
        colour_in_the_middle(vec![placed(near, true), placed(far, false)]),
        116
    );
    assert_eq!(
        colour_in_the_middle(vec![placed(near, false), placed(far, true)]),
        216
    );
    assert_eq!(
        colour_in_the_middle(vec![placed(far, true), placed(near, false)]),
        216
    );
}

#[test]
fn models_are_cut_to_the_picture() {
    let setup = Setup::new(
        vec![(BOULDER, square(200))],
        vec![placed([4 * ONE, 0, 4 * ONE], false)],
    );
    let left = ScreenPoint {
        x: VIEW.x + 320,
        y: VIEW.y,
    };
    let (surface, drawn) = setup.draw(left);
    assert_eq!(drawn.polygons - drawn.shadows, 1);
    let [columns, _] = extent(&surface, 216).unwrap();
    assert_eq!(columns, (48, 58));

    let above = ScreenPoint {
        x: VIEW.x,
        y: VIEW.y + 236,
    };
    let [_, rows] = extent(&setup.draw(above).0, 216).unwrap();
    assert_eq!(rows, (36, 42));

    let gone = ScreenPoint {
        x: VIEW.x,
        y: VIEW.y + 300,
    };
    let (surface, drawn) = setup.draw(gone);
    assert_eq!(extent(&surface, 216), None);
    assert_eq!(
        (drawn.models, drawn.out_of_view, drawn.polygons - drawn.shadows),
        (0, 1, 0),
        "its place is 60 rows above the view and its radius is 48"
    );
}

#[test]
fn a_textured_face_reads_the_page_of_its_models_set() {
    let mut textured = square(0);
    textured.faces[0].flags = FaceFlags::TEXTURED.bits();
    textured.faces[0].page = 1;
    let mut setup = Setup::new(
        vec![(BOULDER, textured)],
        vec![placed([4 * ONE, 0, 4 * ONE], false)],
    );
    setup.pages = [vec![10, 11], vec![20], vec![], vec![40], vec![50, 51, 52]];
    let (surface, drawn) = setup.draw(VIEW);
    assert_eq!((drawn.polygons - drawn.shadows, drawn.refused), (1, 0));
    assert_eq!(pixel(&surface, MIDDLE.0, MIDDLE.1 - 4), 16 + 51);

    setup.pages = [vec![10, 11], vec![20], vec![], vec![40], vec![50]];
    setup.shared_pages = 0;
    let (surface, drawn) = setup.draw(VIEW);
    assert_eq!((drawn.polygons, drawn.refused), (0, 1 + drawn.shadows));
    assert_eq!(drawn.refusal, Some(Error::Page { page: 18, count: 5 }));
    assert_eq!(pixel(&surface, MIDDLE.0, MIDDLE.1 - 4), GROUND);
}

#[test]
fn a_model_whose_first_face_is_a_picture_is_counted_and_left_out() {
    let mut picture = square(200);
    picture.faces[0].flags = FaceFlags::PICTURE.bits();
    let setup = Setup::new(
        vec![(BOULDER, picture), (SHEEP, square(100))],
        vec![
            placed([4 * ONE, 0, 4 * ONE], false),
            placed([4 * ONE, 0, 4 * ONE], true),
        ],
    );
    let (surface, drawn) = setup.draw(VIEW);
    assert_eq!(
        (drawn.models, drawn.left_out, drawn.polygons - drawn.shadows),
        (1, 1, 1)
    );
    assert_eq!(extent(&surface, 216), None);
    assert_eq!(pixel(&surface, MIDDLE.0, MIDDLE.1 - 4), 116);
}

/// Sprite type 50 has model 697, a picture of the shared set. On point (4, 4) its middle is
/// 12 rows below the point for the half map point along x and z and 20 above that for the
/// lift of its box: column 368 of row 267.
#[test]
fn a_terrain_sprite_stands_on_the_middle_of_its_point() {
    let mut setup = Setup::new(vec![], vec![]);
    setup.pages = [
        vec![10, 11],
        vec![20, 21],
        vec![30, 31],
        vec![40, 41],
        vec![50, 51],
    ];
    setup.sprites = vec![sprite(4, 4, 50)];
    let (surface, drawn) = setup.draw(VIEW);
    assert_eq!(
        (drawn.models, drawn.pictures, drawn.polygons - drawn.shadows),
        (0, 1, 0)
    );
    assert_eq!((drawn.refused, drawn.left_out), (0, 0));
    let [columns, rows] = extent(&surface, 51).expect("the picture is copied as it is");
    assert_eq!(columns, (MIDDLE.0 - 29, MIDDLE.0 + 28));
    assert_eq!(rows, (267 - 23, 267 + 22));
    assert_eq!(rows.1, MIDDLE.1 + 13, "one row below the middle of the square");
}

/// Sprite type 16 is a stone age picture and type 21 a medieval one, whatever the level's
/// era.
#[test]
fn a_picture_is_drawn_from_the_pages_of_its_own_set() {
    let mut setup = Setup::new(vec![], vec![]);
    setup.pages = [
        vec![10, 11],
        vec![20, 21],
        vec![30, 31],
        vec![40, 41],
        vec![50, 51],
    ];
    setup.sprites = vec![sprite(2, 2, 16), sprite(6, 6, 21), sprite(4, 4, 37)];
    let (surface, drawn) = setup.draw(VIEW);
    assert_eq!((drawn.pictures, drawn.refused), (3, 0));
    for page in [11, 21, 41] {
        assert!(extent(&surface, page).is_some(), "a page filled with {page}");
    }
    for page in [10, 20, 31, 40, 50, 51] {
        assert_eq!(extent(&surface, page), None, "a page filled with {page}");
    }

    setup.pages[4] = vec![50];
    setup.shared_pages = 0;
    setup.sprites.push(sprite(1, 1, 50));
    let (_, drawn) = setup.draw(VIEW);
    assert_eq!((drawn.pictures, drawn.shadows), (4, 4));
    assert_eq!(drawn.refused, 1 + drawn.shadows, "the shadow page is missing too");
    assert_eq!(drawn.refusal, Some(Error::Page { page: 22, count: 9 }));
}

#[test]
fn a_texel_of_0_shows_what_is_behind_the_picture() {
    let mut setup = Setup::new(vec![], vec![]);
    setup.pages = [vec![], vec![], vec![], vec![], vec![0, 0]];
    setup.sprites = vec![sprite(4, 4, 50)];
    let (surface, drawn) = setup.draw(VIEW);
    assert_eq!((drawn.pictures, drawn.refused), (1, 0));
    assert_eq!(pixel(&surface, MIDDLE.0, 267), GROUND);
}

/// The sprites on points (5, 5) and (3, 3) overlap the one on (4, 4), 24 rows below and
/// above it. The model stands on point (5, 5), nearer the viewer than the middle of point
/// (4, 4) and further than the middle of its own.
#[test]
fn pictures_and_polygons_are_drawn_in_one_order_of_depth() {
    let mut setup = Setup::new(
        vec![(BOULDER, square(200))],
        vec![placed([5 * ONE, 3 * ONE / 4, 5 * ONE], false)],
    );
    setup.pages = [vec![10, 11], vec![20, 21], vec![], vec![40, 41], vec![50, 51]];
    let near_to_far = vec![sprite(5, 5, 37), sprite(4, 4, 50), sprite(3, 3, 21)];
    let far_to_near: Vec<Vec<u8>> = near_to_far.iter().rev().cloned().collect();
    for sprites in [near_to_far, far_to_near] {
        setup.sprites = sprites;
        let (surface, drawn) = setup.draw(VIEW);
        assert_eq!(
            (drawn.models, drawn.pictures, drawn.polygons - drawn.shadows),
            (1, 3, 1)
        );
        assert_eq!(
            pixel(&surface, MIDDLE.0 + 20, 267 - 20),
            51,
            "the middle sprite over the far one"
        );
        assert_eq!(
            pixel(&surface, MIDDLE.0 + 20, 267 + 10),
            41,
            "the near sprite over the middle one"
        );
        let [_, square_rows] = extent(&surface, 216).expect("the model shows over the middle sprite");
        assert!(square_rows.0 > 267 - 23 && square_rows.0 < 267 + 22);
        assert_eq!(
            pixel(&surface, MIDDLE.0, 267 + 20),
            41,
            "the near sprite over the model"
        );
    }
}

/// A switch is a picture of `ListNumber::Under`, drawn before the sorted list whatever its
/// depth. The switch on point (4, 4) covers columns 339 to 396 of rows 253 to 298. The sprite
/// on point (2, 4) and the model at (3.5, 0, 3.5) are both further away and both reach over
/// it.
#[test]
fn a_switch_is_drawn_under_everything_of_list_three() {
    let mut setup = Setup::new(
        vec![(BOULDER, square(200))],
        vec![placed([7 * ONE / 2, 0, 7 * ONE / 2], false)],
    );
    setup.pages = [vec![10, 11], vec![], vec![], vec![], vec![50, 51]];
    setup.switches = vec![switch([4 * ONE, 0, 4 * ONE])];
    setup.sprites = vec![sprite(2, 4, 50)];
    let (surface, drawn) = setup.draw(VIEW);
    assert_eq!(
        (drawn.models, drawn.pictures, drawn.polygons - drawn.shadows),
        (1, 2, 1)
    );
    assert_eq!((drawn.refused, drawn.left_out), (0, 0));
    let [columns, rows] = extent(&surface, 11).expect("the switch is drawn");
    assert_eq!((columns.1, rows.1), (MIDDLE.0 + 28, MIDDLE.1 + 22));
    assert_eq!(pixel(&surface, MIDDLE.0, MIDDLE.1), 11);
    assert_eq!(pixel(&surface, 344, 260), 51, "the far sprite over the switch");
    assert_eq!(
        pixel(&surface, MIDDLE.0, 260),
        216,
        "the far model over the switch"
    );
}

#[test]
fn pictures_are_cut_to_the_picture() {
    let mut setup = Setup::new(vec![], vec![]);
    setup.pages = [vec![], vec![], vec![], vec![], vec![50, 51]];
    setup.sprites = vec![sprite(4, 4, 50)];
    let left = ScreenPoint {
        x: VIEW.x + 320,
        y: VIEW.y,
    };
    let [columns, _] = extent(&setup.draw(left).0, 51).unwrap();
    assert_eq!(columns, (48, 48 + 28));
    let right = ScreenPoint {
        x: VIEW.x - 319,
        y: VIEW.y,
    };
    let [columns, _] = extent(&setup.draw(right).0, 51).unwrap();
    assert_eq!(columns, (687 - 29, 687));
    let above = ScreenPoint {
        x: VIEW.x,
        y: VIEW.y + 231,
    };
    let [_, rows] = extent(&setup.draw(above).0, 51).unwrap();
    assert_eq!(rows, (36, 36 + 22));
    let gone = ScreenPoint {
        x: VIEW.x,
        y: VIEW.y + 300,
    };
    let (surface, drawn) = setup.draw(gone);
    assert_eq!(extent(&surface, 51), None);
    assert_eq!((drawn.pictures, drawn.out_of_view, drawn.refused), (0, 1, 0));
}

/// A pool of `liquid` at level 2 over the squares from point (2, 3) to point (5, 6): a ring
/// of edge points round four cells.
fn pool(liquid: Liquid) -> tt_formats::level::Pool {
    use tt_formats::level::{Bounds, GridPosition};
    let block = || (2..6_u16).flat_map(|x| (3..7_u16).map(move |y| GridPosition { x, y }));
    let inside = |point: &GridPosition| (3..5).contains(&point.x) && (4..6).contains(&point.y);
    tt_formats::level::Pool {
        link: -1,
        level: 2,
        beside: 0,
        bounds: Bounds {
            min_x: 2,
            max_x: 5,
            min_y: 3,
            max_y: 6,
        },
        liquid,
        edges: block().filter(|point| !inside(point)).collect(),
        cells: block().filter(inside).collect(),
    }
}

#[test]
fn a_liquid_is_drawn_over_the_ground_and_under_the_models() {
    let mut setup = Setup::new(
        vec![(BOULDER, square(200))],
        vec![placed([4 * ONE, 2 * 12_612, 5 * ONE], false)],
    );
    setup.pages[4] = vec![0; 16];
    setup.water = Water {
        piece_count: 9,
        systems: vec![vec![pool(Liquid::Water)]],
    };
    let (surface, drawn) = setup.draw(VIEW);
    assert_eq!(
        (drawn.liquids, drawn.models, drawn.polygons - drawn.shadows),
        (9, 1, 10)
    );
    assert_eq!((drawn.refused, drawn.left_out, drawn.filled), (0, 0, false));
    // Shade row 24 of the test array adds 24 to a texel.
    let [columns, rows] = extent(&surface, LIQUID + 24).expect("the liquid is drawn");
    // The four corner squares are triangles that leave the corner point out, so the liquid
    // reaches from point (2, 5), 72 columns left of point (4, 4), to point (5, 4), 24 right.
    assert_eq!(columns, (MIDDLE.0 - 72, MIDDLE.0 + 24 - 1));
    assert_eq!(rows, (MIDDLE.1 - 36, MIDDLE.1 + 12 - 1));
    assert_eq!(pixel(&surface, MIDDLE.0, MIDDLE.1 - 30), LIQUID + 24);
    assert!(
        extent(&surface, 216).is_some(),
        "the model is drawn over the liquid"
    );
    assert_eq!(pixel(&surface, MIDDLE.0 - 120, MIDDLE.1), GROUND);

    let away = ScreenPoint {
        x: VIEW.x + 900,
        y: VIEW.y,
    };
    assert_eq!(setup.draw(away).1.liquids, 0);
}

#[test]
fn a_shadow_lies_on_the_ground_under_a_model_and_on_list_three_over_a_liquid() {
    let mut setup = Setup::new(
        vec![(BOULDER, square(200))],
        vec![placed([4 * ONE, 0, 4 * ONE], false)],
    );
    setup.pages[4] = vec![0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 5];
    let (surface, drawn) = setup.draw(VIEW);
    assert_eq!((drawn.shadows, drawn.models, drawn.refused), (1, 1, 0));
    // The model's box is half a point a side, so the shadow is 0.7 of a point: a diamond 34
    // columns wide and 16 rows high about the place the view shows the point, under the
    // model's own diamond of 24.
    let [columns, rows] = extent(&surface, SHADOW).expect("the shadow is drawn");
    assert_eq!(columns, (MIDDLE.0 - 18, MIDDLE.0 + 15));
    assert_eq!(rows, (MIDDLE.1 - 12, MIDDLE.1 + 3));
    assert_eq!(
        pixel(&surface, MIDDLE.0, MIDDLE.1 - 4),
        216,
        "the model is over its shadow"
    );

    let away = ScreenPoint {
        x: VIEW.x - 345,
        y: VIEW.y,
    };
    assert_eq!(
        setup.draw(away).1.shadows,
        0,
        "its place is 665 columns into the view"
    );

    setup.records = vec![placed([4 * ONE, 2 * 12_612, 5 * ONE], false)];
    setup.water = Water {
        piece_count: 9,
        systems: vec![vec![pool(Liquid::Water)]],
    };
    let (surface, drawn) = setup.draw(VIEW);
    assert_eq!((drawn.shadows, drawn.liquids), (1, 9));
    assert!(
        extent(&surface, SHADOW).is_some(),
        "the shadow is drawn over the water"
    );
}

#[test]
fn a_model_in_a_liquid_that_is_not_acid_is_cut_at_the_liquids_level_and_casts_no_shadow() {
    let low = square(200);
    let mut high = square(100);
    for vertex in &mut high.vertices {
        vertex[1] = 128;
    }
    let both = TestModel {
        flag_mask: u16::MAX,
        vertices: [low.vertices, high.vertices].concat(),
        faces: vec![
            low.faces[0].clone(),
            TestFace {
                corners: vec![(4, 0, 0), (5, 0, 0), (6, 0, 0), (7, 0, 0)],
                ..high.faces[0].clone()
            },
        ],
    };
    let loose = Flags::GROUND_TESTED | Flags::HITS | Flags::MOVED_ON_CHANGE;
    let mut record = placed([4 * ONE, 0, 5 * ONE], false);
    record[..4].copy_from_slice(&loose.bits().to_le_bytes());
    let mut setup = Setup::new(vec![(BOULDER, both)], vec![record]);
    setup.pages[4] = vec![0; 16];
    setup.steps = 1;
    let in_pool = |setup: &mut Setup, liquid: Liquid| {
        setup.water = Water {
            piece_count: 9,
            systems: vec![vec![pool(liquid)]],
        };
        let (surface, drawn) = setup.draw(VIEW);
        assert_eq!((drawn.liquids, drawn.models, drawn.refused), (9, 1, 0));
        let faces = drawn.polygons - drawn.liquids - drawn.shadows;
        let seen = |colour: u8| extent(&surface, colour + 16).is_some();
        (faces, drawn.shadows, seen(200), seen(100))
    };
    assert_eq!(
        in_pool(&mut setup, Liquid::Water),
        (1, 0, false, true),
        "the square under the level of 2 is left out and the one half a point up is whole"
    );
    assert_eq!(in_pool(&mut setup, Liquid::Acid), (2, 1, true, true));
    setup.steps = 0;
    assert_eq!(
        in_pool(&mut setup, Liquid::Water),
        (2, 1, true, true),
        "before a step has put it in the liquid"
    );
}

#[test]
fn the_frame_reports_the_objects_it_put_on_the_lists_and_whether_they_reached_the_picture() {
    let setup = Setup::new(
        vec![(BOULDER, square(200))],
        vec![placed([4 * ONE, 0, 4 * ONE], false)],
    );
    let far = ScreenPoint {
        x: VIEW.x + 4_000,
        y: VIEW.y + 4_000,
    };
    let reports = setup.stage(|art, world, _| {
        let made = world.objects()[0].made();
        let mut frame = Frame::new(Order::Original);
        let mut report = |view| {
            frame.draw(&mut Surface::game(), art, world, view);
            frame.on_screen().to_vec()
        };
        (made, report(VIEW), report(far))
    });
    let (made, near, far) = reports;
    assert_eq!(near, [(made, true)]);
    assert_eq!(far, [], "out of view, the object is not given to it");
}

#[test]
fn an_object_whose_type_has_no_model_is_warned_of_once() {
    let setup = Setup {
        drawn_shared: Some(0),
        ..Setup::new(
            vec![(BOULDER, square(200))],
            vec![
                placed([4 * ONE, 0, 4 * ONE], false),
                placed([5 * ONE, 0, 4 * ONE], false),
            ],
        )
    };
    let ((_, drawn), logs) = tt_formats::testutil::logged(|| setup.draw(VIEW));
    assert_eq!(drawn.models, 0);
    let warnings: Vec<_> = logs
        .iter()
        .filter(|log| log.level == tracing::Level::WARN)
        .collect();
    assert_eq!(warnings.len(), 1, "{warnings:#?}");
    assert_eq!(
        warnings[0].field("message"),
        Some(format!("An unknown model ID: {BOULDER} was wanted but is not implemented").as_str())
    );
    assert_eq!(warnings[0].field("stage"), Some("drawing an object"));
}
