//! Draws whole frames of levels of a player's own image of the retail CD: the ground, the
//! liquids, the models of the objects and the flat pictures of the scenery. The tests are
//! ignored unless asked for, and take the image from `OPENTANK_IMAGE`, the path of an `.mds`
//! descriptor or a `.cue` sheet:
//!
//! ```sh
//! OPENTANK_IMAGE=/path/to/TANKTICS.mds cargo test -p tt-render -- --ignored
//! ```
//!
//! Only counts and hashes of what was drawn are asserted; no game data lives here.

use sha2::{Digest as _, Sha256};
use tt_disc::testutil::real;
use tt_formats::Fixed;
use tt_formats::era::EraSet;
use tt_formats::frames::FrameTable;
use tt_formats::hash::hex;
use tt_formats::kali::{Chunk, Pack};
use tt_formats::level::Level;
use tt_formats::liquid::Liquid;
use tt_formats::markers::MarkerTable;
use tt_formats::objects::{Part, TypeNumber};
use tt_formats::shade::{LIGHT_TABLES, LightTable, SHADE_TABLES, ShadeTable};
use tt_formats::tiles::TileArt;
use tt_map::{Map, ScreenPoint};
use tt_models::{ShadeArray, Surface};
use tt_random::Random;
use tt_render::{
    Art, Drawn, Frame, LiquidPage, Order, Shading, Shapes, TexturePages, map_pixel, picture, sets_in_use,
};
use tt_world::chrome::Chromed;
use tt_world::{LevelTables, Object, Setting, Tables, World};

/// The view that shows the middle of a map of 127 points a side.
const MIDDLE: ScreenPoint = ScreenPoint { x: 2_704, y: 1_365 };

/// The view of the first level with its crane in the middle.
const CRANE: ScreenPoint = ScreenPoint { x: 2_704, y: 2_418 };

/// One picture: the level in pack order, the view position, how many models and how many
/// polygons, pieces of liquid and shadows among them, the frame draws, and the SHA-256 of the
/// 640 by 480 picture on a surface cleared to 0.
///
/// The hashes are this crate's own, of the world as its loader leaves it and the models and
/// pictures as the level's set-up leaves them. No frame of the original's with models in it
/// has been captured yet; one that is replaces a hash here.
const PICTURES: [(usize, ScreenPoint, usize, usize, &str); 4] = [
    (
        0,
        MIDDLE,
        8,
        433,
        "b1e38a6a7054b403ae906e8ee949284799cbc136213da795ecc6773a2ae90fae",
    ),
    (
        0,
        CRANE,
        16,
        593,
        "68cb2cd60aeef2e6d4156903f483f3f20ccc01fcc9db6ad000efe96fbb3b8f26",
    ),
    (
        13,
        MIDDLE,
        14,
        394,
        "64d3932ed13814410b3976d9431c62c3a92b25581044b0bb21989cd096d4e4f1",
    ),
    (
        23,
        MIDDLE,
        22,
        361,
        "30885b27835f0be8c3f40a2390841b1e514ea3ef464e4c7d2606ad86187dc042",
    ),
];

/// The SHA-256 of the picture of the first level's crane, the second of [`PICTURES`], in the
/// depth order. The hash is this crate's own.
const CRANE_IN_DEPTH: &str = "a2251256648076524461ebb530e41f01abb294d843189d8f93ffb74a52381bdf";

/// A picture with a model standing in a liquid in the middle of it: the level in pack order,
/// how many steps its world has taken, how many models and polygons the frame draws, and the
/// SHA-256 of the picture. The hash is this crate's own.
const IN_A_LIQUID: (usize, usize, usize, usize, &str) = (
    0,
    300,
    2,
    151,
    "d8738aec4765606247b26f96403d325a701318533b4b6105cd1474af023348c9",
);

/// How many objects of the 40 levels have a model that is no flat picture. A frame puts
/// each on a list or passes it over as out of view.
const MODELS: usize = 4_522;

/// How many flat pictures a frame puts on a list or drops as out of view, over the 40
/// levels: one for each of the 15,374 terrain sprites, the 308 switches and the 146 things
/// of `Array::Pickups`.
const PICTURES_ON_LISTS: usize = 15_828;

/// How many of those models and pictures the view at the middle of each level puts on a
/// list.
const IN_VIEW: usize = 832;

/// What frames are drawn from, parsed once.
struct Disc {
    pack: Pack<'static>,
    levels: Vec<Level<'static>>,
    frames: FrameTable,
    markers: MarkerTable,
    tables: LevelTables,
}

impl Disc {
    fn read() -> Self {
        let pack = real::pack();
        Self {
            levels: real::levels(),
            frames: pack.read().expect("the frames parse"),
            markers: pack.read().expect("the markers parse"),
            tables: LevelTables::read(&pack).expect("the tables parse"),
            pack,
        }
    }

