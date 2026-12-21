# Tim's Working State

> This file is maintained by Tim at the end of each session.
> It's a snapshot, not a log. Overwrite entirely each session.

## Current focus

**rust-08c: static Linux builds (musl) for x86-64 and ARM.** In review: branch `feat/rust-08c-static-linux`. rust-08b
(#86, #87) is merged and rehearsed. After rust-08c is merged, Vashira rehearses again; then rust-08d, the container image.

## This session (2026-12-21)

- `release.yml`: three build rows (musl ×2, Mac); `TARGETS` once for gather and publish.
- `try.sh`: a static check (readelf) and an empty-root check (chroot), required in the workflow.
- Measured in an arm64 container: musl ARM about 30% slower to build 300 tales (0.28 s against 0.21 s). Its archive is
  4,793,541 bytes against gnu's 4,773,520.

## Next

Merlin's review of rust-08c, then the rehearsal. rust-05e is pending.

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
