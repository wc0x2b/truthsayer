//! Check the numbers in Markdown docs against the data files they come from.

mod config;
mod number;
mod quote;
mod run;
mod snapshot;
mod source;
mod template;
mod value;

use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Parser, Subcommand};

use crate::config::Config;
use crate::run::{Mode, run};

/// Check the numbers in your Markdown docs against the data files they come from.
#[derive(Parser)]
#[command(version)]
struct Cli {
    /// The configuration file, which lists the docs and the source folders.
    #[arg(long, global = true, default_value = "truthsayer.toml")]
    config: PathBuf,
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Report each number that differs from its source, and do not change the docs.
    Check,
    /// Replace each number in the docs that differs from its source.
    Update,
}

fn main() -> ExitCode {
    /// The exit code for a run that could not check the docs.
    const CANNOT_RUN: u8 = 2;

    let cli = Cli::parse();
    let mode = match cli.command {
        Command::Check => Mode::Check,
        Command::Update => Mode::Update,
    };
    match Config::read(&cli.config).and_then(|config| run(&config, mode)) {
        Ok(report) => {
            print!("{report}");
            if report.problems.is_empty() { ExitCode::SUCCESS } else { ExitCode::FAILURE }
        }
        Err(error) => {
            eprintln!("truthsayer: {error}");
            ExitCode::from(CANNOT_RUN)
        }
    }
}