    /// Draws level `level` as its loader leaves it at each of `views` in the original's
    /// order, and gives what each frame drew with the hash of its picture.
    fn draw(&self, level: usize, views: &[ScreenPoint]) -> Vec<(Drawn, String)> {
        self.draw_after(level, 0, |_| views.to_vec())
    }

    /// Draws level `level` after `steps` steps of its world in the original's order, as
    /// [`Disc::draw_in`] does.
    fn draw_after(
        &self,
        level: usize,
        steps: usize,
        views: impl Fn(&World) -> Vec<ScreenPoint>,
    ) -> Vec<(Drawn, String)> {
        self.draw_in(Order::Original, level, steps, views)
    }

    /// Draws level `level` after `steps` steps of its world at each of the views `views`
    /// makes of that world in `order`, and gives what each frame drew with the hash of its
    /// picture. Each step is followed by the drawing's pass over the instances for the first
    /// view.
    fn draw_in(
        &self,
        order: Order,
        level: usize,
        steps: usize,
        views: impl Fn(&World) -> Vec<ScreenPoint>,
    ) -> Vec<(Drawn, String)> {
        let level = &self.levels[level];
        let mut models = self.tables.models.clone();
        let mut pictures = self.tables.pictures.clone();
        tt_world::faces::set_up(&mut models, &mut pictures);
        let chrome = Chromed::set_up(&mut models, &level.players);
        let tables = Tables {
            models: &models,
            pictures: &pictures,
            ..self.tables.tables()
        };
        let map = Map::load(&level.terrain, &mut Random::new(Random::LEVEL_SEED)).expect("a map");
        let mut world = World::new(
            map,
            &level.water,
            &level.objects,
            &level.players,
            &tables,
            Setting::Tough,
        )
        .expect("the objects");
        world.open_ground(self.tables.wheels.records(), self.tables.engines.records());
        for _ in 0..steps {
            world.step(&tables);
            if let Some(view) = views(&world).first() {
                world.drawing_pass(&tables, &picture::map_view(*view, false));
            }
        }
        let views = views(&world);
        let art: TileArt<'_> = self.pack.read().expect("the tile art");
        let liquids = LiquidPage::read(&self.pack, level.header.era, &level.header.liquids_in_use())
            .expect("the liquid textures");
        let pages = TexturePages::read(&self.pack, level.header.model_era)
            .expect("the texture pages")
            .with_liquids(liquids.page());
        let shades: Vec<ShadeTable<'_>> = self.pack.parse_items(Chunk::ShadeTables).expect("shade tables");
        let shades: [ShadeTable<'_>; SHADE_TABLES] = shades.try_into().expect("seven shade tables");
        let lights: Vec<LightTable<'_>> = self.pack.parse_items(Chunk::LightTables).expect("light tables");
        let lights: [LightTable<'_>; LIGHT_TABLES] = lights.try_into().expect("four light tables");
        let art = Art::new(
            art.era(level.header.era),
            Shapes {
                models: &models,
                pictures: &pictures,
                frames: &self.frames,
                markers: &self.markers,
                chrome: &chrome,
            },
            &pages,
            &liquids,
            &self.tables.trig,
            Shading {
                shades: ShadeArray::new(shades),
                lights,
            },
        );
        let mut frame = Frame::new(order);
        let mut surface = Surface::game();
        let mut pixels = Vec::new();
        views
            .iter()
            .map(|view| {
                surface.clear(0);
                let drawn = frame.draw(&mut surface, &art, &world, *view);
                picture::copy(&surface, &mut pixels);
                (drawn, hex(&Sha256::digest(&pixels)))
            })
            .collect()
    }
}

#[test]
#[ignore = "needs OPENTANK_IMAGE"]
fn frames_with_models_keep_their_pictures() {
    let disc = Disc::read();
    for (level, view, models, polygons, picture) in PICTURES {
        let [(drawn, hash)] = &disc.draw(level, &[view])[..] else {
            panic!("one view gives one frame");
        };
        assert_eq!(
            (drawn.models, drawn.polygons, hash.as_str()),
            (models, polygons, picture),
            "level {level} at {view:?}"
        );
    }
}

#[test]
#[ignore = "needs OPENTANK_IMAGE"]
fn the_crane_frame_changes_with_the_depth_order_and_draws_the_same_polygons() {
    let disc = Disc::read();
    let drawn = |order| {
        let [(drawn, hash)] = &disc.draw_in(order, 0, 0, |_| vec![CRANE])[..] else {
            panic!("one view gives one frame");
        };
        (drawn.models, drawn.polygons, drawn.refused, hash.clone())
    };
    let (_, _, models, polygons, original) = PICTURES[1];
    assert_eq!(drawn(Order::Original), (models, polygons, 0, original.to_owned()));
    assert_eq!(
        drawn(Order::Depth),
        (models, polygons, 0, CRANE_IN_DEPTH.to_owned())
    );
}

#[test]
#[ignore = "needs OPENTANK_IMAGE"]
fn every_level_looks_at_every_model_and_picture_it_has_and_refuses_none() {
    let disc = Disc::read();
    let mut instances = 0;
    let mut in_view = 0;
    for level in 0..disc.levels.len() {
        let frames = disc.draw(level, &[MIDDLE, CRANE]);
        for (drawn, _) in &frames {
            assert_eq!(
                (drawn.left_out, drawn.refused, drawn.refusal, drawn.filled),
                (0, 0, None, false),
                "level {level}"
            );
        }
        let looked_at = |drawn: &Drawn| drawn.models + drawn.pictures + drawn.out_of_view;
        assert_eq!(looked_at(&frames[0].0), looked_at(&frames[1].0), "level {level}");
        assert!(
            frames.iter().all(|(drawn, _)| drawn.shadows <= 96),
            "level {level}"
        );
        instances += looked_at(&frames[0].0);
        in_view += frames[0].0.models + frames[0].0.pictures;
    }
    assert_eq!(instances, MODELS + PICTURES_ON_LISTS);
    assert_eq!(in_view, IN_VIEW);
}

#[test]
#[ignore = "needs OPENTANK_IMAGE"]
fn no_level_makes_an_object_or_lists_a_part_whose_model_is_in_a_set_it_does_not_load() {
    let disc = Disc::read();
    for (number, level) in disc.levels.iter().enumerate() {
        let in_use = sets_in_use(level.header.model_era);
        let loaded = |set: EraSet| in_use[set.index()];
        disc.draw_after(number, 0, |world| {
            for object in world.objects() {
                let set = object.model().and_then(TypeNumber::model_set);
                assert!(set.is_none_or(loaded), "level {number}: {:?}", object.model());
            }
            Vec::new()
        });
        for machine in level.objects.part_o_matics() {
            for entry in machine.list().iter().filter(|entry| entry.class == 0) {
                let part = Part::new(entry.kind, entry.number).ok();
                let set = part.and_then(Part::type_number).and_then(TypeNumber::model_set);
                assert!(set.is_none_or(loaded), "level {number}: entry {entry:?}");
            }
        }
    }
}

#[test]
#[ignore = "needs OPENTANK_IMAGE"]
fn the_stone_age_flamethrowers_model_reaches_across_in_x_and_z() {
    let disc = Disc::read();
    let model = TypeNumber::new(37).and_then(|number| disc.tables.models.model(number));
    let bounds = tt_world::Bounds::of(model.expect("the flamethrower's model"));
    let [x, _, z] = bounds.highest.map(|part| part.0);
    assert!(x > 0 && z > 0, "{x}, {z}: its flames never divide by 0");
}

/// The first object in a liquid that has a model and stands over a map point of a liquid
/// other than acid, which is where the frame cuts a model at the liquid's level.
fn first_in_a_liquid(world: &World) -> Option<&Object> {
    world.objects().iter().find(|object| {
        let [x, _, z] = object.matrix().translation();
        let point = |value: i32| u8::try_from(value / Fixed::ONE.0).ok();
        let wet = point(x).zip(point(z)).and_then(|(x, z)| world.liquids().at(x, z));
        let cut = wet.is_some_and(|wet| wet.liquid != Liquid::Acid);
        !object.is_gone() && object.soak().in_liquid && object.model().is_some() && cut
    })
}

#[test]
#[ignore = "needs OPENTANK_IMAGE"]
fn a_frame_cuts_the_models_that_stand_in_a_liquid() {
    let disc = Disc::read();
    let (level, steps, models, polygons, picture) = IN_A_LIQUID;
    let frames = disc.draw_after(level, steps, |world| {
        let side = world.map().height();
        let on = |standing: &Object| {
            let pixel = map_pixel(standing.matrix().translation().map(Fixed), side);
            ScreenPoint {
                x: pixel.x - 320,
                y: pixel.y - 240,
            }
        };
        vec![first_in_a_liquid(world).map_or(MIDDLE, on)]
    });
    assert!(frames.len() == 1 && steps > 0);
    let [(drawn, hash)] = &frames[..] else {
        panic!("one view gives one frame");
    };
    assert_eq!((drawn.left_out, drawn.refused, drawn.refusal), (0, 0, None));
    assert_eq!(
        (drawn.models, drawn.polygons, hash.as_str()),
        (models, polygons, picture)
    );
}
