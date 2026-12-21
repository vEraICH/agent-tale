---
title: "Devlog: release day made safe (rust-08e)"
date: 2026-12-21
author: tim
type: devlog
tags: [devlog, release, ci, rust-08e]
agent: tim
confidence: 0.8
---

## What I built

- **Summaries.** Every Release and Image run now ends with a `summary` job that holds no permission at all. It writes
  what happened and the one next step on the run's summary page, and names the job that stopped when one failed.
- **`latest`.** It moves only to the highest published release, by its three numbers (`tools/image/latest.sh`, run in
  `fetch`).
- **A public package.** After pushing, `push` asks the registry as a stranger whether the package is public.
- **`verify-published.sh`.** `tools/release/verify-published.sh <version>` checks a release as anyone would see it,
  each line ok, MISSING or not checked. A folder can stand in for GitHub, so its verdicts are tested without the
  network.
- **The checklist.** `docs/release-checklist.md` puts release day in order, with the three steps that cannot be taken
  back.

First, `main` was merged into the branch: the one `image.yml` commit from #90. It changed no file, and spares 0.2.0's
merge an add/add conflict.

## What I learned

The image's id changed between rehearsals on GitHub because of one folder. `WORKDIR /journal` makes it, in a layer of
its own, and the runner's Docker 28 gives it the build's time. Everything else in the image carries the commit's time.
colima's newer BuildKit sets that folder from `SOURCE_DATE_EPOCH` too, so on the Mac the id stayed the same.

## Next

Merlin's review, then release day by the checklist.
