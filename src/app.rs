//
// This file is part of elb-yt-playlists-tui
//
// SPDX-FileCopyrightText: Copyright © 2026 Eric Le Bihan
//
// SPDX-License-Identifier: MIT
//

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::widgets::ListState;

use crate::models::{Playlist, Video};
use crate::search::SearchIndex;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Focus {
    Search,
    Results,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    None,
    Quit,
    Play(String),
    OpenUrl(String),
    CopyUrl(String),
}

pub struct App {
    playlist: Playlist,
    index: SearchIndex,
    query: String,
    results: Vec<usize>,
    selected: usize,
    list_state: ListState,
    focus: Focus,
    show_help: bool,
    status: Option<String>,
}

impl App {
    pub fn new(playlist: Playlist) -> Self {
        let index = SearchIndex::build(&playlist.videos);
        let results = index.search("");
        let mut list_state = ListState::default();
        if results.is_empty() {
            list_state.select(None);
        } else {
            list_state.select(Some(0));
        }
        Self {
            playlist,
            index,
            query: String::new(),
            results,
            selected: 0,
            list_state,
            focus: Focus::Search,
            show_help: false,
            status: None,
        }
    }

    pub fn playlist(&self) -> &Playlist {
        &self.playlist
    }

    pub fn query(&self) -> &str {
        &self.query
    }

    pub fn results(&self) -> &[usize] {
        &self.results
    }

    #[cfg(test)]
    pub fn selected(&self) -> usize {
        self.selected
    }

    pub fn focus(&self) -> Focus {
        self.focus
    }

    pub fn show_help(&self) -> bool {
        self.show_help
    }

    pub fn status(&self) -> Option<&str> {
        self.status.as_deref()
    }

    pub fn list_state_mut(&mut self) -> &mut ListState {
        &mut self.list_state
    }

    pub fn selected_video(&self) -> Option<&Video> {
        self.results
            .get(self.selected)
            .and_then(|&index| self.playlist.videos.get(index))
    }

    pub fn set_status(&mut self, message: impl Into<String>) {
        self.status = Some(message.into());
    }

    fn set_query(&mut self, query: String) {
        self.query = query;
        self.refresh_results();
    }

    fn refresh_results(&mut self) {
        self.results = self.index.search(&self.query);
        self.selected = 0;
        if self.results.is_empty() {
            self.list_state.select(None);
        } else {
            self.list_state.select(Some(0));
        }
    }

    pub fn handle_key(&mut self, key: KeyEvent) -> Action {
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        if ctrl && matches!(key.code, KeyCode::Char('c' | 'C')) {
            return Action::Quit;
        }
        if self.show_help {
            match key.code {
                KeyCode::Esc | KeyCode::Char('?') => self.show_help = false,
                KeyCode::Char('q') => return Action::Quit,
                _ => {}
            }
            return Action::None;
        }
        match self.focus {
            Focus::Search => self.handle_search_key(key, ctrl),
            Focus::Results => self.handle_results_key(key),
        }
    }

    fn handle_search_key(&mut self, key: KeyEvent, ctrl: bool) -> Action {
        match key.code {
            KeyCode::Char(c)
                if !key
                    .modifiers
                    .intersects(KeyModifiers::CONTROL | KeyModifiers::ALT) =>
            {
                self.query.push(c);
                self.refresh_results();
                Action::None
            }
            KeyCode::Backspace => {
                self.query.pop();
                self.refresh_results();
                Action::None
            }
            KeyCode::Esc => {
                if self.query.is_empty() {
                    self.focus = Focus::Results;
                } else {
                    self.set_query(String::new());
                }
                Action::None
            }
            KeyCode::Tab => {
                self.focus = Focus::Results;
                Action::None
            }
            KeyCode::Enter => self.play_selected(),
            KeyCode::Up => {
                self.move_selection(-1);
                Action::None
            }
            KeyCode::Down => {
                self.move_selection(1);
                Action::None
            }
            KeyCode::PageUp => {
                self.move_selection(-10);
                Action::None
            }
            KeyCode::PageDown => {
                self.move_selection(10);
                Action::None
            }
            KeyCode::Home => {
                self.select_first();
                Action::None
            }
            KeyCode::End => {
                self.select_last();
                Action::None
            }
            KeyCode::Char('p') if ctrl => {
                self.move_selection(-1);
                Action::None
            }
            KeyCode::Char('n') if ctrl => {
                self.move_selection(1);
                Action::None
            }
            _ => Action::None,
        }
    }

    fn handle_results_key(&mut self, key: KeyEvent) -> Action {
        match key.code {
            KeyCode::Char('q') => Action::Quit,
            KeyCode::Esc | KeyCode::Tab | KeyCode::Char('/' | 'i') => {
                self.focus = Focus::Search;
                Action::None
            }
            KeyCode::Char('?') => {
                self.show_help = true;
                Action::None
            }
            KeyCode::Char('j') | KeyCode::Down => {
                self.move_selection(1);
                Action::None
            }
            KeyCode::Char('k') | KeyCode::Up => {
                self.move_selection(-1);
                Action::None
            }
            KeyCode::Char('g') | KeyCode::Home => {
                self.select_first();
                Action::None
            }
            KeyCode::Char('G') | KeyCode::End => {
                self.select_last();
                Action::None
            }
            KeyCode::PageDown => {
                self.move_selection(10);
                Action::None
            }
            KeyCode::PageUp => {
                self.move_selection(-10);
                Action::None
            }
            KeyCode::Enter => self.play_selected(),
            KeyCode::Char('o') => self.selected_url().map_or(Action::None, Action::OpenUrl),
            KeyCode::Char('c') => self.selected_url().map_or(Action::None, Action::CopyUrl),
            KeyCode::Char('r') => {
                self.status = Some("Sync is not available in this offline-only build".to_owned());
                Action::None
            }
            _ => Action::None,
        }
    }

