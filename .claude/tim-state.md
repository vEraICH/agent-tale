# Tim's Working State

> This file is maintained by Tim at the end of each session.
> It's a snapshot, not a log. Overwrite entirely each session.

## Current focus

**rust-07b: the remote door listens.** In review: branch `feat/rust-07b-remote-door` (from the trial branch, with
`develop` merged). Draft #96 is closed for it. Next: rust-07c, sign-in with GitHub.

## This session (2026-12-22)

- `crates/agent-tale-mcp/src/remote.rs`: settings, limits, the `who()` seam, the server, `--remote-check`.
- `tests/remote.rs` (17) and unit tests in `remote.rs` (13); `try.sh` runs the remote check and the remote door in the
  empty root. 663 tests.
- Merlin's review of #98: fixed the `JoinSet` that was never joined (memory), and strangers spending the shared rate
  (refused-for-where-it-comes-from is not counted; outside the ranges has its own count).

## Next

Merlin's second look at #98; then rust-07c. Open for Vashira: strangers can still hold all 64 connection places
(no proxy); not fixed, written in `docs/door.md`.

## Good to know

- For real download tests, use a real Chrome tab and a fresh port each time; watch the server's log.
- Headless Chrome won't screenshot with scriptEnabled=false here: serve a copy without the script line instead.
- A sandboxed frame (`sandbox="allow-scripts"`) refuses localStorage: a way to test "storage refused".
- No macros in minijinja here; use includes and `{% set %}…{% endset %}`.
- To measure what a phone downloads, use a popup opened by a real click (`window.open` with a 390 width) on a fresh
  port. An iframe fetches lazy images that aren't displayed, and the tab's window won't go below 1280 here.
- minijinja is built without `adjacent_loop_items`: no `loop.previtem`; use `namespace()`.
- To prove a stylesheet move changes nothing: headless screenshots of every page before and after; identical PNG
  bytes. One shot can differ by timing: retake it before believing it.
- Headless Claude Code (`claude -p`) offers no MCP prompts as slash commands: send the prompt's text as the first
  message. `--strict-mcp-config --mcp-config <file> --tools "" --setting-sources ""` gives a session with only the door.
- macOS `/bin/bash` is 3.2 (no `mapfile`); use `LC_ALL=C sort` for byte order. Docker Desktop cannot mount the
  scratchpad: mount a folder under the repo's `target/` instead.
- To try Linux things here: the arm64 image `rust:1.100.1-bookworm` (pulled with Vashira's leave, 21 Dec). Mount the
  repo and `~/.cargo/registry` read-only, copy the registry into the container, and build to `CARGO_TARGET_DIR=/build`.
  `cargo --offline` then needs nothing from crates.io.
- Docker here is colima: mount only folders under the home folder (use `CARGO_TARGET_TMPDIR` or `target/`), and ask
  Docker for its chip (`docker info --format '{{.Architecture}}'`), not `uname -m`.
