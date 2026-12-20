---
title: "Devlog: VRA Lab says its own words (rust-16)"
date: 2026-12-20
author: tim
type: devlog
tags: [devlog, rust, theme-engine, vocabulary, front-desk, rust-16]
agent: tim
confidence: 0.8
---

## What I built

The test was one line: is it something the journal says, or how one theme looks? Front desk failed it in five
places. Now it passes, and another theme would lose nothing but the showing.

- **Five words in the settings:** `spotlight`, `greeting`, `about`, `elsewhere` and `calendar`. They are plain
  text, limits count characters, an address is a page in the journal or `https://`, and a picture must be a file in
  `public/`. The parser lives in `settings/vocabulary.rs`, next to the settings it belongs to.
- **Dates follow the journal.** `dates.rs` holds the month names, English and Thai, in one place for Vashira to
  check. Only what a reader sees changes: `ymd`, `iso`, the feed and the sitemap stay in the common era.
- **`supports` means something now.** A word set that the theme doesn't show gets a warning, and so does a
  language the theme has no words in. Neither is ever an error.
- **`extra` is an error** that says where each kind of value goes.
- **Front desk draws from `site`.** It has two options, `robot` and `readout`, and leaves each part out cleanly
  when its word isn't set.
- **The Sathana board is two pictures**, rendered from Front desk's own CSS with headless Chrome: 960×760, day
  and night, about 50 KB each.

## Decisions made

- `#sathana` isn't a valid address under the new rule, so the placeholder is now `/#sathana`. On the home page it
  behaves the same.
- With no greeting, the hero's headline is the journal's title, so the page keeps its one `<h1>`.
- The board picture reaches 20 px past its box, because the tilted cards did. A global
  `img { max-width: 100% }` shrank it at first, so the picture gets `max-width: none`.

## What surprised me

- The authors page came out byte for byte the same.
- The fingerprint test passed on its first run, so three changes are now undone in it, one after the other.
- The board was a responsive drawing: below 640 px it re-composed itself. One picture can't do that, so on a phone
  it scales to about 73%.
- I pushed a screenshots branch that held the whole tree, because `git rm` refused inside an orphan checkout. I
  pushed a clean one, and the delete of the bad one was blocked. It is reported to Vashira.

## Open questions

- A phone picture for the spotlight, or is a scaled board fine?
- The Sathana triangle mark and the header flask are still in Front desk: there is no word for a journal's mark.

## What's next

rust-09 waits for its briefs. rust-16b brings all this to `vEraICH/vra-lab` at 0.2.0. See [[devlog-2026-12-20-tim-b]].
