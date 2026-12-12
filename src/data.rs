//! The unpacked game a command reads from, and where it is looked for.

pub mod lookup;
#[cfg(test)]
mod tests;

use std::error::Error;
use std::fmt;
use std::path::{Path, PathBuf};

use tt_formats::kali::{Chunk, Pack};
use tt_formats::shade::{LIGHT_TABLES, LightTable, SHADE_TABLES, ShadeTable};

/// Where `opentank unpack` puts the pack, under the folder it writes to.
const PACK: &str = "data/tankdata.bin";

/// Where the unpack puts the WAV files the game streams.
const AUDIO: &str = "data/audio";

/// Where the unpack puts the movies.
const MOVIES: &str = "data/movies";

/// The original's settings file, at the top of the folder when the player has one there. The
/// unpack writes none.
const SETTINGS: &str = "tank.ini";

/// The engine's settings file, at the top of the folder.
const CONFIG: &str = "opentank.toml";

/// The quicksave, beside the engine's settings file.
const QUICKSAVE: &str = "quicksave.sav";

/// The folder `opentank unpack` writes to by default, and the first place an unpacked game
/// is looked for.
pub const DEFAULT_DATA: &str = "data";

/// The argument that names the folder of the unpacked game, or leaves it to be looked for.
#[derive(Debug, Default, PartialEq, Eq, clap::Args)]
pub struct DataArg {
    /// The folder `opentank unpack` wrote to. Without it the game is looked for in `data` in
    /// the working folder, then `data` beside the program, then the player's own data folder.
    #[arg(short, long, value_name = "FOLDER")]
    data: Option<PathBuf>,
}

impl DataArg {
    /// The argument as `--data folder` gives it.
    #[cfg(test)]
    pub fn named(folder: &str) -> Self {
        Self {
            data: Some(PathBuf::from(folder)),
        }
    }

    /// The folder named, whether or not it holds a game, or else the first of
    /// [`lookup::places_here`] that holds one. The log says which folder was found.
    ///
    /// # Errors
    ///
    /// [`NotFound`] with the folders looked in when none was named and none holds a game.
    pub fn locate(&self) -> Result<Data, NotFound> {
        if let Some(folder) = &self.data {
            return Ok(Data::at(folder));
        }
        let places = lookup::places_here();
        let found = lookup::first_game(&places).ok_or_else(|| NotFound {
            places: places.clone(),
        })?;
        tracing::info!(folder = %found.display(), "the unpacked game is found");
        Ok(Data::at(found))
    }
}

/// No folder was named and none of the places looked in holds an unpacked game.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NotFound {
    /// The folders looked in, in order.
    pub places: Vec<PathBuf>,
}

impl fmt::Display for NotFound {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("no unpacked game in ")?;
        for (index, place) in self.places.iter().enumerate() {
            let between = match index {
                0 => "",
                last if last + 1 == self.places.len() => " or ",
                _ => ", ",
            };
            write!(f, "{between}{}", place.display())?;
        }
        f.write_str("; unpack an image of the CD with `opentank unpack`, or name the folder with --data")
    }
}

impl Error for NotFound {}

/// The folder of an unpacked game.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Data {
    data: PathBuf,
}

impl Data {
    /// The unpacked game in `folder`.
    pub fn at(folder: &Path) -> Self {
        Self {
            data: folder.to_path_buf(),
        }
    }

    /// The bytes of the pack in the folder.
    ///
    /// # Errors
    ///
    /// When the file cannot be read.
    pub fn read_pack(&self) -> std::io::Result<Vec<u8>> {
        std::fs::read(self.data.join(PACK))
    }

    /// The text of the folder's `tank.ini`, with any byte that is no UTF-8 replaced.
    ///
    /// # Errors
    ///
    /// When the file cannot be read. A folder the unpack wrote has none.
    pub fn read_settings(&self) -> std::io::Result<String> {
        let bytes = std::fs::read(self.data.join(SETTINGS))?;
        Ok(String::from_utf8_lossy(&bytes).into_owned())
    }

    /// The text of the folder's `opentank.toml`.
    ///
    /// # Errors
    ///
    /// When the file cannot be read or is not UTF-8.
    pub fn read_config(&self) -> std::io::Result<String> {
        std::fs::read_to_string(self.data.join(CONFIG))
    }

    /// Writes `text` as the folder's `opentank.toml`.
    ///
    /// # Errors
    ///
    /// When the file cannot be written.
    pub fn write_config(&self, text: &str) -> std::io::Result<()> {
        std::fs::write(self.data.join(CONFIG), text)
    }

    /// The quicksave's file, beside `opentank.toml`.
    pub fn quicksave_path(&self) -> PathBuf {
        self.data.join(QUICKSAVE)
    }

    /// The folder itself.
    pub fn folder(&self) -> PathBuf {
        self.data.clone()
    }

    /// The folder of the movies.
    pub fn movie_folder(&self) -> PathBuf {
        self.data.join(MOVIES)
    }

    /// The folder of the movies as `opentank movies` transcodes them.
    pub fn transcode_folder(&self) -> PathBuf {
        self.data.join(tt_assets::ffmpeg::TRANSCODED)
    }

    /// The picture drawn round some movies, as the unpack writes it.
    pub fn frame_path(&self) -> PathBuf {
        self.data.join(tt_assets::FRAME_PATH)
    }

    /// The folder of the WAV files the game streams.
    pub fn audio_folder(&self) -> PathBuf {
        self.data.join(AUDIO)
    }
}

/// The seven shade tables of the pack.
///
/// # Errors
///
/// When a table is malformed or the pack does not hold seven.
pub fn shade_tables<'a>(pack: &Pack<'a>) -> Result<[ShadeTable<'a>; SHADE_TABLES], Box<dyn Error>> {
    let tables: Vec<ShadeTable<'a>> = pack.parse_items(Chunk::ShadeTables)?;
    Ok(tables
        .try_into()
        .map_err(|_| "the pack does not hold seven shade tables")?)
}

/// The four light tables of the pack.
///
/// # Errors
///
/// When a table is malformed or the pack does not hold four.
pub fn light_tables<'a>(pack: &Pack<'a>) -> Result<[LightTable<'a>; LIGHT_TABLES], Box<dyn Error>> {
    let tables: Vec<LightTable<'a>> = pack.parse_items(Chunk::LightTables)?;
    Ok(tables
        .try_into()
        .map_err(|_| "the pack does not hold four light tables")?)
}
