//
// This file is part of elb-yt-playlists-tui
//
// SPDX-FileCopyrightText: Copyright © 2026 Eric Le Bihan
//
// SPDX-License-Identifier: MIT
//

/// A playlist that can be selected from the in-TUI playlist picker.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PlaylistSource {
    pub name: &'static str,
    pub key: &'static str,
    pub url: &'static str,
}

const BUILTIN: &[PlaylistSource] = &[
    PlaylistSource {
        name: "Watch Later",
        key: "watch_later",
        url: "https://www.youtube.com/playlist?list=WL",
    },
    PlaylistSource {
        name: "History",
        key: "history",
        url: "https://www.youtube.com/feed/history",
    },
    PlaylistSource {
        name: "Liked videos",
        key: "liked_videos",
        url: "https://www.youtube.com/playlist?list=LL",
    },
];

/// Return all currently available playlist sources.
pub fn all() -> &'static [PlaylistSource] {
    BUILTIN
}

#[cfg(test)]
mod tests {
    use super::all;

    #[test]
    fn includes_builtin_sources() {
        assert_eq!(all().first().map(|source| source.name), Some("Watch Later"));
        assert_eq!(all().get(1).map(|source| source.name), Some("History"));
        assert_eq!(all().get(2).map(|source| source.name), Some("Liked videos"));
    }
}
