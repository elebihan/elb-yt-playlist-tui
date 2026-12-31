# Repository Guidelines

## Project Overview

`elb-yt-playlists-tui` is a Rust terminal UI (ratatui) to search a YouTube playlist (Watch Later
or any playlist `yt-dlp` can read) and play videos with `mpv`.

- **Current implementation scope:** offline import of a yt-dlp playlist JSON export and live
  fetching through the external `yt-dlp` command (optionally reading cookies from a browser).
  Other export formats, OAuth, the official YouTube Data API, and playlist modification are not
  implemented yet. Do not add them piecemeal without updating the spec and tests.
- Input comes from a playlist URL (fetched with `yt-dlp`), from `--import <path>`, or from stdin
  when `--import` is omitted. With no input arguments on a terminal, the TUI opens the playlist
  picker (currently built-in **Watch Later**, **History**, and **Liked videos** entries;
  other predefined playlists come later):
  ```bash
  cargo run -- --cookies-from-browser firefox
  cargo run -- --cookies-from-browser firefox \
    "https://www.youtube.com/playlist?list=WL"
  yt-dlp --ignore-config --flat-playlist -J --cookies cookies.txt \
    "https://www.youtube.com/playlist?list=WL" > wl.json
  cargo run -- --import wl.json
  ```
- User-facing usage, keybindings, config, and exit codes are documented in `README.md`.

## Build, Test, and Development Commands
- Build: `cargo build` (debug) or `cargo build --release`.
- Run: `cargo run` (opens playlist picker), `cargo run -- <URL>`, `cargo run -- --import wl.json`,
  or pipe yt-dlp JSON on stdin.
- Format: `cargo fmt --all` (check: `cargo fmt --all -- --check`).
- Lint (pedantic): `cargo clippy --all-targets -- -D warnings` — must be warning-free.
- Test: `cargo test`.
- Pre-commit hooks: see `prek.toml` (trailing whitespace, EOF, `taplo fmt --check`,
  `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`).

## Architecture & Module Map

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

## Coding Style & Naming Conventions
- **Formatting:** `rustfmt` defaults (4-space indent, no tabs).
- **Modules:** Never use `mod.rs`; use `foo.rs` + `foo/`.
- **Naming:**
  - `snake_case` for functions, variables, and modules; `PascalCase` for types; `SCREAMING_SNAKE_CASE` for constants.
  - Read-only accessors have **no** `get_` prefix (use `fn title()`, not `fn get_title()`).
  - Conversion methods follow Rust conventions: `as_` (cheap borrow), `to_` (expensive), `into_` (takes ownership).
  - **Avoid stuttering:** do not repeat a module's name in its items — use `import::Error` (not `import::ImportError`), `player::Error` (not `player::PlayerError`), `config::Error` (not `config::ConfigError`). The module path already supplies context.
- **Lifetimes:** Use meaningful lifetime names (e.g., `'ctx`, `'input`), not single-letter `'a` when context matters.
- **Error handling:**
  - Internal library errors use `core::Error` via `thiserror`.
  - CLI/binary layer returns `anyhow::Result<T>` with `.context(...)`.
  - Do not use `.unwrap()` in production code; use `.expect("reason")` only when the invariant is mathematically guaranteed.
  - Preserve error sources with `thiserror` (`#[from]` / `#[source]`) and small constructors instead of repeating error literals.
- **Clippy:** Configure pedantic lints in `Cargo.toml`:
  ```toml
  [lints.clippy]
  pedantic = { level = "deny", priority = -1 }
  missing_errors_doc = "allow"
  indexing_slicing = "warn"
  panic = "warn"
  unwrap_used = "warn"
  ```
  Prefer fixing lints over blanket `#[allow(...)]` attributes.

### License & File Headers
- Project license is MIT (declared in `Cargo.toml`).
- Every Rust source file under `src/` and `tests/` must start with:
  ```rust
  //
  // This file is part of elb-yt-playlists-tui
  //
  // SPDX-FileCopyrightText: Copyright © 2026 Eric Le Bihan
  //
  // SPDX-License-Identifier: MIT
  //
  ```

