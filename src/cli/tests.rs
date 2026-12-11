use clap::error::ErrorKind;
use clap::{CommandFactory, Parser};

use super::{Cli, Command};
use crate::data::DataArg;
use crate::play::Launch;

fn parse(args: &[&str]) -> Result<Cli, clap::Error> {
    Cli::try_parse_from(std::iter::once("opentank").chain(args.iter().copied()))
}

#[test]
fn bare_starts_the_game_from_a_folder_looked_for() {
    let cli = parse(&[]).unwrap();
    assert!(cli.command.is_none());
    assert_eq!(cli.launch, Launch::default());
}

#[test]
fn window_starts_the_game_in_a_window() {
    let cli = parse(&["--window"]).unwrap();
    assert!(cli.command.is_none());
    assert_eq!(
        cli.launch,
        Launch {
            data: DataArg::default(),
            window: true,
            cheats: false,
        }
    );
}

#[test]
fn cheats_starts_the_game_with_cheat_mode_on() {
    let cli = parse(&["--cheats"]).unwrap();
    assert!(cli.command.is_none());
    assert_eq!(
        cli.launch,
        Launch {
            cheats: true,
            ..Launch::default()
        }
    );
}

#[test]
fn data_names_the_folder_played_from() {
    let cli = parse(&["--data", "elsewhere"]).unwrap();
    assert!(cli.command.is_none());
    assert_eq!(
        cli.launch,
        Launch {
            data: DataArg::named("elsewhere"),
            window: false,
            cheats: false,
        }
    );
}

#[test]
fn unpack_takes_the_image() {
    let cli = parse(&["unpack", "TANKTICS.mds"]).unwrap();
    assert!(matches!(cli.command, Some(Command::Unpack(_))));
}

#[test]
fn movies_runs_on_its_own() {
    let cli = parse(&["movies"]).unwrap();
    assert!(matches!(cli.command, Some(Command::Movies(_))));
}

#[test]
fn version_prints_the_version() {
    let error = parse(&["--version"]).unwrap_err();
    assert_eq!(error.kind(), ErrorKind::DisplayVersion);
    assert_eq!(
        error.to_string(),
        format!("opentank {}\n", tt_formats::envelope::ENGINE)
    );
}

#[test]
fn launch_options_do_not_mix_with_a_command() {
    let error = parse(&["--window", "unpack", "TANKTICS.mds"]).unwrap_err();
    assert_eq!(error.kind(), ErrorKind::ArgumentConflict);
}

#[test]
fn development_options_need_play() {
    for args in [&["3"][..], &["--steps", "100"], &["--tough"]] {
        assert!(parse(args).is_err(), "{args:?}");
    }
}

#[test]
fn command_is_consistent() {
    Cli::command().debug_assert();
}

#[cfg(not(feature = "dev"))]
#[test]
fn without_dev_the_help_lists_only_what_a_player_needs() {
    let help = Cli::command().render_long_help().to_string();
    for shown in [
        "unpack",
        "movies",
        "--window",
        "--cheats",
        "--data <FOLDER>",
        "--version",
    ] {
        assert!(help.contains(shown), "{shown} missing from:\n{help}");
    }
    for left_out in ["\n  model", "\n  play", "--steps", "--view", "--tough"] {
        assert!(!help.contains(left_out), "{left_out} shown in:\n{help}");
    }
}

#[cfg(not(feature = "dev"))]
#[test]
fn without_dev_play_and_model_do_not_exist() {
    for args in [&["play"][..], &["model", "modern", "2"]] {
        assert!(parse(args).is_err(), "{args:?}");
    }
}

#[cfg(feature = "dev")]
#[test]
fn with_dev_the_help_lists_play_and_model() {
    let help = Cli::command().render_long_help().to_string();
    for shown in ["\n  model", "\n  play"] {
        assert!(help.contains(shown), "{shown} missing from:\n{help}");
    }
}

#[cfg(feature = "dev")]
#[test]
fn play_takes_the_development_options() {
    let cli = parse(&[
        "play", "3", "--steps", "100", "--view", "-8,16", "--tough", "--window", "--data", "x",
    ])
    .unwrap();
    assert!(matches!(cli.command, Some(Command::Play(_))));
}

#[cfg(feature = "dev")]
#[test]
fn model_takes_a_set_and_a_number() {
    let cli = parse(&["model", "modern", "2", "--turn", "-1024"]).unwrap();
    assert!(matches!(cli.command, Some(Command::Model(_))));
}
