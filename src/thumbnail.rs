//
// This file is part of elb-yt-playlists-tui
//
// SPDX-FileCopyrightText: Copyright © 2026 Eric Le Bihan
//
// SPDX-License-Identifier: MIT
//

use std::fs;
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::thread;
use std::time::Duration;

use directories::BaseDirs;
use image::DynamicImage;
use ratatui_image::picker::{Picker, ProtocolType};
use ratatui_image::protocol::StatefulProtocol;
use thiserror::Error;

use crate::config::ThumbnailProtocol;
use crate::models::Video;

const REQUEST_TIMEOUT: Duration = Duration::from_secs(10);

#[derive(Debug, Error)]
pub enum Error {
    #[error("invalid video id: {0}")]
    InvalidVideoId(String),
    #[error("failed to download {url}: {message}")]
    Download { url: String, message: String },
    #[error("failed to access {path}: {source}")]
    Io {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("failed to decode thumbnail: {0}")]
    Decode(#[from] image::ImageError),
}

/// State of the thumbnail preview for the currently selected video.
pub enum State {
    Empty,
    Loading,
    Ready(Box<StatefulProtocol>),
    Failed,
}

struct Request {
    video_id: String,
}

struct Response {
    video_id: String,
    result: Result<DynamicImage, String>,
}

/// Background thumbnail loader and preview state.
pub struct Thumbnails {
    request_tx: Sender<Request>,
    response_rx: Receiver<Response>,
    state: State,
    current_id: Option<String>,
    picker: Picker,
}

impl Thumbnails {
    pub fn new(cache_dir: PathBuf, picker: Picker) -> io::Result<Self> {
        let (request_tx, request_rx) = mpsc::channel::<Request>();
        let (response_tx, response_rx) = mpsc::channel::<Response>();
        thread::Builder::new()
            .name("thumbnail-loader".to_owned())
            .spawn(move || worker(&cache_dir, &request_rx, &response_tx))?;
        Ok(Self {
            request_tx,
            response_rx,
            state: State::Empty,
            current_id: None,
            picker,
        })
    }

    /// Start loading the thumbnail for the selected video when it changes.
    ///
    /// Returns `true` when the preview state changed and a redraw is needed.
    pub fn show(&mut self, video: Option<&Video>) -> bool {
        let desired = video
            .filter(|video| video.available && !video.id.is_empty())
            .map(|video| video.id.as_str());
        match (desired, self.current_id.as_deref()) {
            (None, None) => false,
            (None, Some(_)) => {
                self.current_id = None;
                self.state = State::Empty;
                true
            }
            (Some(id), Some(current)) if id == current => false,
            (Some(id), _) => {
                let video_id = id.to_owned();
                self.current_id = Some(video_id.clone());
                self.state = State::Loading;
                if self.request_tx.send(Request { video_id }).is_err() {
                    self.state = State::Failed;
                }
                true
            }
        }
    }

    /// Apply any completed thumbnail loads for the current selection.
    ///
    /// Returns `true` when the preview state changed and a redraw is needed.
    pub fn poll(&mut self) -> bool {
        let mut changed = false;
        loop {
            match self.response_rx.try_recv() {
                Ok(response) => {
                    if self.current_id.as_deref() != Some(response.video_id.as_str()) {
                        continue;
                    }
                    self.state = match response.result {
                        Ok(image) => State::Ready(Box::new(self.picker.new_resize_protocol(image))),
                        Err(_) => State::Failed,
                    };
                    changed = true;
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    if matches!(self.state, State::Loading) {
                        self.state = State::Failed;
                        changed = true;
                    }
                    break;
                }
            }
        }
        changed
    }

