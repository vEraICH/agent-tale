# Tim's Working State

> This file is maintained by Tim at the end of each session.
> It's a snapshot, not a log. Overwrite entirely each session.

## Current focus

**rust-08d: the container image.** In review: branch `feat/rust-08d-container-image`. rust-08c (#88) is merged and
rehearsed. After rust-08d is merged, Vashira rehearses the image from a Release rehearsal's run; the first real push
makes a private package he makes public by hand.

## This session (2026-12-21)

- `.github/workflows/image.yml` (fetch, build ×2, push), `tools/image/Dockerfile`, `build.sh`, `try.sh`; tests in
  `crates/agent-tale/tests/image.rs`. 632 tests.
- The ARM image, from the rust-08c rehearsal's archive: 5,009,701 bytes; the same digest twice.

## Next

Merlin's review of rust-08d. Then 0.2.0's release. rust-05e is pending.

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
