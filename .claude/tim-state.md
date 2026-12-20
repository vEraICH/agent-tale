# Tim's Working State

> This file is maintained by Tim at the end of each session.
> It's a snapshot, not a log. Overwrite entirely each session.

## Current focus

**rust-09c: `news` and `diary`.** In review: branch `feat/rust-09c-news-diary`, pull request into `develop`.
rust-05d (#79) is merged.

## This session (2026-12-20)

- Engine commits `2a17b2b` and `5022243`: `site.series`, `site.latest`, `readout.authors`, `readout.first_tale`,
  `tale.series.parts`, `linked_from_count` (render crate, `pages.rs`).
- The styles: `assets/style-news/news.css`, `assets/style-diary/diary.css`, after `default.css`;
  `templates/parts/head-news.html`, `head-diary.html`, `home-news.html`, `home-diary.html`, `greeting-news.html`,
  `most-linked.html`, `rail.html`, `cover.html`, `section-label.html`, `spotlight.html`; `icons/menu.html`, drawn by
  me (not Lucide).
- Tests: `tests/styles.rs`; engine fields in `tests/theme_engine.rs`.

## Open (asked in the pull request)

- Lucide's `menu` in place of my three lines? The words left in English in Thai.

## Next

The map, Thai fonts, `agent-tale new`: after Merlin's briefs.

## Good to know

- For real download tests, use a real Chrome tab and a fresh port each time; watch the server's log.
- Headless Chrome won't screenshot with scriptEnabled=false here: serve a copy without the script line instead.
- A sandboxed frame (`sandbox="allow-scripts"`) refuses localStorage: a way to test "storage refused".
- No macros in minijinja here; use includes and `{% set %}…{% endset %}`.
- To measure what a phone downloads, use a popup opened by a real click (`window.open` with a 390 width) on a fresh
  port. An iframe fetches lazy images that aren't displayed, and the tab's window won't go below 1280 here.
- minijinja is built without `adjacent_loop_items`: no `loop.previtem`; use `namespace()`.
