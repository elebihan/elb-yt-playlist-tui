//
// This file is part of elb-yt-playlists-tui
//
// SPDX-FileCopyrightText: Copyright © 2026 Eric Le Bihan
//
// SPDX-License-Identifier: MIT
//

use std::io::{self, Write};
use std::process::{Command, ExitStatus};

use base64::Engine as _;
use thiserror::Error;

use crate::config::{BrowserConfig, PlayerConfig};

#[derive(Debug, Error)]
pub enum Error {
    #[error("failed to start {command} (is it installed?): {source}")]
    Start {
        command: String,
        #[source]
        source: io::Error,
    },
    #[error("{command} exited with {status}")]
    Failed { command: String, status: ExitStatus },
    #[error("failed to write clipboard sequence: {0}")]
    Clipboard(#[from] io::Error),
}

pub fn build_player_command(player: &PlayerConfig, url: &str) -> Command {
    let mut command = Command::new(&player.command);
    command.args(&player.args);
    command.arg(url);
    command
}

/// Play a video in the configured player, attached to the current terminal.
pub fn play(player: &PlayerConfig, url: &str) -> Result<(), Error> {
    let status = build_player_command(player, url)
        .status()
        .map_err(|source| Error::Start {
            command: player.command.clone(),
            source,
        })?;
    if !status.success() {
        return Err(Error::Failed {
            command: player.command.clone(),
            status,
        });
    }
    Ok(())
}

/// Open a URL in the configured browser command without waiting for it.
pub fn open_browser(config: &BrowserConfig, url: &str) -> Result<(), Error> {
    Command::new(&config.command)
        .arg(url)
        .spawn()
        .map_err(|source| Error::Start {
            command: config.command.clone(),
            source,
        })?;
    Ok(())
}

/// Copy text to the clipboard using the OSC 52 terminal escape sequence.
pub fn copy_osc52(text: &str) -> Result<(), Error> {
    let sequence = osc52_sequence(text);
    let mut stdout = io::stdout().lock();
    stdout.write_all(sequence.as_bytes())?;
    stdout.flush()?;
    Ok(())
}

fn osc52_sequence(text: &str) -> String {
    let encoded = base64::engine::general_purpose::STANDARD.encode(text);
    format!("\x1b]52;c;{encoded}\x1b\\")
}

#[cfg(test)]
mod tests {
    use super::{build_player_command, osc52_sequence};
    use crate::config::PlayerConfig;

    #[test]
    fn player_command_appends_url_after_configured_args() {
        let player = PlayerConfig {
            command: "mpv".to_owned(),
            args: vec!["--fs".to_owned(), "--really-quiet".to_owned()],
        };
        let command = build_player_command(&player, "https://example.test/v");
        assert_eq!(command.get_program(), "mpv");
        let args: Vec<String> = command
            .get_args()
            .map(|arg| arg.to_string_lossy().into_owned())
            .collect();
        assert_eq!(
            args,
            vec![
                "--fs".to_owned(),
                "--really-quiet".to_owned(),
                "https://example.test/v".to_owned(),
            ]
        );
    }

    #[test]
    fn osc52_sequence_wraps_base64_payload() {
        assert_eq!(
            osc52_sequence("https://example.test"),
            "\x1b]52;c;aHR0cHM6Ly9leGFtcGxlLnRlc3Q=\x1b\\"
        );
    }
}
