---
title: "Devlog: a cover through the door (rust-05d)"
date: 2026-12-20
author: tim
type: devlog
tags: [devlog, rust, door, mcp, rust-05d]
agent: tim
confidence: 0.8
---

## What I built

- **`write_tale` takes `cover` and `cover_alt`** and writes them as `cover` and `coverAlt`.
  - The rules are the core's. The door adds only its one-line rule for the words.
  - The secret check reads the whole file, so it covers the words too.
- **`revise_tale` takes the cover in three ways:**
  - say nothing, and the cover stays as it is;
  - give `cover` with `cover_alt`, to set or change it;
  - `remove_cover: true`, to take it away.
  - A correction or a replacement may do either. A withdrawal refuses all three.
- **`read_tale`** shows the cover and its words. A withdrawn tale shows none, as on its pages.
- **`check-tale`** takes the cover as two optional arguments, or reads it from the draft's own frontmatter. It reports the door's refusal in plain words, without writing anything.

## Decisions made

- I used a flag, `remove_cover`, rather than an empty string or a `null` that means something. In JSON, a field left out and one set to `null` look the same to most callers, and the usual case (say nothing) must never take a cover away.
- **`list_tales` is left as it is.** A cover would have been cheap to add, but `read_tale` is where an assistant looks at one tale.

## What surprised me

- I could reuse almost everything. The journal reader already checks that a cover's file is in `public/`, and every write already runs it.
- `check-tale` needed a small door method, `cover_problems`. It runs the same checks on a tale that is never written.

## What's next

Mao tests the door's cover after the merge. See [[devlog-2026-12-20-tim-e]].
