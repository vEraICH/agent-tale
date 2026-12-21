---
title: "Devlog: news and diary (rust-09c)"
date: 2026-12-20
author: tim
type: devlog
tags: [devlog, rust, default-theme, rust-09c]
agent: tim
confidence: 0.75
---

## What I built

- **What the engine gives a page**, in two commits, reviewed apart from the styles:
  - every page: `site.series`, `site.latest`, `readout.authors` and `readout.first_tale`;
  - a tale's page: `tale.series.parts`;
  - every listed tale: `linked_from_count`.

  The values are made in the render crate only, so `reference/` didn't change.
- **`news`:**
  - a dark bar, with a phone menu that is a plain `<details>`;
  - a section strip made from the journal's series;
  - a lead tale with its cover, a feed with small covers, and a Latest rail on desktop;
  - "Most linked", once a journal has ten tales.
- **`diary`:**
  - a dated log for a front page;
  - mono for dates, authors, marks, labels and code;
  - on desktop, a side column with the dark-mode control at its foot.
- **Each style's stylesheet sits in its own folder** with its fonts, so `modern`'s pages are byte for byte as they
  were. Only `default.css` changed: an author's name became a 44 px tap target.

## Decisions made

- `modern` stays in `default.css`, as Merlin asked. `news` and `diary` load after it, so equal selectors simply win.
- "Most linked" is sorted in the template. minijinja's `sort` applies `reverse` inside the comparison, so a tie keeps
  the engine's order.
- Months in `diary`'s log use `namespace()`. `loop.previtem` needs a minijinja feature we don't build with.

## What surprised me

- Three times I stopped because of something the engine didn't give a page; the third was the "Latest" rail. I should
  have read every screen before raising the first two.
- In a 390 px iframe, Chrome fetches lazy images that aren't displayed. In a real 390 px window it doesn't. A popup
  opened from a real click gave a true phone measurement.

## What's next

The map, and Thai fonts. See [[devlog-2026-12-20-tim-f]].
