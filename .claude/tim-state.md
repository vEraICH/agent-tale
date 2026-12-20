# Tim's Working State

> This file is maintained by Tim at the end of each session.
> It's a snapshot, not a log. Overwrite entirely each session.

## Current focus

**rust-05d: a cover through the door.** In review: branch `feat/rust-05d-door-cover`, pull request into `develop`.
rust-09b (#78) is merged.

## This session (2026-12-20)

- `NewTale` and `Revise` gain `cover` and `cover_alt`; `Revise` gains `remove_cover`. `compose` writes them; `edit`
  sets them or drops their lines.
- `TaleRead.cover`: `None` for a withdrawn tale. MCP `read_tale` shows "Cover: …, described as: …" and a
  `cover` object.
- `Door::cover_problems`: the refusal, in words, for `check-tale` (new optional arguments `cover` and `cover_alt`).
- `docs/door.md`: "It adds no picture" beside "It writes only tales".

## Open

- Nothing asked. `list_tales` left without a cover, by choice (said in the pull request).

## Next

09c: `news` and `diary`, after Merlin's brief.

## Good to know

- For real download tests, use a real Chrome tab and a fresh port each time; watch the server's log.
- Headless Chrome won't screenshot with scriptEnabled=false here: serve a copy without the script line instead.
- A sandboxed frame (`sandbox="allow-scripts"`) refuses localStorage: a way to test "storage refused".
- No macros in minijinja here; use includes and `{% set %}…{% endset %}`.
