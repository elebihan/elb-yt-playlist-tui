//
// This file is part of elb-yt-playlists-tui
//
// SPDX-FileCopyrightText: Copyright © 2026 Eric Le Bihan
//
// SPDX-License-Identifier: MIT
//

mod app;
mod cli;
mod config;
mod import;
mod models;
mod player;
mod playlist_cache;
mod search;
mod sources;
mod terminal;
mod thumbnail;
mod ui;
mod yt_dlp;

use std::collections::HashMap;
use std::io::IsTerminal;
use std::process::ExitCode;
use std::time::Duration;

use anyhow::{Context, Result};
use ratatui::crossterm::event::{self, Event, KeyEventKind};

use app::{Action, App};
use config::Config;
use models::{video_count_label, Playlist};
use sources::PlaylistSource;
use thumbnail::Thumbnails;

struct PendingLoad {
    source: PlaylistSource,
    sync: bool,
}

fn main() -> ExitCode {
    let cli = cli::build_cli();
    match run(&cli) {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            let code = match err.downcast_ref::<cli::Error>() {
                Some(cli::Error::Usage(_)) => 2,
                Some(cli::Error::Input(_)) => 3,
                None => 1,
            };
            eprintln!("error: {err:#}");
            ExitCode::from(code)
        }
    }
}

fn run(cli: &cli::Cli) -> Result<()> {
    let config = Config::load(cli.config.as_deref())?;
    let cookies_from_browser = cli
        .cookies_from_browser
        .clone()
        .or_else(|| config.yt_dlp.cookies_from_browser.clone());
    let playlist = if let Some(url) = cli.url.as_deref() {
        let input = yt_dlp::fetch_json(&config.yt_dlp, url, cookies_from_browser.as_deref())
            .context("failed to fetch playlist with yt-dlp")?;
        Some(
            import::parse_yt_dlp_playlist(&input)
                .map_err(|err| -> anyhow::Error { cli::Error::Input(err.to_string()).into() })?,
        )
    } else if cli.import.is_some() || !std::io::stdin().is_terminal() {
        let input = cli.input()?;
        Some(
            import::parse_yt_dlp_playlist(&input)
                .map_err(|err| -> anyhow::Error { cli::Error::Input(err.to_string()).into() })?,
        )
    } else {
        None
    };

    let mut app = if let Some(playlist) = playlist {
        App::new(playlist)
    } else {
        let mut app = App::empty();
        app.open_playlist_picker();
        app
    };
    let mut terminal = terminal::init().context("failed to initialize terminal")?;
    let result = event_loop(&mut terminal, &mut app, &config, cookies_from_browser);
    let restore_result = terminal::restore().context("failed to restore terminal");
    result.and(restore_result)
}

