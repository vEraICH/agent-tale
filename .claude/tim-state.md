# Tim's Working State

> This file is maintained by Tim at the end of each session.
> It's a snapshot, not a log. Overwrite entirely each session.

## Current focus

**0.2.0, part 3: rust-09b**: files that go with a choice (D44), a tale's cover, and dark mode in `modern`. In
review: branch `feat/rust-09b-dark-cover-assets`, pull request into `develop`.

## This session (2026-12-20)

- `assets:` on a choice (core `theme_file.rs`; render `Theme::published_assets`, `unpublished_addresses`; `inspect`
  reads every address attribute, `url()` and `@import "…"`).
- `cover` and `coverAlt` in the frontmatter; the file check is in core `journal::read`; templates get `cover` on
  every row.
- Dark values; `assets/mode.js` (key `agent-tale-mode`); the control in the footer, hidden until the script shows
  it; the spotlight's four images.
- Tale titles in lists: the link is 44 px through padding and a matching negative margin.

## Open (asked in the pull request)

1. The door and `cover`: the door writes a fixed set of fields. Adding cover means new fields in `NewTale` and the
   MCP schema. I stopped before changing it.
2. In a 4000 px tall frame, Chrome fetched all four spotlight pictures. A normal window fetches only one.

## Next

09c: `news` and `diary`, after Merlin's brief and font sources.

## Good to know

- For real download tests, use a real Chrome tab and a fresh port each time; watch the server's log.
- Headless Chrome won't screenshot with scriptEnabled=false here: serve a copy without the script line instead.
- A sandboxed frame (`sandbox="allow-scripts"`) refuses localStorage: a way to test "storage refused".
- No macros in minijinja here; use includes and `{% set %}…{% endset %}`.
