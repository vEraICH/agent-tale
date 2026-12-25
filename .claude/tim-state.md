# Tim's Working State

> This file is maintained by Tim at the end of each session.
> It's a snapshot, not a log. Overwrite entirely each session.

## Current focus

**rust-07d3: the door gives GitHub's tokens back** (D60). Branch `feat/rust-07d3-give-back`, PR into `develop`,
waiting for Merlin's review. Next: rust-07e (VRA Lab's door on Railway), after its brief.

## This session (2026-12-25)

- #103 (rust-07d2) and #104 merged.
- **A GitHub access token is an `Access`** (`remote/giveback.rs`): shared, never copied, given back when the last holder
  drops it. Hold the `Access` for as long as a call uses the token; never keep a clone of its `Secret`, and never store
  an `Access` in anything that outlives a call, the sign-in store apart.
- A refresh holds the old one while it asks, so that it is not sent once GitHub has stopped it.
- A test's own door is stopped by dropping `Live`; the harness's stand-in records each token given back (`given_back`).
- Not proven: anything against the real GitHub, this call included.

## From earlier sessions

- **The line to keep: the door cannot publish.** Writing functions in `github.rs` take only `TaleBranch` and
  `TalePath`, one function for each thing done. `writing_tests::Rig::only_allowed` is the exact list.
- `compose_again` cannot see a published tale that changed where the revision covers it: the remote door compares the
  file at the branch's base commit. Keep both.
- A title becomes a commit message: whatever GitHub reads in one (`[skip ci]` and its four kin) goes through
  `harmless` too.
- **Never write those bracketed words in a commit message or a pull request's description of your own:** the message of
  `b7687f6`, which described the fix, switched CI off on #103 (no check run at all). Say "the skip-CI phrases".
- Not proven: anything against the real GitHub, above all what it does with a word joiner after `@`, `#`, `<`.
- **VRA Lab's `agent-tale.yaml` still has `extra:`**: the engine in `develop` refuses it (rust-16), so a door built
  from `develop` cannot read or write the journal until it goes. Its theme also lacks `theme.yaml`.
- Run real data against new code: the fixtures passed where the real journal did not.
- The door has one thread for everyone: anything that reads or removes many files goes on a blocking thread.
- Tests must end when run as root (Merlin does): try with the Linux image, `--no-fail-fast` (it has no `jq`).
- CI's runner reads a journal at less than half this machine's speed, and a test's call gives up after 10 seconds: keep
  a slow test's journal no bigger than its check needs (`docker run --cpus 1` shows what is fragile).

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
- To compare two builds of the door: `git archive <branch>` into the scratchpad, build with its own target folder,
  run both on two ports and diff their answers.
- To sabotage safely: rsync the repo to the scratchpad, `cargo build -p agent-tale` there first, mutate the copy.
