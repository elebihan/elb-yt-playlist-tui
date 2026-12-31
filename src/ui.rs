//
// This file is part of elb-yt-playlists-tui
//
// SPDX-FileCopyrightText: Copyright © 2026 Eric Le Bihan
//
// SPDX-License-Identifier: MIT
//

use std::borrow::Cow;

use ratatui::layout::{Constraint, Direction, Layout, Rect, Size};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Clear, List, ListItem, ListState, Paragraph, Wrap};
use ratatui::Frame;
use ratatui_image::{Resize, StatefulImage};

use crate::app::{App, Focus};
use crate::models::{video_count_label, Video};
use crate::sources;
use crate::thumbnail::{State as ThumbnailState, Thumbnails};

pub fn draw(frame: &mut Frame, app: &mut App, thumbnails: &mut Thumbnails) {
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
    draw_results(frame, app, thumbnails, results_area);
    draw_status(frame, app, status_area);

    if app.show_help() {
        draw_help(frame, area);
    }
    if app.playlist_picker_open() {
        draw_playlist_picker(frame, app);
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

fn draw_results(frame: &mut Frame, app: &mut App, thumbnails: &mut Thumbnails, area: Rect) {
    let (list_area, bottom_area) = split_results_area(area);
    draw_results_list(frame, app, list_area);
    if let Some(bottom_area) = bottom_area {
        draw_bottom(frame, app, thumbnails, bottom_area);
    }
}

fn draw_bottom(frame: &mut Frame, app: &App, thumbnails: &mut Thumbnails, area: Rect) {
    let chunks = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(55), Constraint::Percentage(45)])
        .split(area);
    if let (Some(&info_area), Some(&preview_area)) = (chunks.first(), chunks.get(1)) {
        draw_video_info(frame, app, info_area);
        draw_preview(frame, thumbnails, preview_area);
    }
}

fn draw_video_info(frame: &mut Frame, app: &App, area: Rect) {
    let block = Block::default().borders(Borders::ALL).title(" Info ");
    let Some(video) = app.selected_video() else {
        let paragraph = Paragraph::new("No video selected")
            .style(Style::default().fg(Color::DarkGray))
            .block(block);
        frame.render_widget(paragraph, area);
        return;
    };

    let title_style = if video.available {
        Style::default().add_modifier(Modifier::BOLD)
    } else {
        Style::default().fg(Color::DarkGray)
    };
    let mut details = Vec::with_capacity(3);
    if !video.channel.is_empty() {
        details.push(Span::raw(video.channel.as_str()));
        details.push(Span::raw(" · "));
    }
    details.push(Span::raw(video.duration_label()));

    let lines = vec![
        Line::from(Span::styled(display_title(video), title_style)),
        Line::from(details),
        Line::from(Span::styled(
            video.url(),
            Style::default().fg(Color::DarkGray),
        )),
    ];
    let paragraph = Paragraph::new(lines).block(block).wrap(Wrap { trim: true });
    frame.render_widget(paragraph, area);
}

fn split_results_area(area: Rect) -> (Rect, Option<Rect>) {
    const MIN_LIST_HEIGHT: u16 = 6;
    const MIN_PREVIEW_HEIGHT: u16 = 6;
    const MAX_PREVIEW_HEIGHT: u16 = 16;

    let max_preview = area.height.saturating_sub(MIN_LIST_HEIGHT);
    if max_preview < MIN_PREVIEW_HEIGHT {
        return (area, None);
    }
    let preview_height = (area.height / 2)
        .clamp(MIN_PREVIEW_HEIGHT, MAX_PREVIEW_HEIGHT)
        .min(max_preview);
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Min(MIN_LIST_HEIGHT),
            Constraint::Length(preview_height),
        ])
        .split(area);
    match (chunks.first(), chunks.get(1)) {
        (Some(&list_area), Some(&preview_area)) => (list_area, Some(preview_area)),
        _ => (area, None),
    }
}

