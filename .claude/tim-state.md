# Tim's Working State

> This file is maintained by Tim at the end of each session.
> It's a snapshot, not a log. Overwrite entirely each session.

## Current focus

**rust-09d: the live map, and Thai.** In review: branch `feat/rust-09d-map-thai`, pull request into `develop`.
rust-09c (#80) is merged.

## This session (2026-12-21)

- Engine: `lang` on a tale (`eb40450`); D44 lists and shared folders (`48840a2`).
- Map: `templates/graph.html`, `assets/map.js`, `assets/map.css` (map page only).
- Thai: `assets/thai-anuphan/`, `assets/thai-plex/`; the `:lang(th)` block in `default.css`; faces in each
  style's stylesheet.
- The Working Draft: eight tales, one in Thai (`write-it-down-before-you-forget.md`).

## Open

- Asked in the pull request: see its section 8.

## Next

09e: `agent-tale new`, the documents, moving `modern` out of `default.css`.

## Good to know

- For real download tests, use a real Chrome tab and a fresh port each time; watch the server's log.
- Headless Chrome won't screenshot with scriptEnabled=false here: serve a copy without the script line instead.
- A sandboxed frame (`sandbox="allow-scripts"`) refuses localStorage: a way to test "storage refused".
- No macros in minijinja here; use includes and `{% set %}…{% endset %}`.
- To measure what a phone downloads, use a popup opened by a real click (`window.open` with a 390 width) on a fresh
  port. An iframe fetches lazy images that aren't displayed, and the tab's window won't go below 1280 here.
- minijinja is built without `adjacent_loop_items`: no `loop.previtem`; use `namespace()`.
