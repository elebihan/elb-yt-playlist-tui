//
// This file is part of elb-yt-playlists-tui
//
// SPDX-FileCopyrightText: Copyright © 2026 Eric Le Bihan
//
// SPDX-License-Identifier: MIT
//

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use directories::BaseDirs;
use serde::Deserialize;
use thiserror::Error;

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Config {
    pub player: PlayerConfig,
    pub browser: BrowserConfig,
    pub thumbnail: ThumbnailConfig,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ThumbnailProtocol {
    #[default]
    Halfblocks,
    Auto,
    Kitty,
    Sixel,
    Iterm2,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ThumbnailConfig {
    pub protocol: ThumbnailProtocol,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayerConfig {
    pub command: String,
    pub args: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BrowserConfig {
    pub command: String,
}

#[derive(Debug, Error)]
pub enum Error {
    #[error("failed to read config {path}: {source}")]
    Read {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("failed to parse config {path}: {source}")]
    Parse {
        path: PathBuf,
        #[source]
        source: toml::de::Error,
    },
}

impl Default for PlayerConfig {
    fn default() -> Self {
        Self {
            command: "mpv".to_owned(),
            args: Vec::new(),
        }
    }
}

impl Default for BrowserConfig {
    fn default() -> Self {
        Self {
            command: "xdg-open".to_owned(),
        }
    }
}

#[derive(Debug, Deserialize, Default)]
struct FileConfig {
    #[serde(default)]
    player: PlayerSection,
    #[serde(default)]
    browser: BrowserSection,
    #[serde(default)]
    thumbnail: ThumbnailSection,
}

#[derive(Debug, Deserialize)]
struct PlayerSection {
    #[serde(default = "default_player_command")]
    command: String,
    #[serde(default)]
    args: Vec<String>,
}

impl Default for PlayerSection {
    fn default() -> Self {
        Self {
            command: default_player_command(),
            args: Vec::new(),
        }
    }
}

#[derive(Debug, Deserialize)]
struct BrowserSection {
    #[serde(default = "default_browser_command")]
    command: String,
}

#[derive(Debug, Deserialize, Default)]
struct ThumbnailSection {
    #[serde(default)]
    protocol: ThumbnailProtocol,
}

impl Default for BrowserSection {
    fn default() -> Self {
        Self {
            command: default_browser_command(),
        }
    }
}

fn default_player_command() -> String {
    "mpv".to_owned()
}

fn default_browser_command() -> String {
    "xdg-open".to_owned()
}

impl Config {
    /// Load configuration from an explicit path, or from the user config file when it exists.
    pub fn load(explicit: Option<&Path>) -> Result<Self, Error> {
        let has_explicit = explicit.is_some();
        let path = explicit.map(Path::to_path_buf).or_else(default_config_path);
        let Some(path) = path else {
            return Ok(Self::default());
        };
        if !has_explicit && !path.exists() {
            return Ok(Self::default());
        }
        let contents = fs::read_to_string(&path).map_err(|source| Error::Read {
            path: path.clone(),
            source,
        })?;
        toml::from_str(&contents)
            .map(Self::from_file)
            .map_err(|source| Error::Parse { path, source })
    }

    fn from_file(file: FileConfig) -> Self {
        Self {
            player: PlayerConfig {
                command: file.player.command,
                args: file.player.args,
            },
            browser: BrowserConfig {
                command: file.browser.command,
            },
            thumbnail: ThumbnailConfig {
                protocol: file.thumbnail.protocol,
            },
        }
    }
}

fn default_config_path() -> Option<PathBuf> {
    BaseDirs::new().map(|dirs| {
        dirs.config_dir()
            .join("elb-yt-playlist-tui")
            .join("config.toml")
    })
}

#[cfg(test)]
mod tests {
    use super::{Config, FileConfig, ThumbnailProtocol};

    fn parse(contents: &str) -> Config {
        let file: FileConfig = toml::from_str(contents).expect("config should parse");
        Config::from_file(file)
    }

    #[test]
    fn defaults_when_empty() {
        let config = parse("");
        assert_eq!(config.player.command, "mpv");
        assert_eq!(config.player.args.len(), 0);
        assert_eq!(config.browser.command, "xdg-open");
        assert_eq!(config.thumbnail.protocol, ThumbnailProtocol::Halfblocks);
    }

    #[test]
    fn parses_player_and_open_sections() {
        let config = parse(
            r#"
            [player]
            command = "mpv"
            args = ["--fs", "--really-quiet"]

            [browser]
            command = "firefox"

            [thumbnail]
            protocol = "auto"
            "#,
        );
        assert_eq!(config.player.command, "mpv");
        assert_eq!(config.player.args, vec!["--fs", "--really-quiet"]);
        assert_eq!(config.browser.command, "firefox");
        assert_eq!(config.thumbnail.protocol, ThumbnailProtocol::Auto);
    }
}
