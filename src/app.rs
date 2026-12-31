//
// This file is part of elb-yt-playlists-tui
//
// SPDX-FileCopyrightText: Copyright © 2026 Eric Le Bihan
//
// SPDX-License-Identifier: MIT
//

use std::cmp::Ordering;

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::widgets::ListState;

use crate::models::{Playlist, Video};
use crate::search::SearchIndex;
use crate::sources::{self, PlaylistSource};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Focus {
    Search,
    Results,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SortOrder {
    #[default]
    Playlist,
    DurationAscending,
    DurationDescending,
}

impl SortOrder {
    pub fn label(self) -> Option<&'static str> {
        match self {
            Self::Playlist => None,
            Self::DurationAscending => Some("duration ↑"),
            Self::DurationDescending => Some("duration ↓"),
        }
    }

    fn next(self) -> Self {
        match self {
            Self::Playlist => Self::DurationAscending,
            Self::DurationAscending => Self::DurationDescending,
            Self::DurationDescending => Self::Playlist,
        }
    }

    fn message(self) -> &'static str {
        match self {
            Self::Playlist => "Back to playlist order",
            Self::DurationAscending => "Sorted by duration (ascending)",
            Self::DurationDescending => "Sorted by duration (descending)",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    None,
    Quit,
    Play(String),
    OpenUrl(String),
    CopyUrl(String),
    LoadPlaylist(PlaylistSource),
    Sync,
}

struct PlaylistPicker {
    selected: usize,
    list_state: ListState,
}

pub struct App {
    playlist: Playlist,
    index: SearchIndex,
    query: String,
    results: Vec<usize>,
    selected: usize,
    list_state: ListState,
    focus: Focus,
    sort: SortOrder,
    show_help: bool,
    status: Option<String>,
    loaded: bool,
    playlist_picker: Option<PlaylistPicker>,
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
            sort: SortOrder::Playlist,
            show_help: false,
            status: None,
            loaded: true,
            playlist_picker: None,
        }
    }

    pub fn empty() -> Self {
        let mut app = Self::new(Playlist {
            id: String::new(),
            title: String::new(),
            videos: Vec::new(),
        });
        app.loaded = false;
        app
    }

    pub fn has_playlist(&self) -> bool {
        self.loaded
    }

    pub fn set_playlist(&mut self, playlist: Playlist) {
        self.index = SearchIndex::build(&playlist.videos);
        self.playlist = playlist;
        self.loaded = true;
        self.query.clear();
        self.sort = SortOrder::Playlist;
        self.results = self.index.search("");
        self.sort_results();
        self.reset_selection();
        self.show_help = false;
        self.playlist_picker = None;
        self.status = None;
    }

    pub fn sync_playlist(&mut self, playlist: Playlist) {
        let selected_id = self.selected_video().map(|video| video.id.clone());
        self.index = SearchIndex::build(&playlist.videos);
        self.playlist = playlist;
        self.loaded = true;
        self.results = self.index.search(&self.query);
        self.sort_results();
        self.selected = selected_id
            .and_then(|id| {
                self.results.iter().position(|&index| {
                    self.playlist
                        .videos
                        .get(index)
                        .is_some_and(|video| video.id == id)
                })
            })
            .unwrap_or(0);
        let mut list_state = ListState::default();
        if !self.results.is_empty() {
            list_state.select(Some(self.selected));
        }
        self.list_state = list_state;
        self.show_help = false;
        self.playlist_picker = None;
        self.status = None;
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

    pub fn sort(&self) -> SortOrder {
        self.sort
    }

    pub fn show_help(&self) -> bool {
        self.show_help
    }

    pub fn playlist_picker_open(&self) -> bool {
        self.playlist_picker.is_some()
    }

    pub fn playlist_picker_state_mut(&mut self) -> Option<&mut ListState> {
        self.playlist_picker
            .as_mut()
            .map(|picker| &mut picker.list_state)
    }

    pub fn open_playlist_picker(&mut self) {
        let mut list_state = ListState::default();
        if !sources::all().is_empty() {
            list_state.select(Some(0));
        }
        self.playlist_picker = Some(PlaylistPicker {
            selected: 0,
            list_state,
        });
        self.show_help = false;
    }

    pub fn status(&self) -> Option<&str> {
        self.status.as_deref()
    }

    #[cfg(test)]
    pub fn list_state_mut(&mut self) -> &mut ListState {
        &mut self.list_state
    }

    pub fn list_parts(&mut self) -> (&Playlist, &[usize], &mut ListState) {
        (&self.playlist, &self.results, &mut self.list_state)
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
        self.sort_results();
        self.reset_selection();
    }

    fn reset_selection(&mut self) {
        let mut list_state = ListState::default();
        self.selected = 0;
        if !self.results.is_empty() {
            list_state.select(Some(0));
        }
        self.list_state = list_state;
    }

    fn sort_results(&mut self) {
        let videos = &self.playlist.videos;
        match self.sort {
            SortOrder::Playlist => {}
            SortOrder::DurationAscending => {
                self.results
                    .sort_by(|&left, &right| compare_duration(videos, left, right, false));
            }
            SortOrder::DurationDescending => {
                self.results
                    .sort_by(|&left, &right| compare_duration(videos, left, right, true));
            }
        }
    }

    fn cycle_sort(&mut self) {
        self.sort = self.sort.next();
        self.results = self.index.search(&self.query);
        self.sort_results();
        self.reset_selection();
        self.status = Some(self.sort.message().to_owned());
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
        if self.playlist_picker.is_some() {
            return self.handle_picker_key(key);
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
            KeyCode::Char('s') => {
                self.cycle_sort();
                Action::None
            }
            KeyCode::Char('p') => {
                self.open_playlist_picker();
                Action::None
            }
            KeyCode::Char('r') => Action::Sync,
            _ => Action::None,
        }
    }

    fn handle_picker_key(&mut self, key: KeyEvent) -> Action {
        match key.code {
            KeyCode::Char('q') => Action::Quit,
            KeyCode::Esc | KeyCode::Char('p') => {
                self.playlist_picker = None;
                Action::None
            }
            KeyCode::Char('j') | KeyCode::Down => {
                self.move_picker_selection(1);
                Action::None
            }
            KeyCode::Char('k') | KeyCode::Up => {
                self.move_picker_selection(-1);
                Action::None
            }
            KeyCode::Char('g') | KeyCode::Home => {
                self.select_picker(0);
                Action::None
            }
            KeyCode::Char('G') | KeyCode::End => {
                let last = sources::all().len().saturating_sub(1);
                self.select_picker(last);
                Action::None
            }
            KeyCode::PageDown => {
                self.move_picker_selection(10);
                Action::None
            }
            KeyCode::PageUp => {
                self.move_picker_selection(-10);
                Action::None
            }
            KeyCode::Enter => {
                let source = self
                    .playlist_picker
                    .as_ref()
                    .and_then(|picker| sources::all().get(picker.selected).copied());
                self.playlist_picker = None;
                source.map_or(Action::None, Action::LoadPlaylist)
            }
            _ => Action::None,
        }
    }

    fn move_picker_selection(&mut self, offset: isize) {
        let Some(picker) = self.playlist_picker.as_mut() else {
            return;
        };
        let len = sources::all().len();
        if len == 0 {
            return;
        }
        let max = len.saturating_sub(1);
        let next = picker.selected.saturating_add_signed(offset).min(max);
        picker.selected = next;
        picker.list_state.select(Some(next));
    }

    fn select_picker(&mut self, index: usize) {
        let Some(picker) = self.playlist_picker.as_mut() else {
            return;
        };
        let len = sources::all().len();
        if len == 0 {
            return;
        }
        picker.selected = index.min(len.saturating_sub(1));
        picker.list_state.select(Some(picker.selected));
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

fn compare_duration(videos: &[Video], left: usize, right: usize, descending: bool) -> Ordering {
    let left_duration = videos.get(left).and_then(|video| video.duration_seconds);
    let right_duration = videos.get(right).and_then(|video| video.duration_seconds);
    match (left_duration, right_duration) {
        (Some(left), Some(right)) if descending => right.cmp(&left),
        (Some(left), Some(right)) => left.cmp(&right),
        (Some(_), None) => Ordering::Less,
        (None, Some(_)) => Ordering::Greater,
        (None, None) => Ordering::Equal,
    }
}

#[cfg(test)]
mod tests {
    use super::{Action, App, Focus, SortOrder};
    use crate::models::{Playlist, Video};
    use crate::sources;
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
    fn sort_cycles_duration_ascending_descending_and_playlist() {
        let mut app = App::new(sample_playlist());
        app.handle_key(key(KeyCode::Tab));
        app.list_state_mut().select(Some(2));
        *app.list_state_mut().offset_mut() = 1;

        app.handle_key(key(KeyCode::Char('s')));
        assert_eq!(app.sort(), SortOrder::DurationAscending);
        assert_eq!(app.results(), &[0, 1, 2]);
        assert_eq!(app.selected(), 0);
        assert_eq!(app.list_state_mut().offset(), 0);
        assert_eq!(app.status(), Some("Sorted by duration (ascending)"));

        app.handle_key(key(KeyCode::Char('s')));
        assert_eq!(app.sort(), SortOrder::DurationDescending);
        assert_eq!(app.results(), &[1, 0, 2]);
        assert_eq!(app.selected(), 0);
        assert_eq!(app.list_state_mut().offset(), 0);
        assert_eq!(app.status(), Some("Sorted by duration (descending)"));

        app.handle_key(key(KeyCode::Char('s')));
        assert_eq!(app.sort(), SortOrder::Playlist);
        assert_eq!(app.results(), &[0, 1, 2]);
        assert_eq!(app.selected(), 0);
        assert_eq!(app.list_state_mut().offset(), 0);
        assert_eq!(app.status(), Some("Back to playlist order"));
    }

    #[test]
    fn playlist_picker_selects_builtin_source() {
        let mut app = App::new(sample_playlist());
        app.handle_key(key(KeyCode::Tab));
        app.handle_key(key(KeyCode::Char('p')));
        assert!(app.playlist_picker_open());

        let action = app.handle_key(key(KeyCode::Enter));
        let expected = sources::all().first().copied().expect("builtin source");
        assert_eq!(action, Action::LoadPlaylist(expected));
        assert!(!app.playlist_picker_open());
    }

    #[test]
    fn playlist_picker_moves_to_second_source() {
        let mut app = App::new(sample_playlist());
        app.open_playlist_picker();
        app.handle_key(key(KeyCode::Char('j')));
        let action = app.handle_key(key(KeyCode::Enter));
        let expected = sources::all().get(1).copied().expect("second source");
        assert_eq!(action, Action::LoadPlaylist(expected));
    }

    #[test]
    fn playlist_picker_selects_liked_videos() {
        let mut app = App::new(sample_playlist());
        app.open_playlist_picker();
        app.handle_key(key(KeyCode::Char('G')));
        let action = app.handle_key(key(KeyCode::Enter));
        let expected = sources::all().last().copied().expect("last source");
        assert_eq!(expected.name, "Liked videos");
        assert_eq!(action, Action::LoadPlaylist(expected));
    }

    #[test]
    fn playlist_picker_closes_with_escape() {
        let mut app = App::new(sample_playlist());
        app.open_playlist_picker();
        assert!(app.playlist_picker_open());
        app.handle_key(key(KeyCode::Esc));
        assert!(!app.playlist_picker_open());
    }

    #[test]
    fn set_playlist_replaces_empty_state() {
        let mut app = App::empty();
        assert!(!app.has_playlist());
        app.set_playlist(sample_playlist());
        assert!(app.has_playlist());
        assert_eq!(app.playlist().title, "Watch later");
        assert_eq!(app.results().len(), 3);
    }

    #[test]
    fn sync_preserves_query_sort_and_selected_video() {
        let mut app = App::new(sample_playlist());
        type_text(&mut app, "o");
        assert_eq!(app.query(), "o");
        app.handle_key(key(KeyCode::Tab));
        app.handle_key(key(KeyCode::Char('s')));
        app.handle_key(key(KeyCode::Char('s')));
        assert_eq!(app.sort(), SortOrder::DurationDescending);
        app.handle_key(key(KeyCode::Char('j')));
        assert_eq!(
            app.selected_video().map(|video| video.id.as_str()),
            Some("one")
        );

        let mut updated = sample_playlist();
        updated.videos.rotate_right(1);
        app.sync_playlist(updated);

        assert_eq!(app.query(), "o");
        assert_eq!(app.sort(), SortOrder::DurationDescending);
        assert_eq!(
            app.selected_video().map(|video| video.id.as_str()),
            Some("one")
        );
        assert_eq!(app.selected(), 1);
    }

    #[test]
    fn sync_key_returns_sync_action() {
        let mut app = App::new(sample_playlist());
        app.handle_key(key(KeyCode::Tab));
        assert_eq!(app.handle_key(key(KeyCode::Char('r'))), Action::Sync);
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
