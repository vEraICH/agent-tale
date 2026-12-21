# Tim's Working State

> This file is maintained by Tim at the end of each session.
> It's a snapshot, not a log. Overwrite entirely each session.

## Current focus

**rust-08e: release day made safe.** In review: branch `feat/rust-08e-release-day`, to be merged with a merge commit
(it holds `main`'s #90). rust-08d (#89, #91) is merged and rehearsed.

## This session (2026-12-21)

- `summary` jobs (no permission) in `release.yml` and `image.yml`; `tools/image/latest.sh`; the public check in `push`.
- `tools/release/verify-published.sh` (stand-in folder for tests: `VERIFY_STAND_IN`); `docs/release-checklist.md`.
- 636 tests.

## Next

Merlin's review; then release day for 0.2.0, by `docs/release-checklist.md`.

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
