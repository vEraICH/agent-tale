# Tim's Working State

> This file is maintained by Tim at the end of each session.
> It's a snapshot, not a log. Overwrite entirely each session.

## Current focus

**rust-07c1: the groundwork for sign-in.** In review: branch `feat/rust-07c1-groundwork`, from `develop` (with #98).
Next: rust-07c2, the sign-in itself.

## This session (2026-12-22)

- rust-07b review fixes merged (#98).
- rust-07c1: `accounts.rs` (the setting), `signin.rs` (the store), `check.rs` (`--remote-check`); `remote.rs` has the
  account allowance, `who()` asks the store, no MCP sessions. `try.sh` lists `ghost:10137` (GitHub's stand-in, no
  person) and needed a race fixed.

## Next

Merlin's review of rust-07c1; then the rust-07c2 brief. `SignIns::add` is what 07c2 calls; remove its
`expect(dead_code)` then, on purpose.

## Good to know

- To run `try.sh`'s empty-root part: in the Linux image, build with `RUSTFLAGS="-C target-feature=+crt-static"` for
  `aarch64-unknown-linux-gnu`, pack as `…-linux-musl` (`RELEASE_COMMIT` needs 40 hex digits), run as root.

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
