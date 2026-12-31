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

/// Search a playlist fetched with yt-dlp or exported as JSON and play results with mpv.
#[derive(Debug, Parser)]
#[command(name = "elb-yt-playlist-tui", version, about)]
pub struct Cli {
    /// Playlist URL to fetch live with yt-dlp
    #[arg(value_name = "URL", conflicts_with = "import")]
    pub url: Option<String>,

    /// yt-dlp playlist JSON file to import (reads stdin when omitted)
    #[arg(short, long, value_name = "PATH")]
    pub import: Option<PathBuf>,

    /// Browser to read cookies from for yt-dlp (e.g. firefox)
    #[arg(long, value_name = "BROWSER")]
    pub cookies_from_browser: Option<String>,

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
                "provide a playlist URL, --import <path>, or pipe yt-dlp playlist JSON on stdin"
                    .to_owned(),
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

#[cfg(test)]
mod tests {
    use clap::Parser;

    use super::Cli;

    #[test]
    fn parses_playlist_url_and_browser_cookies() {
        let cli = Cli::try_parse_from([
            "elb-yt-playlist-tui",
            "--cookies-from-browser",
            "firefox",
            "https://www.youtube.com/playlist?list=WL",
        ])
        .expect("CLI should accept URL and cookie option");
        assert_eq!(
            cli.url.as_deref(),
            Some("https://www.youtube.com/playlist?list=WL")
        );
        assert_eq!(cli.import, None);
        assert_eq!(cli.cookies_from_browser.as_deref(), Some("firefox"));
    }

    #[test]
    fn parses_browser_cookies_without_url_for_picker() {
        let cli = Cli::try_parse_from(["elb-yt-playlist-tui", "--cookies-from-browser", "firefox"])
            .expect("CLI should accept cookie option without URL");
        assert_eq!(cli.url, None);
        assert_eq!(cli.cookies_from_browser.as_deref(), Some("firefox"));
    }

    #[test]
    fn rejects_url_with_import_flag() {
        let result = Cli::try_parse_from([
            "elb-yt-playlist-tui",
            "--import",
            "wl.json",
            "https://www.youtube.com/playlist?list=WL",
        ]);
        assert!(result.is_err());
    }
}
