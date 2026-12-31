# Agent Guidelines

Read [docs/HACKING.md](docs/HACKING.md) before making changes. It contains the shared project
overview, architecture, build/test commands, coding style, TUI/runtime conventions, exit codes,
testing guidelines, commit/PR guidelines, and security/robustness guidance for human
contributors and agents.

## Agent-Specific Instructions
- Keep changes minimal, focused, and scoped to the active feature branch.
- Do not add OAuth, the official YouTube API, other export formats, or playlist writing unless
  requested; live fetching uses the external `yt-dlp` command and offline JSON import remains
  supported.
- Every commit created with an AI agent must include an `Assisted-by:` trailer naming the agent
  and model used (e.g., `Assisted-by: pi (provider/model-name)`).
- After changes, run `cargo fmt --all`, `cargo clippy --all-targets -- -D warnings`, and
  `cargo test`.
