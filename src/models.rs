//
// This file is part of elb-yt-playlists-tui
//
// SPDX-FileCopyrightText: Copyright © 2026 Eric Le Bihan
//
// SPDX-License-Identifier: MIT
//

/// One video entry from the Watch Later playlist.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Video {
    pub id: String,
    pub title: String,
    pub channel: String,
    pub channel_id: Option<String>,
    pub duration_seconds: Option<u64>,
    pub position: usize,
    pub available: bool,
}

impl Video {
    pub fn url(&self) -> String {
        format!("https://www.youtube.com/watch?v={}", self.id)
    }

    /// Human-readable duration (`M:SS` or `H:MM:SS`), or `--:--` when unknown.
    pub fn duration_label(&self) -> String {
        self.duration_seconds.map_or_else(
            || "--:--".to_owned(),
            |total| {
                let hours = total / 3600;
                let minutes = (total % 3600) / 60;
                let seconds = total % 60;
                if hours > 0 {
                    format!("{hours}:{minutes:02}:{seconds:02}")
                } else {
                    format!("{minutes}:{seconds:02}")
                }
            },
        )
    }
}

/// Format a video count with correct singular/plural wording.
pub fn video_count_label(count: usize) -> String {
    if count == 1 {
        "1 video".to_owned()
    } else {
        format!("{count} videos")
    }
}

/// A single playlist (the Watch Later export in this build).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Playlist {
    pub id: String,
    pub title: String,
    pub videos: Vec<Video>,
}

#[cfg(test)]
mod tests {
    use super::{video_count_label, Video};

    fn video(duration_seconds: Option<u64>) -> Video {
        Video {
            id: "abc".to_owned(),
            title: "Title".to_owned(),
            channel: "Channel".to_owned(),
            channel_id: None,
            duration_seconds,
            position: 0,
            available: true,
        }
    }

    #[test]
    fn formats_video_counts() {
        assert_eq!(video_count_label(0), "0 videos");
        assert_eq!(video_count_label(1), "1 video");
        assert_eq!(video_count_label(2), "2 videos");
    }

    #[test]
    fn formats_short_and_long_durations() {
        assert_eq!(video(Some(212)).duration_label(), "3:32");
        assert_eq!(video(Some(3723)).duration_label(), "1:02:03");
        assert_eq!(video(None).duration_label(), "--:--");
    }

    #[test]
    fn builds_watch_url() {
        assert_eq!(video(None).url(), "https://www.youtube.com/watch?v=abc");
    }
}
