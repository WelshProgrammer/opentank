//! `opentank play`, built with the `dev` feature: the game with a level started at once, a
//! limit on the steps run, the view's start and a tough game.

use std::error::Error;

use tt_map::ScreenPoint;
use tt_world::Setting;

use super::{Launch, front, start};

/// `opentank play`'s arguments: those of the bare `opentank` and the development options.
#[derive(Debug, clap::Args)]
pub struct Args {
    /// The level's place in the pack, from 0 to 39, which starts at once. When left out the
    /// game starts in the front end.
    level: Option<u8>,
    #[command(flatten)]
    launch: Launch,
    /// Quit after this many steps of the game.
    #[arg(long)]
    steps: Option<u64>,
    /// Where the view starts: the pixel of the map's plane in the picture's top left corner.
    /// When left out, the view has the crane's flyer in its middle, or the middle of the map
    /// in a level with no crane.
    #[arg(long, value_name = "X,Y", value_parser = map_pixel, allow_hyphen_values = true)]
    view: Option<ScreenPoint>,
    /// Play LEVEL as a tough game, in which no part starts at half strength. Without it the
    /// level is a standard game, as a new game is.
    #[arg(long, requires = "level")]
    tough: bool,
}

/// A pixel of the map's plane from two whole numbers with a comma between them.
fn map_pixel(text: &str) -> Result<ScreenPoint, String> {
    let (x, y) = text
        .split_once(',')
        .ok_or("two numbers with a comma between them")?;
    let number = |text: &str| {
        text.trim()
            .parse::<i16>()
            .map_err(|error| format!("{text:?}: {error}"))
    };
    Ok(ScreenPoint {
        x: number(x)?,
        y: number(y)?,
    })
}

/// Runs `opentank play`: opens a window and plays level LEVEL when one is given, and the
/// front end otherwise, from which levels are chosen.
///
/// # Errors
///
/// When no unpacked game is found, the pack cannot be read, the window cannot be opened or
/// shown, or a level does not load.
pub fn run(args: &Args) -> Result<(), Box<dyn Error>> {
    let data = args.launch.data.locate()?;
    start(&data, &args.launch, |session| match args.level {
        Some(level) => {
            session.carried.setting = Setting::of_tough(args.tough);
            session.play_level(level, args.steps, args.view)?;
            Ok(())
        }
        None => front::run(session, args.steps),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_map_pixel_is_two_whole_numbers_with_a_comma_between_them() {
        assert_eq!(map_pixel("2704,1365"), Ok(ScreenPoint { x: 2_704, y: 1_365 }));
        assert_eq!(map_pixel(" -128 , 42"), Ok(ScreenPoint { x: -128, y: 42 }));
        assert_eq!(
            map_pixel("2704").unwrap_err(),
            "two numbers with a comma between them"
        );
        assert!(map_pixel("1,2,3").unwrap_err().starts_with("\"2,3\": "));
        assert!(map_pixel("40000,0").unwrap_err().starts_with("\"40000\": "));
    }
}
