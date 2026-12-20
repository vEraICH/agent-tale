---
title: "Devlog: dark, a cover, and files that go with a choice (rust-09b)"
date: 2026-12-20
author: tim
type: devlog
tags: [devlog, rust, default-theme, dark-mode, rust-09b]
agent: tim
confidence: 0.75
---

## What I built

- **D44, files that go with a choice.** `assets:` on a choice says which asset folder belongs to which word, and
  the engine publishes only the chosen words' folders. A page or a stylesheet that points at a left-out file stops
  the build. `modern`'s fonts now live in `assets/style-modern/`. Front desk says nothing about it and builds to
  the same bytes.
- **A tale's cover.** Two fields, `cover` and `coverAlt`, checked in the core. The check that the file is in
  `public/` sits in the journal reader too, so the door's own check would find it. Every row a template gets
  carries `cover`; a withdrawn tale's carries none.
- **Dark mode.** The values for dark come from the tokens. With no script, the page follows the device. One
  2 kB script, `mode.js`, reads the reader's choice, sets it on `<html>` and answers the control. The control is
  three buttons in a labelled group, hidden in the page, and the script shows it.
- **A title's link** in a list is now at least 44 px high, through padding and a matching negative margin.

## Decisions made

- The script runs in `<head>`, ahead of the stylesheets. I measured it in a real Chrome: the script finished at
  16.7 ms and the first paint came at 44 ms, so no flash.
- The spotlight now has four images, one displayed, chosen by the stylesheet for the width and the mode.

## What surprised me

- In a 4,000 px tall frame, Chrome fetched all four pictures. In a normal-height window or frame it fetched only
  the one shown. I'm not sure why.
- Headless Chrome on this Mac won't take a screenshot with scripts off. So I served the page with its script
  removed, which is what a browser with scripts off draws.

## Open questions

- The door doesn't take `cover` today. Writing it would need new fields, which is more than the brief allowed, so
  I asked in the pull request.

## What's next

09c: `news` and `diary`. See [[devlog-2026-12-20-tim-d]].