    pub fn state_mut(&mut self) -> &mut State {
        &mut self.state
    }
}

pub fn picker(protocol: ThumbnailProtocol) -> Picker {
    match protocol {
        ThumbnailProtocol::Halfblocks => Picker::halfblocks(),
        ThumbnailProtocol::Auto => {
            if in_zellij(
                std::env::var_os("ZELLIJ").is_some(),
                std::env::var_os("ZELLIJ_SESSION_NAME").is_some(),
            ) {
                return Picker::halfblocks();
            }
            Picker::from_query_stdio().unwrap_or_else(|_| Picker::halfblocks())
        }
        ThumbnailProtocol::Kitty => forced_picker(ProtocolType::Kitty),
        ThumbnailProtocol::Sixel => forced_picker(ProtocolType::Sixel),
        ThumbnailProtocol::Iterm2 => forced_picker(ProtocolType::Iterm2),
    }
}

fn in_zellij(zellij: bool, session: bool) -> bool {
    zellij || session
}

fn forced_picker(protocol_type: ProtocolType) -> Picker {
    let mut picker = Picker::from_query_stdio().unwrap_or_else(|_| Picker::halfblocks());
    picker.set_protocol_type(protocol_type);
    picker
}

pub fn default_cache_dir() -> PathBuf {
    BaseDirs::new().map_or_else(
        || {
            std::env::temp_dir()
                .join("elb-yt-playlist-tui")
                .join("thumbnails")
        },
        |dirs| {
            dirs.cache_dir()
                .join("elb-yt-playlist-tui")
                .join("thumbnails")
        },
    )
}

pub fn thumbnail_url(video_id: &str) -> String {
    format!("https://i.ytimg.com/vi/{video_id}/mqdefault.jpg")
}

fn cache_path(cache_dir: &Path, video_id: &str) -> Result<PathBuf, Error> {
    if video_id.is_empty()
        || !video_id.chars().all(|character| {
            character.is_ascii_alphanumeric() || character == '-' || character == '_'
        })
    {
        return Err(Error::InvalidVideoId(video_id.to_owned()));
    }
    Ok(cache_dir.join(format!("{video_id}.jpg")))
}

fn load_thumbnail(cache_dir: &Path, video_id: &str) -> Result<DynamicImage, Error> {
    let path = cache_path(cache_dir, video_id)?;
    if path.is_file() {
        return Ok(image::open(&path)?);
    }

    let url = thumbnail_url(video_id);
    let response = ureq::get(&url)
        .timeout(REQUEST_TIMEOUT)
        .call()
        .map_err(|err| Error::Download {
            url: url.clone(),
            message: err.to_string(),
        })?;

    let mut bytes = Vec::new();
    response
        .into_reader()
        .read_to_end(&mut bytes)
        .map_err(|source| Error::Io {
            path: path.clone(),
            source,
        })?;
    let image = image::load_from_memory(&bytes)?;

    fs::create_dir_all(cache_dir).map_err(|source| Error::Io {
        path: cache_dir.to_path_buf(),
        source,
    })?;
    let temp_path = path.with_extension("jpg.tmp");
    fs::write(&temp_path, bytes).map_err(|source| Error::Io {
        path: temp_path.clone(),
        source,
    })?;
    fs::rename(&temp_path, &path).map_err(|source| Error::Io { path, source })?;

    Ok(image)
}

fn worker(cache_dir: &Path, requests: &Receiver<Request>, responses: &Sender<Response>) {
    while let Ok(mut request) = requests.recv() {
        while let Ok(newer) = requests.try_recv() {
            request = newer;
        }
        let result = load_thumbnail(cache_dir, &request.video_id).map_err(|err| err.to_string());
        if responses
            .send(Response {
                video_id: request.video_id,
                result,
            })
            .is_err()
        {
            break;
        }
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::io::Cursor;

    use image::{DynamicImage, ImageFormat, Rgb, RgbImage};

    use super::{cache_path, in_zellij, load_thumbnail, thumbnail_url, Error, Thumbnails};

    #[test]
    fn show_reports_preview_state_changes() {
        use ratatui_image::picker::Picker;

        use crate::models::Video;

        let mut thumbnails = Thumbnails::new(
            std::env::temp_dir().join("elb-yt-playlist-tui-unused-cache"),
            Picker::halfblocks(),
        )
        .expect("start thumbnail loader");
        let video = Video {
            id: "../invalid".to_owned(),
            title: "Invalid id".to_owned(),
            channel: String::new(),
            channel_id: None,
            duration_seconds: None,
            position: 0,
            available: true,
        };

        assert!(!thumbnails.show(None));
        assert!(thumbnails.show(Some(&video)));
        assert!(!thumbnails.show(Some(&video)));
        assert!(thumbnails.show(None));
        assert!(!thumbnails.show(None));
    }

    #[test]
    fn detects_zellij_environment() {
        assert!(in_zellij(true, false));
        assert!(in_zellij(false, true));
        assert!(!in_zellij(false, false));
    }

    #[test]
    fn builds_thumbnail_url() {
        assert_eq!(
            thumbnail_url("dQw4w9WgXcQ"),
            "https://i.ytimg.com/vi/dQw4w9WgXcQ/mqdefault.jpg"
        );
    }

    #[test]
    fn cache_path_rejects_invalid_video_ids() {
        let cache_dir = std::env::temp_dir();
        for video_id in ["", "../evil", "a/b", "a.b", "a b"] {
            let err =
                cache_path(&cache_dir, video_id).expect_err("invalid video id should be rejected");
            assert!(matches!(err, Error::InvalidVideoId(_)));
        }
        assert_eq!(
            cache_path(&cache_dir, "dQw4w9WgXcQ").expect("valid id should map to a cache path"),
            cache_dir.join("dQw4w9WgXcQ.jpg")
        );
    }

    #[test]
    fn loads_thumbnail_from_cache_without_network() {
        let cache_dir =
            std::env::temp_dir().join(format!("elb-yt-playlist-tui-test-{}", std::process::id()));
        if cache_dir.exists() {
            fs::remove_dir_all(&cache_dir).expect("clean previous test cache");
        }
        fs::create_dir_all(&cache_dir).expect("create cache dir");

        let image = DynamicImage::ImageRgb8(RgbImage::from_pixel(2, 2, Rgb([255, 0, 0])));
        let mut encoded = Cursor::new(Vec::new());
        image
            .write_to(&mut encoded, ImageFormat::Jpeg)
            .expect("encode test jpeg");
        let path = cache_path(&cache_dir, "cachedvideo").expect("cache path");
        fs::write(&path, encoded.into_inner()).expect("write cached thumbnail");

        let loaded = load_thumbnail(&cache_dir, "cachedvideo").expect("load cached thumbnail");
        assert_eq!((loaded.width(), loaded.height()), (2, 2));

        fs::remove_dir_all(&cache_dir).expect("clean test cache");
    }
}
