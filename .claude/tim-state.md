# Tim's Working State

> This file is maintained by Tim at the end of each session.
> It's a snapshot, not a log. Overwrite entirely each session.

## Current focus

**rust-05f: the `assist-tale` prompt, and the door naming its author by name.** In review: branch
`feat/rust-05f-assist-tale`, pull request into `develop`. rust-09e (#83) is merged.

## This session (2026-12-21)

- `crates/agent-tale-mcp/src/prompts.rs`: `assist_tale`, `ASSIST_RULE`, `ASSISTED` (the fixed last line); `new-tale`
  points to it.
- `Mode.as_author` is a `Pinned { slug, name }`; prompts and instructions say the name; `show.rs` names revisers by
  name (`Names`).
- Tests in `door_over_mcp.rs`; 621 in all. After the review: `quoted` for a name in the door's own sentences; `model` left out in `assist-tale` and `tell-a-tale`.

## Next

Merlin's review of rust-05f. rust-05e is pending. The tests move off Front desk (its own task, after rust-16b).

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
