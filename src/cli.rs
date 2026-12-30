//
// This file is part of elb-yt-playlists-tui
//
// SPDX-FileCopyrightText: Copyright © 2026 Eric Le Bihan
//
// SPDX-License-Identifier: MIT
//

use std::io::{self, IsTerminal, Read};
use std::path::PathBuf;

use anyhow::{Context, Result};
use clap::Parser;
use thiserror::Error;

/// CLI-layer problems mapped to dedicated exit codes.
#[derive(Debug, Error)]
pub enum Error {
    /// Input file or playlist JSON problem (exit code 3).
    #[error("{0}")]
    Input(String),
    /// Command-line usage problem not caught by clap (exit code 2).
    #[error("{0}")]
    Usage(String),
}

/// Search a Watch Later playlist exported from yt-dlp and play results with mpv.
#[derive(Debug, Parser)]
#[command(name = "elb-yt-playlist-tui", version, about)]
pub struct Cli {
    /// yt-dlp playlist JSON file to import (reads stdin when omitted)
    #[arg(short, long, value_name = "PATH")]
    pub import: Option<PathBuf>,

    /// Configuration file (default: user config path)
    #[arg(short, long, value_name = "PATH")]
    pub config: Option<PathBuf>,
}

impl Cli {
    /// Read the playlist JSON from `--import`, or from stdin when omitted.
    pub fn input(&self) -> Result<String> {
        if let Some(path) = &self.import {
            return std::fs::read_to_string(path)
                .with_context(|| format!("failed to read playlist file {}", path.display()))
                .map_err(|err| -> anyhow::Error { Error::Input(format!("{err:#}")).into() });
        }
        if io::stdin().is_terminal() {
            return Err(Error::Usage(
                "provide --import <path> or pipe a yt-dlp playlist JSON on stdin".to_owned(),
            )
            .into());
        }
        let mut input = String::new();
        io::stdin()
            .read_to_string(&mut input)
            .context("failed to read stdin")?;
        Ok(input)
    }
}

pub fn build_cli() -> Cli {
    Cli::parse()
}
