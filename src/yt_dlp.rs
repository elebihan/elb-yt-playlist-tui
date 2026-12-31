//
// This file is part of elb-yt-playlists-tui
//
// SPDX-FileCopyrightText: Copyright © 2026 Eric Le Bihan
//
// SPDX-License-Identifier: MIT
//

use std::io;
use std::process::{Command, ExitStatus};
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;

use thiserror::Error;

use crate::config::YtDlpConfig;
use crate::import;
use crate::models::Playlist;
use crate::sources::PlaylistSource;

const AUTH_HINT: &str = "hint: this playlist requires YouTube authentication; \
     pass --cookies-from-browser firefox (or set [yt_dlp] cookies_from_browser in config)";

#[derive(Debug, Error)]
pub enum Error {
    #[error("failed to start {command} (is it installed?): {source}")]
    Start {
        command: String,
        #[source]
        source: io::Error,
    },
    #[error("{command} failed ({status}): {message}")]
    Failed {
        command: String,
        status: ExitStatus,
        message: String,
    },
}

pub struct Loaded {
    pub source: PlaylistSource,
    pub result: Result<Playlist, String>,
}

pub struct Loader {
    request_tx: Sender<PlaylistSource>,
    response_rx: Receiver<Loaded>,
}

impl Loader {
    pub fn new(config: YtDlpConfig, cookies_from_browser: Option<String>) -> io::Result<Self> {
        let (request_tx, request_rx) = mpsc::channel::<PlaylistSource>();
        let (response_tx, response_rx) = mpsc::channel::<Loaded>();
        thread::Builder::new()
            .name("playlist-loader".to_owned())
            .spawn(move || {
                worker(
                    &config,
                    cookies_from_browser.as_deref(),
                    &request_rx,
                    &response_tx,
                );
            })?;
        Ok(Self {
            request_tx,
            response_rx,
        })
    }

    pub fn load(&self, source: PlaylistSource) -> bool {
        self.request_tx.send(source).is_ok()
    }

    pub fn poll(&self) -> Option<Loaded> {
        self.response_rx.try_recv().ok()
    }
}

fn worker(
    config: &YtDlpConfig,
    cookies_from_browser: Option<&str>,
    requests: &Receiver<PlaylistSource>,
    responses: &Sender<Loaded>,
) {
    while let Ok(mut source) = requests.recv() {
        while let Ok(newer) = requests.try_recv() {
            source = newer;
        }
        let result = fetch_json(config, source.url, cookies_from_browser)
            .map_err(|err| err.to_string())
            .and_then(|json| {
                import::parse_yt_dlp_playlist(&json)
                    .map_err(|err| format!("invalid playlist JSON: {err}"))
            });
        if responses.send(Loaded { source, result }).is_err() {
            break;
        }
    }
}

pub fn build_command(
    config: &YtDlpConfig,
    url: &str,
    cookies_from_browser: Option<&str>,
) -> Command {
    let mut command = Command::new(&config.command);
    command.args(["--ignore-config", "--flat-playlist", "-J"]);
    if let Some(browser) = cookies_from_browser.filter(|browser| !browser.is_empty()) {
        command.args(["--cookies-from-browser", browser]);
    }
    command.args(&config.args);
    command.arg(url);
    command
}

/// Fetch playlist JSON using the configured yt-dlp command.
pub fn fetch_json(
    config: &YtDlpConfig,
    url: &str,
    cookies_from_browser: Option<&str>,
) -> Result<String, Error> {
    let output = build_command(config, url, cookies_from_browser)
        .output()
        .map_err(|source| Error::Start {
            command: config.command.clone(),
            source,
        })?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let message = stderr.trim();
        let mut message = if message.is_empty() {
            "no error output".to_owned()
        } else {
            message.to_owned()
        };
        if needs_auth_hint(config, url, cookies_from_browser) {
            message.push_str("\n\n");
            message.push_str(AUTH_HINT);
        }
        return Err(Error::Failed {
            command: config.command.clone(),
            status: output.status,
            message,
        });
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

fn needs_auth_hint(config: &YtDlpConfig, url: &str, cookies_from_browser: Option<&str>) -> bool {
    let trimmed = url.trim_end_matches('/');
    let requires_auth = url
        .split(['?', '&', '#'])
        .any(|part| part == "list=WL" || part == "list=LL")
        || trimmed.ends_with(":ytwatchlater")
        || trimmed.ends_with(":ytfav")
        || trimmed.ends_with(":ytfavorites")
        || trimmed.ends_with(":ytfavourites")
        || trimmed.contains("/feed/history")
        || trimmed.ends_with(":ythistory")
        || trimmed.ends_with(":ythis");
    let has_cookies = cookies_from_browser.is_some_and(|browser| !browser.is_empty())
        || config.args.iter().any(|arg| {
            arg == "--cookies"
                || arg == "--cookies-from-browser"
                || arg.starts_with("--cookies=")
                || arg.starts_with("--cookies-from-browser=")
        });
    requires_auth && !has_cookies
}

#[cfg(test)]
mod tests {
    use super::{build_command, needs_auth_hint};
    use crate::config::YtDlpConfig;

    fn args(command: &std::process::Command) -> Vec<String> {
        command
            .get_args()
            .map(|arg| arg.to_string_lossy().into_owned())
            .collect()
    }

    #[test]
    fn builds_yt_dlp_command_with_flat_playlist_and_json_flags() {
        let config = YtDlpConfig {
            command: "yt-dlp".to_owned(),
            args: vec!["--no-warnings".to_owned()],
            cookies_from_browser: None,
        };
        let command = build_command(&config, "https://example.test/playlist", None);
        assert_eq!(command.get_program(), "yt-dlp");
        assert_eq!(
            args(&command),
            vec![
                "--ignore-config".to_owned(),
                "--flat-playlist".to_owned(),
                "-J".to_owned(),
                "--no-warnings".to_owned(),
                "https://example.test/playlist".to_owned(),
            ]
        );
    }

    #[test]
    fn identifies_authenticated_sources_without_cookies() {
        let config = YtDlpConfig::default();
        let watch_later = "https://www.youtube.com/playlist?list=WL";
        let history = "https://www.youtube.com/feed/history";
        let liked = "https://www.youtube.com/playlist?list=LL";
        assert!(needs_auth_hint(&config, watch_later, None));
        assert!(needs_auth_hint(&config, history, None));
        assert!(needs_auth_hint(&config, liked, None));
        assert!(!needs_auth_hint(&config, watch_later, Some("firefox")));
        assert!(!needs_auth_hint(
            &config,
            "https://www.youtube.com/playlist?list=PL123",
            None
        ));

        let cookie_config = YtDlpConfig {
            args: vec!["--cookies-from-browser".to_owned(), "firefox".to_owned()],
            ..config
        };
        assert!(!needs_auth_hint(&cookie_config, history, None));
    }

    #[test]
    fn adds_cookies_from_browser_before_extra_args() {
        let config = YtDlpConfig {
            command: "yt-dlp".to_owned(),
            args: vec!["--no-warnings".to_owned()],
            cookies_from_browser: None,
        };
        let command = build_command(
            &config,
            "https://www.youtube.com/playlist?list=WL",
            Some("firefox"),
        );
        assert_eq!(
            args(&command),
            vec![
                "--ignore-config".to_owned(),
                "--flat-playlist".to_owned(),
                "-J".to_owned(),
                "--cookies-from-browser".to_owned(),
                "firefox".to_owned(),
                "--no-warnings".to_owned(),
                "https://www.youtube.com/playlist?list=WL".to_owned(),
            ]
        );
    }
}
