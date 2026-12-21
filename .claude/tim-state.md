# Tim's Working State

> This file is maintained by Tim at the end of each session.
> It's a snapshot, not a log. Overwrite entirely each session.

## Current focus

**rust-09e: `agent-tale new`, and `modern`'s own stylesheet.** In review: branch `feat/rust-09e-new`, pull request
into `develop`. rust-09d (#81) is merged.

## This session (2026-12-21)

- `crates/agent-tale/src/new.rs`: `new`, parsed by hand; files composed, checked by the core, then written with
  `create_new`. Tests: `crates/agent-tale/tests/new.rs`; the door after `new` in `door_over_mcp.rs`.
- `modern`'s values and own rules moved to `assets/style-modern/fonts.css`, scoped `:where(...)`.

## Next

After 09e: the tests move off Front desk (its own task, after rust-16b).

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
