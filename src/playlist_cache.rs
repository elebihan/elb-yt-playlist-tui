//
// This file is part of elb-yt-playlists-tui
//
// SPDX-FileCopyrightText: Copyright © 2026 Eric Le Bihan
//
// SPDX-License-Identifier: MIT
//

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use directories::BaseDirs;
use thiserror::Error;

use crate::sources::PlaylistSource;

/// Freshness window for cached playlist JSON.
pub const TTL: Duration = Duration::from_mins(15);

#[derive(Debug, Error)]
pub enum Error {
    #[error("invalid playlist cache key: {0}")]
    InvalidKey(String),
    #[error("failed to access playlist cache {path}: {source}")]
    Io {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
}

pub struct Entry {
    pub json: String,
    pub fresh: bool,
}

pub fn default_cache_dir() -> PathBuf {
    BaseDirs::new().map_or_else(
        || {
            std::env::temp_dir()
                .join("elb-yt-playlist-tui")
                .join("playlists")
        },
        |dirs| {
            dirs.cache_dir()
                .join("elb-yt-playlist-tui")
                .join("playlists")
        },
    )
}

fn cache_path(cache_dir: &Path, source: PlaylistSource) -> Result<PathBuf, Error> {
    if source.key.is_empty()
        || !source.key.chars().all(|character| {
            character.is_ascii_alphanumeric() || character == '-' || character == '_'
        })
    {
        return Err(Error::InvalidKey(source.key.to_owned()));
    }
    Ok(cache_dir.join(format!("{}.json", source.key)))
}

/// Read a cached playlist JSON entry if present, marking whether it is still fresh.
pub fn read(
    cache_dir: &Path,
    source: PlaylistSource,
    ttl: Duration,
) -> Result<Option<Entry>, Error> {
    let path = cache_path(cache_dir, source)?;
    let metadata = match fs::metadata(&path) {
        Ok(metadata) => metadata,
        Err(source) if source.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(source) => return Err(Error::Io { path, source }),
    };
    let modified = metadata.modified().map_err(|source| Error::Io {
        path: path.clone(),
        source,
    })?;
    let age = SystemTime::now()
        .duration_since(modified)
        .unwrap_or(Duration::ZERO);
    let json = fs::read_to_string(&path).map_err(|source| Error::Io { path, source })?;
    Ok(Some(Entry {
        json,
        fresh: age < ttl,
    }))
}

#[cfg(unix)]
fn create_private_dir(path: &Path) -> io::Result<()> {
    use std::os::unix::fs::PermissionsExt;

    fs::create_dir_all(path)?;
    fs::set_permissions(path, fs::Permissions::from_mode(0o700))
}

#[cfg(not(unix))]
fn create_private_dir(path: &Path) -> io::Result<()> {
    fs::create_dir_all(path)
}

#[cfg(unix)]
fn write_private_file(path: &Path, contents: &str) -> io::Result<()> {
    use std::fs::OpenOptions;
    use std::io::Write;
    use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};

    let mut file = OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o600)
        .open(path)?;
    fs::set_permissions(path, fs::Permissions::from_mode(0o600))?;
    file.write_all(contents.as_bytes())
}

#[cfg(not(unix))]
fn write_private_file(path: &Path, contents: &str) -> io::Result<()> {
    fs::write(path, contents)
}

/// Atomically write cached playlist JSON for a source.
pub fn write(cache_dir: &Path, source: PlaylistSource, json: &str) -> Result<(), Error> {
    let path = cache_path(cache_dir, source)?;
    create_private_dir(cache_dir).map_err(|source| Error::Io {
        path: cache_dir.to_path_buf(),
        source,
    })?;
    let temp_path = path.with_extension("json.tmp");
    write_private_file(&temp_path, json).map_err(|source| Error::Io {
        path: temp_path.clone(),
        source,
    })?;
    fs::rename(&temp_path, &path).map_err(|source| Error::Io { path, source })?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::time::Duration;

    use super::{default_cache_dir, read, write, Error};
    use crate::sources::PlaylistSource;

    const SOURCE: PlaylistSource = PlaylistSource {
        name: "Test",
        key: "test_source",
        url: "https://example.test/playlist",
    };

    fn temp_dir() -> std::path::PathBuf {
        std::env::temp_dir().join(format!(
            "elb-yt-playlist-tui-cache-test-{}",
            std::process::id()
        ))
    }

    #[test]
    fn writes_and_reads_cached_playlist_json() {
        let cache_dir = temp_dir();
        if cache_dir.exists() {
            fs::remove_dir_all(&cache_dir).expect("clean previous test cache");
        }
        write(&cache_dir, SOURCE, r#"{"_type":"playlist","entries":[]}"#)
            .expect("write cache entry");

        let fresh = read(&cache_dir, SOURCE, Duration::from_secs(60))
            .expect("read cache")
            .expect("cache entry should exist");
        assert!(fresh.fresh);
        assert_eq!(fresh.json, r#"{"_type":"playlist","entries":[]}"#);

        let stale = read(&cache_dir, SOURCE, Duration::ZERO)
            .expect("read cache")
            .expect("cache entry should exist");
        assert!(!stale.fresh);

        fs::remove_dir_all(&cache_dir).expect("clean test cache");
    }

    #[cfg(unix)]
    #[test]
    fn restricts_cache_permissions() {
        use std::os::unix::fs::PermissionsExt;

        let cache_dir = temp_dir().join("permissions");
        if cache_dir.exists() {
            fs::remove_dir_all(&cache_dir).expect("clean previous test cache");
        }
        write(&cache_dir, SOURCE, "{}").expect("write cache entry");

        let dir_mode = fs::metadata(&cache_dir)
            .expect("cache dir metadata")
            .permissions()
            .mode()
            & 0o777;
        let file_mode = fs::metadata(cache_dir.join("test_source.json"))
            .expect("cache file metadata")
            .permissions()
            .mode()
            & 0o777;
        assert_eq!(dir_mode, 0o700);
        assert_eq!(file_mode, 0o600);

        fs::remove_dir_all(&cache_dir).expect("clean test cache");
    }

    #[test]
    fn missing_cache_entry_returns_none() {
        let cache_dir = temp_dir().join("missing");
        assert!(read(&cache_dir, SOURCE, Duration::from_secs(60))
            .expect("read missing cache")
            .is_none());
    }

    #[test]
    fn rejects_invalid_cache_keys_and_has_default_dir() {
        let cache_dir = temp_dir();
        let invalid = PlaylistSource {
            name: "Invalid",
            key: "../escape",
            url: "https://example.test/playlist",
        };
        let err = write(&cache_dir, invalid, "{}").expect_err("invalid key should be rejected");
        assert!(matches!(err, Error::InvalidKey(_)));
        assert!(default_cache_dir().ends_with("playlists"));
    }
}
