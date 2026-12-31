# Architecture

## Overview

`elb-yt-playlists-tui` is a Rust terminal UI (ratatui) to search a YouTube playlist (Watch Later
or any playlist `yt-dlp` can read) and play videos with `mpv`.

- **Current implementation scope:** offline import of a yt-dlp playlist JSON export and live
  fetching through the external `yt-dlp` command (optionally reading cookies from a browser).
  Other export formats, OAuth, the official YouTube Data API, and playlist modification are not
  implemented yet.
- Input comes from a playlist URL (fetched with `yt-dlp`), from `--import <path>`, or from stdin
  when `--import` is omitted. With no input arguments on a terminal, the TUI opens the playlist
  picker (currently built-in **Watch Later**, **History**, and **Liked videos** entries; other
  predefined playlists come later).
- User-facing usage, keybindings, config, and exit codes are documented in `README.md`.

## Module Map

Keep the UI event/state logic separate from terminal rendering and external process execution.

| File | Responsibility |
|---|---|
| `src/main.rs` | Entry point, exit-code mapping, input loading (yt-dlp provider/file/stdin/picker), terminal lifecycle, event loop, dispatching `Action`s |
| `src/cli.rs` | `clap` CLI definition (`URL`, `--import`, `--config`, `--cookies-from-browser`), input reading (`Cli::input`), `Error` variants for exit code 2/3 |
| `src/config.rs` | TOML config (`[player]`, `[browser]`, `[thumbnail]`, `[yt_dlp]`), XDG user config lookup, `Error` |
| `src/import.rs` | Tolerant parser/mapper for `yt-dlp -J --flat-playlist` playlist JSON, `Error` |
| `src/models.rs` | `Playlist`, `Video`, watch URL and duration formatting |
| `src/search.rs` | Precomputed lowercase `SearchIndex`, token matching and ranking tiers |
| `src/app.rs` | Application state, focus mode, key handling, selection, sorting, `Action` enum |
| `src/ui.rs` | Pure ratatui rendering (`draw`) of search bar, results, status line, help overlay |
| `src/player.rs` | External commands: `mpv` playback, browser opener, OSC 52 copy, `Error` |
| `src/thumbnail.rs` | Background thumbnail download/cache, ratatui-image protocol state, `Error` |
| `src/playlist_cache.rs` | Disk cache for fetched playlist JSON (15-minute freshness window), `Error` |
| `src/terminal.rs` | Crossterm/ratatui init, restore, suspend/resume around `mpv` |
| `src/yt_dlp.rs` | Live playlist fetch via external `yt-dlp` command, background playlist loader, `Error` |
| `src/sources.rs` | Built-in playlist sources shown in the playlist picker |

Data flow: URL -> `yt_dlp::fetch_json` (or JSON file/stdin) -> `import::parse_yt_dlp_playlist` ->
`Playlist` -> `SearchIndex`/`App` -> `ui::draw` -> `App::handle_key` returns `Action` ->
`main` dispatches to `player`/terminal.

## TUI & Runtime Architecture

- Use **ratatui** (`crossterm` backend) for all drawing/input; never hand-roll escape sequences.
- The bottom panel shows selected video info on the left and a centered 16:9 thumbnail preview
  on the right, using half-blocks by default (`[thumbnail] protocol = "auto"|"kitty"|"sixel"
  |"iterm2"` opts into graphics protocols).
- Start in **Search** focus. `Esc` clears the query, then moves focus to **Results**; `Tab` also
  moves to Results. In Search focus printable keys edit the query, so `q` types `q`.
- In **Results** focus: `j/k`, `g/G`, arrows/Page keys move; `Enter` plays via `mpv`; `o` opens
  browser; `c` copies URL (OSC 52); `s` cycles playlist/duration sort; `p` opens the playlist
  picker (`j/k`, `Enter`, `Esc`); `r` force-syncs the current picker source; `/` or `i` focuses
  Search; `?` toggles help; `q` quits.
- `Ctrl+C` quits from any mode/focus.
- `App::handle_key` returns an `Action`; rendering in `ui::draw` must not mutate domain state.
  Key handling and state transitions must be testable without a real terminal.
- Playing / opening a browser must suspend the TUI, run the external command attached to the
  terminal, then restore and redraw; failures are reported in the status line and keep state.
- `mpv` uses `yt-dlp` internally for YouTube URLs; `yt-dlp` must be available on `PATH`.
- `Config::load` priority: explicit `--config` > user config at
  `~/.config/elb-yt-playlist-tui/config.toml` > built-in defaults. No environment overrides yet.

## Playlist Providers, Picker, Cache, and Sync

- Built-in picker sources live in `src/sources.rs`; selecting one fetches it with `yt-dlp` in a
  background loader so the UI stays responsive.
- Loaded playlists are cached in memory for the current session and on disk under the XDG cache
  directory with a 15-minute freshness window; stale cache is used as a fallback when a refresh
  fails. Failures are not cached. On Unix, the cache directory and files are restricted to the
  current user (`0700`/`0600`).
- `r` bypasses both caches for the current picker source and preserves query, sort, and selected
  video where possible.
- External commands are never invoked through a shell; arguments are passed directly via
  `std::process::Command`.

## Exit Codes & Output Contract

- `0`: success; `1`: runtime/config/terminal/external-command error (including `yt-dlp` execution
  failures); `2`: CLI usage error; `3`: import file missing, malformed JSON, unsupported schema,
  or not a yt-dlp playlist JSON.
- Data/program output goes to stdout; error messages go to stderr.
- Never log cookie/token values or secrets. `yt-dlp` reads browser cookies directly when
  `--cookies-from-browser` is configured; never print or pass them through a shell.

## Security & Robustness Invariants

- Never invoke external tools through a shell (`sh -c` / `cmd /C`); always pass arguments
  directly via `std::process::Command`.
- yt-dlp JSON is an unstable, external format: keep parsing tolerant; skip malformed entries
  rather than failing an entire playlist import.
- Avoid panics on user input, malformed JSON, empty playlists, or unavailable videos; surface
  errors in the status line or via exit codes.
