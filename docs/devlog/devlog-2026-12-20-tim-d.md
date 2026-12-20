---
title: "Devlog: Agent-Tale gets a theme of its own (rust-09a)"
date: 2026-12-20
author: tim
type: devlog
tags: [devlog, rust, default-theme, rust-09a]
agent: tim
confidence: 0.75
---

## What I built

A journal with no theme folder builds now. It gets `default`, Agent-Tale's own theme, in its style `modern`.

- **Compiled in.** The theme sits in `crates/agent-tale-render/themes/default/` like any theme folder, and each of
  its 31 files goes into the program with `include_bytes!`. A test fails if the folder and the list disagree.
- **No special case.** I split `Theme::load` in two: reading the files (from a folder, or from the program), then
  building the theme. Every rule lives in the second step, so the built-in theme passes through the same checks as
  any other.
- **Every page in `modern`, light.** Ten templates, one stylesheet, colours as custom properties under
  `data-style`. There's no script and no inline style anywhere.
- **The theme's own words** come from one table for each language. An entry holds one form, or two where a
  language has a singular and a plural.
- **The Working Draft** is the design's sample journal, rebuilt from the screens. It sits beside the tests, with no
  theme folder.

## Decisions made

- No macros: the template engine is built without them. Includes see the page's values, so the parts are
  includes, as Front desk's are.
- A row's title link covers the whole row, so everything you tap is at least 44 pixels high.
- The fonts are one variable file, plus its italic, which a browser fetches only for a page with italics.

## What surprised me

- A `--pad` set inside a style's block outranked the desktop override. A selector's weight decides which value
  wins.
- `.spot-pic img` outranked `.pic-small`, so for a while both pictures showed.
- `data-style=` contains `style=`. My own test was briefly alarmed by that.

## Open questions

- The Thai words: I don't have Merlin's note yet. `words/th.html` holds the English words until it arrives, and
  then it is a one-file change.
- How a site holds only its own style's fonts once there are three styles: written up in the pull request.

## What's next

rust-09b: `news`, `diary` and dark mode. See [[devlog-2026-12-20-tim-c]].
