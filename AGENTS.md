# Agent Guidelines

Read [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) for system design, module responsibilities,
runtime contracts, caching/sync behavior, and security invariants, and
[docs/HACKING.md](docs/HACKING.md) for development workflow, coding style, testing, and
contribution guidelines before making changes.

## Agent-Specific Instructions
- Keep changes minimal, focused, and scoped to the active feature branch.
- Do not add OAuth, the official YouTube API, other export formats, or playlist writing unless
  requested; live fetching uses the external `yt-dlp` command and offline JSON import remains
  supported.
- Every commit created with an AI agent must include an `Assisted-by:` trailer naming the agent
  and model used (e.g., `Assisted-by: pi (provider/model-name)`).
- After changes, run `cargo fmt --all`, `cargo clippy --all-targets -- -D warnings`, and
  `cargo test`.
