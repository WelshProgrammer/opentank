//! opentank: a modern engine for Tanktics, written in Rust.

#![forbid(unsafe_code)]

mod cli;
mod data;
mod icon;
mod logging;
#[cfg(feature = "dev")]
mod model;
mod movies;
mod play;
#[cfg(feature = "dev")]
mod png;
#[cfg(test)]
#[path = "../build/resource.rs"]
mod resource;
mod setup;
mod unpack;

use std::process::ExitCode;

use clap::Parser;

use cli::{Cli, Command};

fn main() -> ExitCode {
    logging::init(tt_platform::console::free_own());
    let cli = Cli::parse();
    let result: Result<(), Box<dyn std::error::Error>> = match cli.command {
        None => play::run(&cli.launch),
        Some(Command::Unpack(args)) => unpack::run(&args),
        Some(Command::Movies(args)) => movies::run(&args),
        #[cfg(feature = "dev")]
        Some(Command::Model(args)) => model::run(&args),
        #[cfg(feature = "dev")]
        Some(Command::Play(args)) => play::dev::run(&args),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            tracing::error!("{error}");
            ExitCode::FAILURE
        }
    }
}
