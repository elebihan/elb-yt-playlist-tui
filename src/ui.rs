//
// This file is part of elb-yt-playlists-tui
//
// SPDX-FileCopyrightText: Copyright © 2026 Eric Le Bihan
//
// SPDX-License-Identifier: MIT
//

use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Clear, List, ListItem, Paragraph, Wrap};
use ratatui::Frame;

use crate::app::{App, Focus};
use crate::models::Video;

pub fn draw(frame: &mut Frame, app: &mut App) {
    let area = frame.area();
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3),
            Constraint::Min(1),
            Constraint::Length(1),
        ])
        .split(area);

    let Some(&search_area) = chunks.first() else {
        return;
    };
    let Some(&results_area) = chunks.get(1) else {
        return;
    };
    let Some(&status_area) = chunks.get(2) else {
        return;
    };

    draw_search(frame, app, search_area);
    draw_results(frame, app, results_area);
    draw_status(frame, app, status_area);

    if app.show_help() {
        draw_help(frame, area);
    }
}

fn draw_search(frame: &mut Frame, app: &App, area: Rect) {
    let focused = app.focus() == Focus::Search && !app.show_help();
    let border_style = if focused {
        Style::default().fg(Color::Cyan)
    } else {
        Style::default().fg(Color::DarkGray)
    };
    let title = if focused {
        " Search (typing) "
    } else {
        " Search "
    };
    let block = Block::default()
        .borders(Borders::ALL)
        .title(title)
        .border_style(border_style);

    let query = if app.query().is_empty() && !focused {
        Span::styled("Press / to search", Style::default().fg(Color::DarkGray))
    } else {
        Span::raw(app.query())
    };
    let paragraph = Paragraph::new(Line::from(vec![Span::raw("> "), query])).block(block);
    frame.render_widget(paragraph, area);
}

fn draw_results(frame: &mut Frame, app: &mut App, area: Rect) {
    let title = format!(
        " {} ({} videos) ",
        app.playlist().title,
        app.playlist().videos.len()
    );
    let block = Block::default().borders(Borders::ALL).title(title);

    if app.results().is_empty() {
        let empty = Paragraph::new("No matching videos")
            .style(Style::default().fg(Color::DarkGray))
            .block(block);
        frame.render_widget(empty, area);
        return;
    }

    let items: Vec<ListItem> = {
        let videos = &app.playlist().videos;
        app.results()
            .iter()
            .filter_map(|&index| videos.get(index))
            .map(result_item)
            .collect()
    };

    let list = List::new(items)
        .block(block)
        .highlight_symbol("> ")
        .highlight_style(
            Style::default()
                .add_modifier(Modifier::BOLD)
                .bg(Color::DarkGray),
        );
    frame.render_stateful_widget(list, area, app.list_state_mut());
}

fn result_item(video: &Video) -> ListItem<'static> {
    let title_style = if video.available {
        Style::default()
    } else {
        Style::default().fg(Color::DarkGray)
    };
    let mut title = String::new();
    if !video.available {
        title.push_str("[unavailable] ");
    }
    if video.title.is_empty() {
        title.push_str("(untitled)");
    } else {
        title.push_str(&video.title);
    }

    let mut details = Vec::new();
    if !video.channel.is_empty() {
        details.push(video.channel.clone());
    }
    details.push(video.duration_label());

    ListItem::new(vec![
        Line::from(Span::styled(title, title_style)),
        Line::from(Span::styled(
            details.join(" · "),
            Style::default().fg(Color::DarkGray),
        )),
    ])
}

fn draw_status(frame: &mut Frame, app: &App, area: Rect) {
    let hint = match app.focus() {
        Focus::Search => "Enter play · Esc clear/results · Tab results · ? help · Ctrl+C quit",
        Focus::Results => "j/k move · Enter play · o browser · c copy · / search · ? help · q quit",
    };
    let counts = format!(
        "{} videos · {} shown",
        app.playlist().videos.len(),
        app.results().len()
    );

    let line = if let Some(status) = app.status() {
        Line::from(vec![
            Span::styled(status.to_owned(), Style::default().fg(Color::Yellow)),
            Span::raw("  "),
            Span::styled(hint, Style::default().fg(Color::DarkGray)),
        ])
    } else {
        Line::from(vec![
            Span::raw(counts),
            Span::raw(" · "),
            Span::styled(hint, Style::default().fg(Color::DarkGray)),
        ])
    };
    frame.render_widget(Paragraph::new(line), area);
}

fn draw_help(frame: &mut Frame, area: Rect) {
    let vertical = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Percentage(15),
            Constraint::Percentage(70),
            Constraint::Percentage(15),
        ])
        .split(area);
    let Some(&middle) = vertical.get(1) else {
        return;
    };
    let horizontal = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Percentage(15),
            Constraint::Percentage(70),
            Constraint::Percentage(15),
        ])
        .split(middle);
    let Some(&popup_area) = horizontal.get(1) else {
        return;
    };

    frame.render_widget(Clear, popup_area);
    let lines = vec![
        Line::from("Search mode"),
        Line::from("  type / Backspace   edit query (live filter)"),
        Line::from("  Up / Down          move selection"),
        Line::from("  Enter              play selected video in mpv"),
        Line::from("  Esc                clear query, then move to results"),
        Line::from("  Tab                move focus to results"),
        Line::from(""),
        Line::from("Results mode"),
        Line::from("  j / k, g / G       move selection"),
        Line::from("  Enter              play in mpv"),
        Line::from("  o                  open in browser"),
        Line::from("  c                  copy video URL (OSC 52)"),
        Line::from("  / or i             focus search"),
        Line::from("  r                  sync (not available in offline-only build)"),
        Line::from("  ?                  toggle this help"),
        Line::from("  q / Ctrl+C         quit"),
        Line::from(""),
        Line::from("Ctrl+C quits from any mode."),
    ];
    let help = Paragraph::new(lines)
        .block(
            Block::default()
                .borders(Borders::ALL)
                .title(" Help (Esc or ? to close) "),
        )
        .wrap(Wrap { trim: true });
    frame.render_widget(help, popup_area);
}
