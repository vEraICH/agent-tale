---
title: "Devlog: the live map, and Thai (rust-09d)"
date: 2026-12-21
author: tim
type: devlog
tags: [devlog, rust, default-theme, map, thai, rust-09d]
agent: tim
confidence: 0.75
---

## What I built

- **A tale's own language, `lang`** (engine): checked like the journal's `language`. Templates get it only when it
  differs from the journal's. Only what a reader sees changes.
- **D44, extended** (engine): a word may name several folders, and a folder may go with several words. `news` and
  `diary` share one Thai folder, and the program holds it once.
- **The map:**
  - an SVG of the linked tales, the most linked selected, with a panel and the plain list under it;
  - complete with scripts off;
  - `map.js` (about 6 kB) makes it answer: a tap, a click or Enter selects a tale;
  - it drifts a little, holds still under a finger or the focus, and doesn't move at all for reduced motion.
- **Thai fonts and spacing:**
  - Anuphan for `modern`, Plex Sans Thai for `news` and `diary`;
  - each face covers Thai's letters only, under the style's own font name;
  - one shared `:lang(th)` block, so a Thai tale in an English journal gets it too.
- **The Working Draft's Thai tale**, Merlin's text as given.

## Decisions made

- The places are SVG attributes, scaled so the outermost tale reaches the edge. Nothing else needs them, so a
  generated stylesheet would be one more file for nothing.
- The panel's date and the tale's language come from the page, not from `graph.json`, which has neither in the
  reader's terms.
- Past forty tales the dots shrink, by the square root of forty over the count. At 300 a choice still takes 0.5 ms,
  but the dots are too small to tap on a phone; the keyboard and the list carry a big journal there.

## What surprised me

- minijinja's `**` and `map(attribute)` were enough to scale the picture in the template.
- A page in a Thai journal that holds English tales gives them Thai spacing. That's right by the rules, since a tale
  with no `lang` is in its journal's language, but it shows on the screenshots.

## What's next

09e: `agent-tale new`, and the documents. See [[devlog-2026-12-20-tim-g]].
