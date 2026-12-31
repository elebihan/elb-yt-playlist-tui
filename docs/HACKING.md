# Hacking on elb-yt-playlists-tui

For system design, module responsibilities, TUI/runtime contracts, caching/sync behavior, exit
codes, and security invariants, see [ARCHITECTURE.md](ARCHITECTURE.md).

## Build, Test, and Development Commands
- Build: `cargo build` (debug) or `cargo build --release`.
- Run: `cargo run` (opens playlist picker), `cargo run -- <URL>`, `cargo run -- --import wl.json`,
  or pipe yt-dlp JSON on stdin.
- Format: `cargo fmt --all` (check: `cargo fmt --all -- --check`).
- Lint (pedantic): `cargo clippy --all-targets -- -D warnings` — must be warning-free.
- Test: `cargo test`.
- Pre-commit hooks: see `prek.toml` (trailing whitespace, EOF, `taplo fmt --check`,
  `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`).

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
- PRs should describe what/why/how, list required external tools (`yt-dlp`, `mpv`, browser
  opener), and include sample JSON/CLI output when changing CLI behavior.
- Before opening or merging a PR: `cargo fmt --all -- --check`,
  `cargo clippy --all-targets -- -D warnings`, and `cargo test` must pass.

## Contributor Security Practices
- Never log cookie/token values or secrets in code, status messages, or error output.
- Keep automated tests offline; do not add live network or real external-tool calls.
- Follow the runtime security and robustness invariants in
  [ARCHITECTURE.md](ARCHITECTURE.md), especially direct `Command` arguments and tolerant,
  panic-free handling of external input.
