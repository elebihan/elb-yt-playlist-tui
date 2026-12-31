# elb-yt-playlist-tui

Terminal UI to search a YouTube playlist (Watch Later or any playlist `yt-dlp` can read) and play
videos with `mpv`. Playlists can be fetched live with `yt-dlp` or imported from an offline yt-dlp
JSON export.

## Prerequisites

- Rust toolchain
- `mpv` and `yt-dlp` on `PATH` (`yt-dlp` fetches live playlists and lets `mpv` stream YouTube URLs)
- A browser signed in to YouTube (for Watch Later or private playlists via
  `--cookies-from-browser`, or a Netscape `cookies.txt` for offline exports)

## Run

```bash
# Start with the playlist picker and choose Watch Later
cargo run -- --cookies-from-browser firefox

# Fetch any playlist live with yt-dlp
cargo run -- "https://www.youtube.com/playlist?list=PL..."

# Watch Later or other private playlists using browser cookies
cargo run -- --cookies-from-browser firefox \
  "https://www.youtube.com/playlist?list=WL"

# Import an offline yt-dlp JSON export
yt-dlp --ignore-config --flat-playlist -J --cookies cookies.txt \
  "https://www.youtube.com/playlist?list=WL" > wl.json
cargo run -- --import wl.json

# or read yt-dlp JSON from stdin
yt-dlp --ignore-config --flat-playlist -J --cookies cookies.txt \
  "https://www.youtube.com/playlist?list=WL" | cargo run
```

`--cookies-from-browser` overrides `[yt_dlp] cookies_from_browser` from the config file.
`yt-dlp` does not read browser cookies automatically; Watch Later and private playlists require
this option (or the config setting). With no URL or `--import`, the TUI starts with the playlist
picker open; it lists the built-in **Watch Later**, **History**, and **Liked videos** playlists.
Loaded playlists are cached in memory for the current session and on disk under
`$XDG_CACHE_HOME/elb-yt-playlist-tui/playlists/` (or `~/.cache/...`) so switching back to a source
is instant, even across restarts. Disk entries are reused without calling `yt-dlp` for 15 minutes;
after that they are refreshed on the next load, falling back to the stale cache if `yt-dlp` fails.
On Unix, the playlist cache directory is created with mode `0700` and cache files with `0600`.
Press `r` in results mode to force-sync the current picker source, bypassing memory and disk caches
while preserving your query, sort order, and selection where possible. Sync is only available for
picker-loaded playlists; one-off CLI URLs and imported JSON files have no tracked picker source.

## Thumbnail preview

When the terminal is tall enough, a bottom panel below the results shows the selected video's
info on the left and a centered 16:9 thumbnail preview on the right. Thumbnails are downloaded in
the background from
`i.ytimg.com` and cached under `$XDG_CACHE_HOME/elb-yt-playlist-tui/thumbnails/` (or `~/.cache/...`).
Unicode half-block rendering is used by default so thumbnails display in any terminal; enable
terminal graphics in the config if desired.

Inside Zellij, `protocol = "auto"` falls back to half-blocks (current Zellij versions do not
support the Kitty unicode-placeholder mode used by ratatui-image, and Sixel may not work through
Ghostty/Zellij). Keep `halfblocks`, or use an explicit protocol if your setup supports it.

## Keys

Starts in **search mode** (typing filters live):

| Key | Action |
|---|---|
| `Up` / `Down`, `PageUp` / `PageDown`, `Home` / `End` | Move selection |
| `Enter` | Play selected video in `mpv` |
| `Esc` | Clear query, then switch to results mode |
| `Tab` | Switch to results mode |
| `Ctrl+C` | Quit |

In **results mode**:

| Key | Action |
|---|---|
| `j` / `k`, `g` / `G`, arrows | Move selection |
| `Enter` | Play in `mpv` |
| `o` | Open in browser |
| `c` | Copy URL (OSC 52) |
| `s` | Cycle sort: playlist order → duration ascending → duration descending |
| `p` | Open playlist picker (`j`/`k`, `Enter`, `Esc`) |
| `/` or `i` | Focus search |
| `r` | Sync current picker source from `yt-dlp`, bypassing caches |
| `?` | Help overlay |
| `q` / `Ctrl+C` | Quit |

## Config

Optional TOML config at `~/.config/elb-yt-playlist-tui/config.toml`, or pass `--config <path>`:

```toml
[player]
command = "mpv"
args = []

[browser]
command = "xdg-open"

[thumbnail]
protocol = "halfblocks" # halfblocks (default), auto, kitty, sixel, iterm2

[yt_dlp]
command = "yt-dlp"
args = []
cookies_from_browser = "firefox" # optional, e.g. "firefox", "chrome", "firefox:default"
```

## Exit codes

| Code | Meaning |
|---|---|
| 0 | Success |
| 1 | Runtime/config/terminal/external-command error (including `yt-dlp` failures) |
| 2 | CLI usage error |
| 3 | Import file missing, malformed JSON, unsupported schema, or not a yt-dlp playlist JSON |

## Contributing

See [docs/HACKING.md](docs/HACKING.md) for development workflow, coding style, testing, and
contribution guidelines, and [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) for system design,
module responsibilities, and runtime contracts.

## License

See [LICENSE](./LICENSE).
