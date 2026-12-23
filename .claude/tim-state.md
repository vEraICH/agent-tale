# Tim's Working State

> This file is maintained by Tim at the end of each session.
> It's a snapshot, not a log. Overwrite entirely each session.

## Current focus

**rust-07c2: sign-in to the remote door.** In review: branch `feat/rust-07c2-signin`, from `develop` (with #99).
Reviewed twice: Merlin, and a second reviewer. Next: rust-07d, the tools.

## This session (2026-12-22)

- rust-07b fixes (#98) and rust-07c1 (#99) merged.
- rust-07c2: `seal.rs`, `wire.rs`, `apps.rs`, `github.rs`, `signin.rs` (codes, tokens), `remote/oauth.rs`,
  `remote/pages.rs`, `remote/signin_tests.rs` (stand-in GitHub). D55. Tried in real Chrome, not with real GitHub.
- The pages designed (same PR, #100): `remote/look.rs` and `look/sign-in.css`, design in `docs/design/sign-in/`.
  A theme changes the look, never the words. rust-07f: themes for these pages; Merlin designs first.
- Merlin's review of #100: 11 fixes and the font's limit, same PR. Counts by address take `Counted` (IPv6 by /64);
  a cookie per sign-in, two at most; the refresh token just replaced gets the same pair for 30 s.

## Next

Merlin looks at the fixes and merges. Then the first real sign-in (Vashira with Merlin), then the rust-07d brief.

## Good to know

- To run `try.sh`'s empty-root part: in the Linux image, build with `RUSTFLAGS="-C target-feature=+crt-static"` for
  `aarch64-unknown-linux-gnu` (and
  `--cfg getrandom_backend="linux_getrandom"`, or the remote door finds no randomness there: a static glibc falls back
  to `/dev/urandom`; musl, which we ship, does not), pack as `…-linux-musl` (`RELEASE_COMMIT` needs 40 hex digits), run as root.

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
- Chrome and the remote door: a temporary `#[ignore]` test serves doors and a stand-in GitHub; a Node script in the
  scratchpad is a TLS proxy and drives headless Chrome over its debugging protocol, with `--host-resolver-rules`
  mapping `door.example.com`, `github.test` and `claude.ai` to itself and all else to nothing (so no made-up code
  reaches the real claude.ai). It hears policy violations; the browser extension does not. Hold `github.test`'s
  replies to order two tabs' returns; a background tab draws no frames.
- To sabotage safely: rsync the repo to the scratchpad, `cargo build -p agent-tale` there first, mutate the copy.
