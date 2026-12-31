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
    pub url: &'static str,
}

const BUILTIN: &[PlaylistSource] = &[PlaylistSource {
    name: "Watch Later",
    url: "https://www.youtube.com/playlist?list=WL",
}];

/// Return all currently available playlist sources.
pub fn all() -> &'static [PlaylistSource] {
    BUILTIN
}

#[cfg(test)]
mod tests {
    use super::all;

    #[test]
    fn includes_watch_later_builtin() {
        assert_eq!(all().first().map(|source| source.name), Some("Watch Later"));
    }
}