fn event_loop(
    terminal: &mut terminal::Tui,
    app: &mut App,
    config: &Config,
    cookies_from_browser: Option<String>,
) -> Result<()> {
    let picker = thumbnail::picker(config.thumbnail.protocol);
    let mut thumbnails = Thumbnails::new(thumbnail::default_cache_dir(), picker)
        .context("failed to start thumbnail loader")?;
    let loader = yt_dlp::Loader::new(
        config.yt_dlp.clone(),
        cookies_from_browser,
        playlist_cache::default_cache_dir(),
    )
    .context("failed to start playlist loader")?;
    let mut pending: Option<PendingLoad> = None;
    let mut current_source: Option<PlaylistSource> = None;
    let mut memory_cache: HashMap<String, Playlist> = HashMap::new();

    let mut dirty = true;
    loop {
        while let Some(loaded) = loader.poll() {
            let Some(pending_load) = pending.as_ref() else {
                continue;
            };
            if pending_load.source != loaded.source {
                continue;
            }
            let sync = pending_load.sync;
            pending = None;
            apply_loaded(app, &mut memory_cache, &mut current_source, loaded, sync);
            dirty = true;
        }
        if thumbnails.show(app.selected_video()) {
            dirty = true;
        }
        if thumbnails.poll() {
            dirty = true;
        }
        if dirty {
            terminal
                .draw(|frame| ui::draw(frame, app, &mut thumbnails))
                .context("failed to draw UI")?;
            dirty = false;
        }

        let action = if event::poll(Duration::from_millis(200)).context("failed to poll events")? {
            match event::read().context("failed to read terminal event")? {
                Event::Key(key) if key.kind == KeyEventKind::Press => {
                    dirty = true;
                    app.handle_key(key)
                }
                Event::Resize(..) => {
                    dirty = true;
                    Action::None
                }
                _ => Action::None,
            }
        } else {
            Action::None
        };

        match action {
            Action::None => {}
            Action::Quit => return Ok(()),
            Action::Play(url) => {
                terminal::suspend().context("failed to suspend terminal")?;
                let outcome = player::play(&config.player, &url);
                terminal::resume().context("failed to resume terminal")?;
                terminal.clear().context("failed to clear terminal")?;
                if let Err(err) = outcome {
                    app.set_status(format!("mpv failed: {err}"));
                }
                dirty = true;
            }
            Action::OpenUrl(url) => {
                match player::open_browser(&config.browser, &url) {
                    Ok(()) => app.set_status("Opened in browser"),
                    Err(err) => app.set_status(format!("open failed: {err}")),
                }
                dirty = true;
            }
            Action::CopyUrl(url) => {
                match player::copy_osc52(&url) {
                    Ok(()) => app.set_status("Copied URL (OSC 52)"),
                    Err(err) => app.set_status(format!("copy failed: {err}")),
                }
                dirty = true;
            }
            Action::LoadPlaylist(source) => {
                load_picker_source(
                    app,
                    &loader,
                    &memory_cache,
                    &mut current_source,
                    &mut pending,
                    source,
                );
                dirty = true;
            }
            Action::Sync => {
                sync_current_source(app, &loader, &mut pending, current_source);
                dirty = true;
            }
        }
    }
}

fn load_picker_source(
    app: &mut App,
    loader: &yt_dlp::Loader,
    memory_cache: &HashMap<String, Playlist>,
    current_source: &mut Option<PlaylistSource>,
    pending: &mut Option<PendingLoad>,
    source: PlaylistSource,
) {
    if let Some(playlist) = memory_cache.get(source.url).cloned() {
        let count = playlist.videos.len();
        *pending = None;
        *current_source = Some(source);
        app.set_playlist(playlist);
        app.set_status(format!(
            "Loaded {} ({}, cached)",
            source.name,
            video_count_label(count)
        ));
    } else if loader.load(source) {
        *pending = Some(PendingLoad {
            source,
            sync: false,
        });
        app.set_status(format!("Loading {}...", source.name));
    } else {
        app.set_status(format!("Failed to start loading {}", source.name));
    }
}

fn sync_current_source(
    app: &mut App,
    loader: &yt_dlp::Loader,
    pending: &mut Option<PendingLoad>,
    current_source: Option<PlaylistSource>,
) {
    if let Some(source) = current_source {
        if loader.sync(source) {
            *pending = Some(PendingLoad { source, sync: true });
            app.set_status(format!("Syncing {}...", source.name));
        } else {
            app.set_status(format!("Failed to start syncing {}", source.name));
        }
    } else {
        app.set_status("Sync is only available for picker sources".to_owned());
    }
}

fn apply_loaded(
    app: &mut App,
    memory_cache: &mut HashMap<String, Playlist>,
    current_source: &mut Option<PlaylistSource>,
    loaded: yt_dlp::Loaded,
    sync: bool,
) {
    match loaded.result {
        Ok(playlist) => {
            let count = playlist.videos.len();
            memory_cache.insert(loaded.source.url.to_owned(), playlist.clone());
            *current_source = Some(loaded.source);
            let count_label = video_count_label(count);
            if sync {
                app.sync_playlist(playlist);
                app.set_status(format!("Synced {} ({count_label})", loaded.source.name));
            } else {
                app.set_playlist(playlist);
                let suffix = if loaded.cached { ", cached" } else { "" };
                app.set_status(format!(
                    "Loaded {} ({count_label}{suffix})",
                    loaded.source.name
                ));
            }
        }
        Err(err) => {
            let verb = if sync {
                "Sync failed for"
            } else {
                "Failed to load"
            };
            app.set_status(format!(
                "{verb} {}: {}",
                loaded.source.name,
                single_line(&err)
            ));
        }
    }
}

fn single_line(message: &str) -> String {
    message.split_whitespace().collect::<Vec<_>>().join(" ")
}
