# Tim's Working State

> This file is maintained by Tim at the end of each session.
> It's a snapshot, not a log. Overwrite entirely each session.

## Current focus

**rust-08b: the macOS release, with a rehearsal.** In review: branch `feat/rust-08b-macos-release`, pull request
into `develop`. rust-05f (#85) is merged. After it is merged, Vashira runs a rehearsal from `develop`; Merlin checks
its artifacts.

## This session (2026-12-21)

- `.github/workflows/release.yml`: `build` is a matrix (ubuntu-latest, macos-15); new `gather`; `publish` skipped in
  a rehearsal. `tools/release/try.sh` and `gather.sh` are new; `check.sh` takes `REHEARSAL`; `pack.sh` is
  repeatable with bsdtar.
- Tests in `crates/agent-tale/tests/release.rs`; 627 in all.

## Next

Merlin approved rust-08b after three changes (Linux runner pinned to ubuntu-24.04; try.sh prints the oldest macOS, 11.0; ROADMAP bullet). Then Vashira's rehearsal from develop with 0.1.0. rust-05e is pending. 08c (static Linux) and 08d (container) later.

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
