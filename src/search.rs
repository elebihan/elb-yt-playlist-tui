//
// This file is part of elb-yt-playlists-tui
//
// SPDX-FileCopyrightText: Copyright © 2026 Eric Le Bihan
//
// SPDX-License-Identifier: MIT
//

use crate::models::Video;

/// Precomputed lowercase search fields for one video.
#[derive(Debug, Clone)]
struct SearchDoc {
    index: usize,
    title: String,
    searchable: String,
}

/// Search index over the playlist videos.
#[derive(Debug, Clone, Default)]
pub struct SearchIndex {
    docs: Vec<SearchDoc>,
}

impl SearchIndex {
    pub fn build(videos: &[Video]) -> Self {
        let docs = videos
            .iter()
            .enumerate()
            .map(|(index, video)| {
                let title = normalize(&video.title);
                let mut searchable = String::with_capacity(title.len() + 1 + video.channel.len());
                searchable.push_str(&title);
                normalize_into(&video.channel, &mut searchable);
                SearchDoc {
                    index,
                    title,
                    searchable,
                }
            })
            .collect();
        Self { docs }
    }

    /// Returns indices into the original video slice, filtered and ranked.
    ///
    /// Ranking tiers: title prefix, word-boundary title match, title substring, channel-only.
    /// Ties break by playlist order and then title.
    pub fn search(&self, query: &str) -> Vec<usize> {
        let normalized_query = normalize(query);
        let tokens: Vec<&str> = normalized_query.split_whitespace().collect();

        if tokens.is_empty() {
            let mut all: Vec<_> = self.docs.iter().map(|doc| doc.index).collect();
            all.sort_unstable();
            return all;
        }

        let mut matches: Vec<(u8, usize, &str)> = self
            .docs
            .iter()
            .filter(|doc| tokens.iter().all(|token| doc.searchable.contains(token)))
            .map(|doc| {
                let tier = rank(&doc.title, &tokens, &normalized_query);
                (tier, doc.index, doc.title.as_str())
            })
            .collect();

        matches.sort_unstable_by(|left, right| {
            left.0
                .cmp(&right.0)
                .then_with(|| left.1.cmp(&right.1))
                .then_with(|| left.2.cmp(right.2))
        });

        matches.into_iter().map(|(_, index, _)| index).collect()
    }
}

fn normalize(text: &str) -> String {
    let mut normalized = String::with_capacity(text.len());
    normalize_into(text, &mut normalized);
    normalized
}

fn normalize_into(text: &str, output: &mut String) {
    let mut pending_space = !output.is_empty();
    for character in text.chars() {
        if character.is_whitespace() {
            pending_space = !output.is_empty();
            continue;
        }
        if pending_space {
            output.push(' ');
            pending_space = false;
        }
        output.extend(character.to_lowercase());
    }
}

fn rank(title: &str, tokens: &[&str], normalized_query: &str) -> u8 {
    if title.starts_with(normalized_query) {
        return 0;
    }
    let boundary_match = tokens.iter().any(|token| has_boundary_match(title, token));
    if boundary_match {
        return 1;
    }
    if tokens.iter().any(|token| title.contains(token)) {
        return 2;
    }
    3
}

fn has_boundary_match(title: &str, token: &str) -> bool {
    title.match_indices(token).any(|(index, _)| {
        title[..index]
            .chars()
            .next_back()
            .is_none_or(|previous| !previous.is_alphanumeric())
    })
}

#[cfg(test)]
mod tests {
    use super::{normalize, SearchIndex};
    use crate::models::Video;

    fn video(title: &str, channel: &str, position: usize) -> Video {
        Video {
            id: format!("id{position}"),
            title: title.to_owned(),
            channel: channel.to_owned(),
            channel_id: None,
            duration_seconds: None,
            position,
            available: true,
        }
    }

    fn sample() -> Vec<Video> {
        vec![
            video("Rust programming tutorial", "Alice", 0),
            video("Cooking with rust", "Bob", 1),
            video("A rusty bridge", "Carol", 2),
            video("Random video", "Rust Channel", 3),
            video("Rustacean guide", "Dave", 4),
        ]
    }

    #[test]
    fn normalizes_lowercase_and_collapses_whitespace() {
        assert_eq!(
            normalize("  Rust\tProgramming\nTutorial  "),
            "rust programming tutorial"
        );
        assert_eq!(normalize("ÜBER  Café"), "über café");
        assert_eq!(normalize("   "), "");
    }

    #[test]
    fn empty_query_returns_all_in_order() {
        let index = SearchIndex::build(&sample());
        assert_eq!(index.search(""), vec![0, 1, 2, 3, 4]);
        assert_eq!(index.search("   "), vec![0, 1, 2, 3, 4]);
    }

    #[test]
    fn matches_case_insensitively_on_title_and_channel() {
        let index = SearchIndex::build(&sample());
        assert_eq!(index.search("COOKING"), vec![1]);
        assert_eq!(index.search("rust channel"), vec![3]);
    }

    #[test]
    fn requires_all_tokens() {
        let index = SearchIndex::build(&sample());
        assert_eq!(index.search("rust tutorial"), vec![0]);
        assert_eq!(index.search("rust nonexistent").len(), 0);
    }

    #[test]
    fn ranks_title_prefix_before_boundary_before_substring_before_channel() {
        let index = SearchIndex::build(&sample());
        // "Rust programming" and "Rustacean guide" are title prefixes (playlist order breaks
        // the tie), "Cooking with rust" is a boundary match, "A rusty bridge" is a title
        // substring, and "Random video" matches only in the channel.
        assert_eq!(index.search("rust"), vec![0, 4, 1, 2, 3]);
    }
}