## Idiomatic Rust Conventions
- Prefer standard conversion traits (`From`, `TryFrom`, `FromStr`) over ad-hoc parse helpers; parse config/environment values with `.parse()`.
- Keep plain data as structs with `Default`; avoid builders unless a type has many optional fields or construction invariants. Validate options with a dedicated `validate()` method.
- Return `Cow<'_, Path>` (or other borrowed data) when a helper may either borrow configuration or fall back to a default, instead of cloning.
- Pass closed-set enums (e.g., `Tool`) rather than loose strings.
- Preserve error sources with `thiserror` (`#[from]` / `#[source]`) and small constructors like `Error::io(path, source)` instead of repeating error literals.
- Prefer standard-library helpers and crate APIs over manual loops.

## TUI & Runtime Conventions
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
- Playlists loaded through the picker are cached in memory for the current session and on disk
  under the XDG cache directory with a 15-minute freshness window; stale cache is used as a
  fallback when a refresh fails. Failures are not cached. `r` bypasses both caches for the
  current picker source and preserves query, sort, and selected video where possible.
- `Ctrl+C` quits from any mode/focus.
- `App::handle_key` returns an `Action`; rendering in `ui::draw` must not mutate domain state.
  Key handling and state transitions must be testable without a real terminal.
- Playing / opening a browser must suspend the TUI, run the external command attached to the
  terminal, then restore and redraw; failures are reported in the status line and keep state.
- Never invoke external tools through a shell; always pass arguments directly via
  `std::process::Command`.
- `mpv` uses `yt-dlp` internally for YouTube URLs; `yt-dlp` must be available on `PATH`.
- `Config::load` priority: explicit `--config` > user config at
  `~/.config/elb-yt-playlist-tui/config.toml` > built-in defaults. No environment overrides yet.

## Exit Codes & Output Conventions
- `0`: success; `1`: runtime/config/terminal/external-command error (including `yt-dlp` execution
  failures); `2`: CLI usage error; `3`: import file missing, malformed JSON, unsupported schema,
  or not a yt-dlp playlist JSON.
- Data/program output goes to stdout; error messages go to stderr.
- Never log cookie/token values or secrets. `yt-dlp` reads browser cookies directly when
  `--cookies-from-browser` is configured; never print or pass them through a shell.

## Testing Guidelines
- Use Rust's built-in test harness (`cargo test`).
- Place small unit tests inline (`#[cfg(test)] mod tests`) and end-to-end tests under `tests/`.
- Current tests cover: tolerant yt-dlp JSON parsing (null/malformed/private entries,
  `playlist_index` sorting, rejection of unsupported/single-video/malformed input), search matching
  and ranking tiers, config parsing, yt-dlp/player command construction, playlist disk cache
  read/write/TTL behavior, OSC 52 encoding, thumbnail URL and cache handling, and app key handling
  (focus, selection, picker, unavailable videos, quit).
- Thumbnail tests must stay offline: exercise cached-file decoding, URL construction, and cache
  path validation; never hit `i.ytimg.com` in automated tests.
- Keep tests offline and deterministic; no live network or real `mpv`/`yt-dlp`/browser calls.
- When adding a new JSON shape or parser branch, add a small inline fixture test for valid,
  minimal, and rejected inputs.

## Commit & Pull Request Guidelines
- Follow Conventional Commits (`feat:`, `fix:`, `refactor:`, `docs:`, `test:`, `chore:`) and
  keep commits small and scoped to the active feature branch.
- Wrap commit message bodies to 80 characters; keep the subject concise and trailers on their own
  lines.
- Every commit created with an AI agent must include an `Assisted-by:` trailer naming the agent
  and model used (e.g., `Assisted-by: pi (provider/model-name)`).
- PRs should describe what/why/how, list required external tools (`yt-dlp`, `mpv`, browser
  opener), and include sample JSON/CLI output when changing CLI behavior.
- Before opening or merging a PR: `cargo fmt --all -- --check`,
  `cargo clippy --all-targets -- -D warnings`, and `cargo test` must pass.

## Security & Robustness Tips
- Never invoke external tools through a shell (`sh -c` / `cmd /C`); always pass arguments directly via `std::process::Command`.
- yt-dlp JSON is an unstable, external format: keep parsing tolerant; skip malformed entries
  rather than failing an entire playlist import.
- Avoid panics on user input, malformed JSON, empty playlists, or unavailable videos; surface
  errors in the status line or via exit codes.

## Agent-Specific Instructions
- Keep changes minimal, focused, and scoped to the active feature branch.
- Do not add OAuth, the official YouTube API, other export formats, or playlist writing yet
  unless requested; live fetching uses the external `yt-dlp` command and offline JSON import
  remains supported.
- After changes, run `cargo fmt --all`, `cargo clippy --all-targets -- -D warnings`, and
  `cargo test`.
