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
mod search;
mod terminal;
mod thumbnail;
mod ui;
mod yt_dlp;

use std::process::ExitCode;
use std::time::Duration;

use anyhow::{Context, Result};
use ratatui::crossterm::event::{self, Event, KeyEventKind};

use app::{Action, App};
use config::Config;
use thumbnail::Thumbnails;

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
    let input = if let Some(url) = cli.url.as_deref() {
        let cookies = cli
            .cookies_from_browser
            .as_deref()
            .or(config.yt_dlp.cookies_from_browser.as_deref());
        yt_dlp::fetch_json(&config.yt_dlp, url, cookies)
            .context("failed to fetch playlist with yt-dlp")?
    } else {
        cli.input()?
    };
    let playlist = import::parse_yt_dlp_playlist(&input)
        .map_err(|err| -> anyhow::Error { cli::Error::Input(err.to_string()).into() })?;

    let mut app = App::new(playlist);
    let mut terminal = terminal::init().context("failed to initialize terminal")?;
    let result = event_loop(&mut terminal, &mut app, &config);
    let restore_result = terminal::restore().context("failed to restore terminal");
    result.and(restore_result)
}

fn event_loop(terminal: &mut terminal::Tui, app: &mut App, config: &Config) -> Result<()> {
    let picker = thumbnail::picker(config.thumbnail.protocol);
    let mut thumbnails = Thumbnails::new(thumbnail::default_cache_dir(), picker)
        .context("failed to start thumbnail loader")?;

    let mut dirty = true;
    loop {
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
        }
    }
}