    fn play_selected(&mut self) -> Action {
        self.selected_url().map_or(Action::None, Action::Play)
    }

    fn selected_url(&mut self) -> Option<String> {
        let Some(video) = self.selected_video() else {
            self.status = Some("No video selected".to_owned());
            return None;
        };
        if !video.available {
            self.status = Some("Video is unavailable".to_owned());
            return None;
        }
        Some(video.url())
    }

    fn move_selection(&mut self, offset: isize) {
        if self.results.is_empty() {
            return;
        }
        let max = self.results.len().saturating_sub(1);
        let next = self.selected.saturating_add_signed(offset).min(max);
        self.selected = next;
        self.list_state.select(Some(next));
    }

    fn select_first(&mut self) {
        if self.results.is_empty() {
            return;
        }
        self.selected = 0;
        self.list_state.select(Some(0));
    }

    fn select_last(&mut self) {
        if self.results.is_empty() {
            return;
        }
        let last = self.results.len().saturating_sub(1);
        self.selected = last;
        self.list_state.select(Some(last));
    }
}

#[cfg(test)]
mod tests {
    use super::{Action, App, Focus};
    use crate::models::{Playlist, Video};
    use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

    fn key(code: KeyCode) -> KeyEvent {
        KeyEvent::new(code, KeyModifiers::NONE)
    }

    fn ctrl_key(code: KeyCode) -> KeyEvent {
        KeyEvent::new(code, KeyModifiers::CONTROL)
    }

    fn sample_playlist() -> Playlist {
        Playlist {
            id: "WL".to_owned(),
            title: "Watch later".to_owned(),
            videos: vec![
                Video {
                    id: "one".to_owned(),
                    title: "Rust book".to_owned(),
                    channel: "Alice".to_owned(),
                    channel_id: None,
                    duration_seconds: Some(60),
                    position: 0,
                    available: true,
                },
                Video {
                    id: "two".to_owned(),
                    title: "Cooking pasta".to_owned(),
                    channel: "Bob".to_owned(),
                    channel_id: None,
                    duration_seconds: Some(120),
                    position: 1,
                    available: true,
                },
                Video {
                    id: "three".to_owned(),
                    title: "Private video".to_owned(),
                    channel: String::new(),
                    channel_id: None,
                    duration_seconds: None,
                    position: 2,
                    available: false,
                },
            ],
        }
    }

    fn type_text(app: &mut App, text: &str) {
        for character in text.chars() {
            app.handle_key(key(KeyCode::Char(character)));
        }
    }

    #[test]
    fn typing_filters_and_esc_clears_then_moves_focus() {
        let mut app = App::new(sample_playlist());
        type_text(&mut app, "rust");
        assert_eq!(app.query(), "rust");
        assert_eq!(app.results(), &[0]);

        app.handle_key(key(KeyCode::Esc));
        assert_eq!(app.query(), "");
        assert_eq!(app.results().len(), 3);
        assert_eq!(app.focus(), Focus::Search);

        app.handle_key(key(KeyCode::Esc));
        assert_eq!(app.focus(), Focus::Results);
    }

    #[test]
    fn results_navigation_and_play_action() {
        let mut app = App::new(sample_playlist());
        app.handle_key(key(KeyCode::Tab));
        assert_eq!(app.focus(), Focus::Results);

        app.handle_key(key(KeyCode::Char('j')));
        assert_eq!(app.selected(), 1);

        let action = app.handle_key(key(KeyCode::Enter));
        assert_eq!(
            action,
            Action::Play("https://www.youtube.com/watch?v=two".to_owned())
        );
    }

    #[test]
    fn unavailable_video_does_not_play() {
        let mut app = App::new(sample_playlist());
        app.handle_key(key(KeyCode::Tab));
        app.handle_key(key(KeyCode::Char('G')));
        assert_eq!(app.selected(), 2);

        let action = app.handle_key(key(KeyCode::Enter));
        assert_eq!(action, Action::None);
        assert_eq!(app.status(), Some("Video is unavailable"));
    }

    #[test]
    fn ctrl_c_always_quits() {
        let mut app = App::new(sample_playlist());
        let action = app.handle_key(ctrl_key(KeyCode::Char('c')));
        assert_eq!(action, Action::Quit);
    }

    #[test]
    fn help_overlay_toggles_in_results_focus() {
        let mut app = App::new(sample_playlist());
        app.handle_key(key(KeyCode::Tab));
        app.handle_key(key(KeyCode::Char('?')));
        assert!(app.show_help());
        app.handle_key(key(KeyCode::Esc));
        assert!(!app.show_help());
    }
}
