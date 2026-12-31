# elb-yt-playlist-tui

Terminal UI to search a **Watch Later** playlist exported from `yt-dlp` and play videos with
`mpv`. This initial scaffold only supports the offline yt-dlp JSON export (OAuth, live fetching, and
other export formats are not implemented yet).

## Prerequisites

- Rust toolchain
- `mpv` and `yt-dlp` on `PATH` for playback (`mpv` uses `yt-dlp` to stream YouTube URLs)
- A Netscape `cookies.txt` signed in to your YouTube account (for exporting Watch Later)

## Export Watch Later

```bash
yt-dlp --ignore-config --flat-playlist -J --cookies cookies.txt \
  "https://www.youtube.com/playlist?list=WL" > wl.json
```

## Run

```bash
cargo run -- --import wl.json

# or read from stdin
yt-dlp --ignore-config --flat-playlist -J --cookies cookies.txt \
  "https://www.youtube.com/playlist?list=WL" | cargo run
```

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
| `/` or `i` | Focus search |
| `r` | Sync (not available in this offline-only build) |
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
```

## Exit codes

| Code | Meaning |
|---|---|
| 0 | Success |
| 1 | Runtime/config/terminal error |
| 2 | CLI usage error |
| 3 | Import file missing, malformed, or not a yt-dlp playlist JSON |

## License

See [LICENSE](./LICENSE).
