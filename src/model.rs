//! `opentank model`: one of the game's 3D models, drawn to a PNG file.

use std::error::Error;
use std::path::PathBuf;

use tt_formats::Parse;
use tt_formats::era::{Era, EraSet};
use tt_formats::kali::{Chunk, Pack};
use tt_formats::model::ModelSet;
use tt_formats::texture::TexturePage;
use tt_formats::tiles::TileArt;
use tt_formats::trig::TrigTable;
use tt_models::{
    Eye, Light, ListNumber, Painter, Placement, PolygonList, Scene, ShadeArray, Surface, Turn, TurnOrder,
    view,
};

use crate::data::{self, DataArg};

/// The file written when none is named.
const DEFAULT_OUTPUT: &str = "model.png";

/// The ambient level at which a face turned full on to the light is drawn in its own colours.
const DEFAULT_AMBIENT: u8 = 17;

/// An eighth of a turn, which shows two sides of a model.
const DEFAULT_TURN: i16 = 512;

/// One of the five sets the models come in.
#[derive(Debug, Clone, Copy, clap::ValueEnum)]
enum Set {
    StoneAge,
    Medieval,
    Modern,
    Future,
    Shared,
}

impl From<Set> for EraSet {
    fn from(set: Set) -> Self {
        match set {
            Set::StoneAge => Self::StoneAge,
            Set::Medieval => Self::Medieval,
            Set::Modern => Self::Modern,
            Set::Future => Self::Future,
            Set::Shared => Self::Shared,
        }
    }
}

/// `opentank model`'s arguments.
#[derive(Debug, clap::Args)]
pub struct Args {
    /// The set the model is in.
    set: Set,
    /// The model's number within its set, from 0.
    model: usize,
    #[command(flatten)]
    data: DataArg,
    /// The PNG file to write.
    #[arg(short, long, default_value = DEFAULT_OUTPUT)]
    output: PathBuf,
    /// How far the model is turned about its upright axis, 4096 to the full turn.
    #[arg(short, long, default_value_t = DEFAULT_TURN, allow_negative_numbers = true)]
    turn: i16,
    /// The level of a face the light does not reach.
    #[arg(short, long, default_value_t = DEFAULT_AMBIENT)]
    ambient: u8,
}

/// Runs `opentank model`: draws the model in the middle of a surface the size of the game's, as
/// the game's own view shows it, and writes the surface in the game palette.
///
/// # Errors
///
/// When no unpacked game is found, the pack cannot be read, the set has no such model, a
/// polygon needs a part of the original's drawing that is not built yet, or the file cannot
/// be written.
pub fn run(args: &Args) -> Result<(), Box<dyn Error>> {
    let bytes = args.data.locate()?.read_pack()?;
    let pack = Pack::parse(&bytes)?;
    let set = EraSet::from(args.set);
    let models: ModelSet = pack.parse_item(Chunk::Models, ModelSet::item(set))?;
    let model = models.models().get(args.model).ok_or_else(|| {
        format!(
            "the set has {} models, numbered from 0; there is no model {}",
            models.models().len(),
            args.model
        )
    })?;
    let pages = (0..TexturePage::count(set))
        .filter_map(|page| TexturePage::item(set, page))
        .map(|item| pack.parse_item(Chunk::Textures, item))
        .collect::<Result<Vec<TexturePage<'_>>, _>>()?;
    let tables = data::shade_tables(&pack)?;
    let lights = data::light_tables(&pack)?;
    let trig: TrigTable = pack.read()?;
    let art: TileArt<'_> = pack.read()?;

    let scene = Scene {
        view: view(Eye::default()),
        light: Light::GAME,
        ambient: 0,
    };
    let turn = Turn {
        order: TurnOrder::Zyx,
        x: 0,
        y: args.turn,
        z: 0,
    };
    let placement = Placement {
        ambient: args.ambient,
        ..Placement::new(turn.matrix(&trig))
    };
    let mut list = PolygonList::new(ListNumber::Sorted);
    list.add(&scene, &placement, model)?;
    list.sort();
    let mut surface = Surface::game();
    Painter::new(ShadeArray::new(tables), lights, &pages).draw_list(&mut surface, &list)?;

    let palette = art.era(Era::StoneAge).palette().to_display();
    let file = crate::png::indexed(surface.width(), &palette, surface.pixels())?;
    std::fs::write(&args.output, file)?;
    tracing::info!(
        polygons = list.polygons().len(),
        output = %args.output.display(),
        "the model is drawn"
    );
    Ok(())
}