fn draw_results_list(frame: &mut Frame, app: &mut App, area: Rect) {
    if !app.has_playlist() {
        let block = Block::default().borders(Borders::ALL).title(" Playlists ");
        let message = match app.focus() {
            Focus::Search => "No playlist loaded. Press Esc, then p to open the playlist picker.",
            Focus::Results => "No playlist loaded. Press p to open the playlist picker.",
        };
        let paragraph = Paragraph::new(message)
            .style(Style::default().fg(Color::DarkGray))
            .block(block)
            .wrap(Wrap { trim: true });
        frame.render_widget(paragraph, area);
        return;
    }
    let title = match app.sort().label() {
        Some(label) => format!(
            " {} ({} videos · {label}) ",
            app.playlist().title,
            app.playlist().videos.len()
        ),
        None => format!(
            " {} ({} videos) ",
            app.playlist().title,
            app.playlist().videos.len()
        ),
    };
    let block = Block::default().borders(Borders::ALL).title(title);

    if app.results().is_empty() {
        let empty = Paragraph::new("No matching videos")
            .style(Style::default().fg(Color::DarkGray))
            .block(block);
        frame.render_widget(empty, area);
        return;
    }

    let (playlist, results, list_state) = app.list_parts();
    let capacity = usize::from(area.height.saturating_sub(2)) / 2;
    let selected = list_state.selected().unwrap_or(0);
    let (offset, end) = visible_range(selected, list_state.offset(), results.len(), capacity);
    *list_state.offset_mut() = offset;

    let videos = &playlist.videos;
    let visible = results.get(offset..end).unwrap_or(&[]);
    let items: Vec<ListItem> = visible
        .iter()
        .filter_map(|&index| videos.get(index))
        .map(result_item)
        .collect();

    let mut view_state = ListState::default();
    if end > offset {
        view_state.select(Some(selected.saturating_sub(offset)));
    }

    let list = List::new(items)
        .block(block)
        .highlight_symbol("> ")
        .highlight_style(
            Style::default()
                .add_modifier(Modifier::BOLD)
                .bg(Color::DarkGray),
        );
    frame.render_stateful_widget(list, area, &mut view_state);
}

fn visible_range(selected: usize, offset: usize, len: usize, capacity: usize) -> (usize, usize) {
    if len == 0 || capacity == 0 {
        return (0, 0);
    }
    let selected = selected.min(len.saturating_sub(1));
    let mut start = offset.min(len.saturating_sub(1));
    if selected < start {
        start = selected;
    }
    if selected >= start.saturating_add(capacity) {
        start = selected.saturating_add(1).saturating_sub(capacity);
    }
    start = start.min(len.saturating_sub(capacity));
    let end = start.saturating_add(capacity).min(len);
    (start, end)
}

fn draw_preview(frame: &mut Frame, thumbnails: &mut Thumbnails, area: Rect) {
    let block = Block::default().borders(Borders::ALL).title(" Preview ");
    match thumbnails.state_mut() {
        ThumbnailState::Ready(protocol) => {
            let inner = block.inner(area);
            let available = Size::new(inner.width, inner.height);
            let fitted = protocol.size_for(Resize::Fit(None), available);
            let width = fitted.width.min(inner.width);
            let height = fitted.height.min(inner.height);
            let image_area = Rect::new(
                inner.x + inner.width.saturating_sub(width) / 2,
                inner.y + inner.height.saturating_sub(height) / 2,
                width,
                height,
            );
            frame.render_widget(Clear, inner);
            frame.render_stateful_widget(
                StatefulImage::new().resize(Resize::Fit(None)),
                image_area,
                protocol.as_mut(),
            );
            frame.render_widget(block, area);
        }
        ThumbnailState::Loading => {
            let paragraph = Paragraph::new("Loading thumbnail...")
                .style(Style::default().fg(Color::DarkGray))
                .block(block)
                .wrap(Wrap { trim: true });
            frame.render_widget(paragraph, area);
        }
        ThumbnailState::Failed => {
            let paragraph = Paragraph::new("Thumbnail unavailable")
                .style(Style::default().fg(Color::DarkGray))
                .block(block)
                .wrap(Wrap { trim: true });
            frame.render_widget(paragraph, area);
        }
        ThumbnailState::Empty => {
            let paragraph = Paragraph::new("No preview")
                .style(Style::default().fg(Color::DarkGray))
                .block(block)
                .wrap(Wrap { trim: true });
            frame.render_widget(paragraph, area);
        }
    }
}

