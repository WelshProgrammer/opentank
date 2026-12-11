//! The command line: `opentank` on its own starts the game, and each command does one job
//! around it.

use clap::{Parser, Subcommand};

#[cfg(feature = "dev")]
use crate::model;
use crate::{movies, play, unpack};

/// What `opentank` was asked to do.
#[derive(Debug, Parser)]
#[command(
    name = "opentank",
    version = tt_formats::envelope::ENGINE,
    about = "A modern engine for Tanktics, written in Rust. On its own it starts the game.",
    args_conflicts_with_subcommands = true
)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Option<Command>,
    #[command(flatten)]
    pub launch: play::Launch,
}

/// A command run in place of the game.
#[derive(Debug, Subcommand)]
pub enum Command {
    /// Unpack the game's files and its CD audio from an image of the retail CD.
    Unpack(unpack::Args),
    /// Transcode the unpacked game's movies with ffmpeg, so the game can play them.
    Movies(movies::Args),
    /// Draw one of the game's 3D models to a PNG file, from the unpacked files.
    #[cfg(feature = "dev")]
    Model(model::Args),
    /// Start the game with a level at once, a limit on the steps, the view's start or a tough
    /// game.
    #[cfg(feature = "dev")]
    Play(play::dev::Args),
}

#[cfg(test)]
mod tests;
