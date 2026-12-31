//
// This file is part of elb-yt-playlists-tui
//
// SPDX-FileCopyrightText: Copyright © 2026 Eric Le Bihan
//
// SPDX-License-Identifier: MIT
//

use serde_json::Value;
use thiserror::Error;

use crate::models::{Playlist, Video};

#[derive(Debug, Error)]
pub enum Error {
    #[error("invalid JSON: {0}")]
    Json(#[from] serde_json::Error),
    #[error(
        "unsupported export format; this build only accepts yt-dlp playlist JSON; \
         export Watch Later with: yt-dlp --flat-playlist -J --cookies cookies.txt \
         \"https://www.youtube.com/playlist?list=WL\""
    )]
    UnsupportedFormat,
    #[error(
        "single-video yt-dlp JSON is not a playlist; add --flat-playlist and pass the \
         Watch Later playlist URL"
    )]
    SingleVideo,
    #[error(
        "not a yt-dlp playlist JSON document (expected \"_type\": \"playlist\"); \
         export Watch Later with: yt-dlp --flat-playlist -J --cookies cookies.txt \
         \"https://www.youtube.com/playlist?list=WL\""
    )]
    NotPlaylist,
    #[error("yt-dlp playlist JSON has no \"entries\" array")]
    MissingEntries,
}

/// Parse a playlist JSON document produced by
/// `yt-dlp --flat-playlist -J <playlist-url>`.
///
/// The mapping is intentionally tolerant: yt-dlp's JSON is not a stable schema, so missing
/// fields and malformed entries are skipped or defaulted rather than failing the whole import.
pub fn parse_yt_dlp_playlist(json: &str) -> Result<Playlist, Error> {
    let root: Value = serde_json::from_str(json)?;

    if root.get("format").is_some() {
        return Err(Error::UnsupportedFormat);
    }

    match root.get("_type").and_then(Value::as_str) {
        Some("playlist") => {}
        Some("video") => return Err(Error::SingleVideo),
        _ => return Err(Error::NotPlaylist),
    }

    let entries = root
        .get("entries")
        .and_then(Value::as_array)
        .ok_or(Error::MissingEntries)?;

    let mut videos = Vec::new();
    for (index, entry) in entries.iter().enumerate() {
        if entry.is_null() {
            continue;
        }
        if let Some(video) = parse_entry(entry, index) {
            videos.push(video);
        }
    }
    videos.sort_by_key(|video| video.position);

    let id = string_field(&root, "id").unwrap_or_else(|| "WL".to_owned());
    let title = string_field(&root, "title").unwrap_or_else(|| "Watch later".to_owned());

    Ok(Playlist { id, title, videos })
}

fn parse_entry(entry: &Value, index: usize) -> Option<Video> {
    let video_id = string_field(entry, "id")?;
    let title = string_field(entry, "title").unwrap_or_default();
    let channel = string_field(entry, "channel")
        .or_else(|| string_field(entry, "uploader"))
        .unwrap_or_default();
    let channel_id = string_field(entry, "channel_id");
    let duration_seconds = duration_field(entry);
    let position = entry
        .get("playlist_index")
        .and_then(Value::as_u64)
        .and_then(|value| value.checked_sub(1))
        .and_then(|value| usize::try_from(value).ok())
        .unwrap_or(index);

    let available = !is_unavailable_title(&title);

    Some(Video {
        id: video_id,
        title,
        channel,
        channel_id,
        duration_seconds,
        position,
        available,
    })
}

fn string_field(value: &Value, key: &str) -> Option<String> {
    value
        .get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|text| !text.is_empty())
        .map(ToOwned::to_owned)
}

fn duration_field(entry: &Value) -> Option<u64> {
    let value = entry.get("duration")?;
    if let Some(seconds) = value.as_u64() {
        return Some(seconds);
    }
    let seconds = value.as_f64()?;
    if !seconds.is_finite() || seconds < 0.0 {
        return None;
    }
    format!("{:.0}", seconds.round()).parse::<u64>().ok()
}

fn is_unavailable_title(title: &str) -> bool {
    matches!(
        title.trim().to_ascii_lowercase().as_str(),
        "private video"
            | "[private video]"
            | "deleted video"
            | "[deleted video]"
            | "[unavailable video]"
    )
}

#[cfg(test)]
mod tests {
    use super::parse_yt_dlp_playlist;

    const FIXTURE: &str = r#"{
        "_type": "playlist",
        "id": "WL",
        "title": "Watch later",
        "entries": [
            {
                "id": "vid2",
                "title": "Second video",
                "uploader": "Uploader Name",
                "duration": 212,
                "playlist_index": 2
            },
            null,
            {
                "id": "vid1",
                "title": "First video",
                "channel": "Channel Name",
                "channel_id": "UC123",
                "duration": 3723.4,
                "playlist_index": 1
            },
            {
                "id": "priv",
                "title": "Private video",
                "playlist_index": 3
            },
            {
                "title": "Missing id is skipped",
                "playlist_index": 4
            }
        ]
    }"#;

    #[test]
    fn parses_yt_dlp_playlist_and_sorts_by_position() {
        let playlist = parse_yt_dlp_playlist(FIXTURE).expect("fixture should parse");
        assert_eq!(playlist.id, "WL");
        assert_eq!(playlist.title, "Watch later");
        assert_eq!(playlist.videos.len(), 3);

        let mut videos = playlist.videos.iter();
        let first = videos.next().expect("first video");
        let second = videos.next().expect("second video");
        let third = videos.next().expect("third video");

        assert_eq!(first.id, "vid1");
        assert_eq!(first.channel, "Channel Name");
        assert_eq!(first.channel_id.as_deref(), Some("UC123"));
        assert_eq!(first.duration_seconds, Some(3723));
        assert_eq!(first.position, 0);

        assert_eq!(second.id, "vid2");
        assert_eq!(second.channel, "Uploader Name");
        assert_eq!(second.position, 1);

        assert_eq!(third.id, "priv");
        assert!(!third.available);
    }

    #[test]
    fn falls_back_for_missing_playlist_fields() {
        let playlist =
            parse_yt_dlp_playlist(r#"{"_type":"playlist","entries":[]}"#).expect("valid empty");
        assert_eq!(playlist.id, "WL");
        assert_eq!(playlist.title, "Watch later");
        assert_eq!(playlist.videos.len(), 0);
    }

    #[test]
    fn rejects_single_video_json() {
        let err = parse_yt_dlp_playlist(r#"{"_type":"video","id":"abc"}"#)
            .expect_err("single video must be rejected");
        assert!(err.to_string().contains("--flat-playlist"));
    }

    #[test]
    fn rejects_unsupported_export_format() {
        let err = parse_yt_dlp_playlist(r#"{"format":"some-export","version":1,"playlists":[]}"#)
            .expect_err("unsupported export format must be rejected");
        assert!(err.to_string().contains("unsupported export format"));
    }

    #[test]
    fn rejects_malformed_json() {
        let err = parse_yt_dlp_playlist("{").expect_err("malformed JSON must be rejected");
        assert!(err.to_string().contains("invalid JSON"));
    }

    #[test]
    fn rejects_entries_missing() {
        let err = parse_yt_dlp_playlist(r#"{"_type":"playlist"}"#)
            .expect_err("missing entries must be rejected");
        assert!(err.to_string().contains("entries"));
    }
}