fn display_title(video: &Video) -> Cow<'_, str> {
    match (video.available, video.title.is_empty()) {
        (true, true) => Cow::Borrowed("(untitled)"),
        (true, false) => Cow::Borrowed(video.title.as_str()),
        (false, true) => Cow::Borrowed("[unavailable] (untitled)"),
        (false, false) => Cow::Owned(format!("[unavailable] {}", video.title)),
    }
}

fn result_item(video: &Video) -> ListItem<'_> {
    let title_style = if video.available {
        Style::default()
    } else {
        Style::default().fg(Color::DarkGray)
    };

    let details = if video.channel.is_empty() {
        Line::from(Span::raw(video.duration_label()))
    } else {
        Line::from(vec![
            Span::raw(video.channel.as_str()),
            Span::raw(" · "),
            Span::raw(video.duration_label()),
        ])
    }
    .style(Style::default().fg(Color::DarkGray));

    ListItem::new(vec![
        Line::from(Span::styled(display_title(video), title_style)),
        details,
    ])
}

fn draw_status(frame: &mut Frame, app: &App, area: Rect) {
    let hint = match app.focus() {
        Focus::Search => "Enter play · Esc clear/results · Tab results · ? help · Ctrl+C quit",
        Focus::Results => {
            "j/k move · Enter play · p playlists · r sync · o browser · c copy · s sort · ? help · q quit"
        }
    };
    let counts = if app.has_playlist() {
        format!(
            "{} · {} shown",
            video_count_label(app.playlist().videos.len()),
            app.results().len()
        )
    } else {
        "No playlist loaded".to_owned()
    };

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

fn draw_playlist_picker(frame: &mut Frame, app: &mut App) {
    let area = frame.area();
    let available = sources::all();
    let rows = u16::try_from(available.len()).unwrap_or(u16::MAX);
    let height = rows.saturating_add(2).min(area.height);
    let width = area.width.min(48);
    let x = area.x + area.width.saturating_sub(width) / 2;
    let y = area.y + area.height.saturating_sub(height) / 2;
    let popup = Rect::new(x, y, width, height);

    frame.render_widget(Clear, popup);
    let items: Vec<ListItem> = available
        .iter()
        .map(|source| ListItem::new(source.name))
        .collect();
    let list = List::new(items)
        .block(
            Block::default()
                .borders(Borders::ALL)
                .title(" Playlists (Enter select, Esc close) "),
        )
        .highlight_symbol("> ")
        .highlight_style(
            Style::default()
                .add_modifier(Modifier::BOLD)
                .bg(Color::DarkGray),
        );
    if let Some(state) = app.playlist_picker_state_mut() {
        frame.render_stateful_widget(list, popup, state);
    }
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
        Line::from("  s                  sort: duration asc/desc/playlist"),
        Line::from("  p                  open playlist picker"),
        Line::from("  / or i             focus search"),
        Line::from("  r                  sync current picker source (bypass cache)"),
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

#[cfg(test)]
mod tests {
    use super::visible_range;

    #[test]
    fn visible_range_keeps_selection_in_view() {
        assert_eq!(visible_range(3, 0, 20, 5), (0, 5));
        assert_eq!(visible_range(5, 0, 20, 5), (1, 6));
        assert_eq!(visible_range(2, 4, 20, 5), (2, 7));
        assert_eq!(visible_range(19, 0, 20, 5), (15, 20));
    }

    #[test]
    fn visible_range_handles_short_lists_and_empty_space() {
        assert_eq!(visible_range(0, 0, 0, 5), (0, 0));
        assert_eq!(visible_range(2, 0, 3, 5), (0, 3));
        assert_eq!(visible_range(2, 0, 10, 0), (0, 0));
    }
}
