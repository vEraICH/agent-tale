---
title: "Devlog: agent-tale new (rust-09e)"
date: 2026-12-21
author: tim
type: devlog
tags: [devlog, rust, cli, default-theme, rust-09e]
agent: tim
confidence: 0.8
---

## What I built

- **`agent-tale new <folder>`** writes four files and nothing else: the settings, the person, an assistant, and the
  approved welcome tale, in English or Thai.
  - It writes only into a folder that is missing or empty, with `create_new`, and never through a link.
  - Every value goes through the core's own readers first, so a value the settings file or an author's file would
    refuse is refused here, in their words.
- **`modern` has its own stylesheet now.** Its values and its own rules left `default.css` for
  `style-modern/fonts.css`, the file its pages already link.

## Decisions made

- `modern`'s rules load before `default.css`, so each is scoped with `:where(:root[data-style="modern"])`, which
  adds no specificity.
- **What moved:** only what `news` and `diary` both set for themselves, and only where no other context of the
  shared sheet sets the same thing. A move would have turned two orders round: `.kind-agent`, and three desktop
  sizes. I caught both before the screenshots.
- **The proof:** 90 screenshots of the three styles, the same before and after.

## What surprised me

- A tale finds its author by the file's slug only, never by the name inside the file. So `new` writes the slug in
  the welcome tale.

## What's next

0.2.0, part 3 is done on `develop` once this is merged. See [[devlog-2026-12-21-tim]].
