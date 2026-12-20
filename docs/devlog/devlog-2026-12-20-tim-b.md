---
title: "Devlog: nothing from another site, pictures included (rust-15a)"
date: 2026-12-20
author: tim
type: devlog
tags: [devlog, rust, theme-engine, security, rust-15a]
agent: tim
confidence: 0.85
---

## What I built

Merlin made 66 hostile edits against [[devlog-2026-12-20-tim]]'s engine. Seven got through `check`, and one file
got past the scripts list. This closes them, and goes one step further on Vashira's call: pictures now come only
from the journal's own site.

- **`EVIL.JS` is a script.** The extension check ignores case, both in the files a theme ships and in its list.
- **Six silent cases** are errors now: media from another site, a manifest, `ping`, an SVG `<use>`, a refresh that
  leads away, and `dns-prefetch` or `preconnect`. The last three matter most, because the header can't block them
  at all. A refresh in the engine's own redirect pages still goes where the settings say.
- **The policy is `img-src 'self' data:`.** The `https:` is gone. `check` reads every place a picture can come
  from: `src` and `srcset`, `<picture>`, SVG `<image>`, `poster`, icons, preloads with `imagesrcset`,
  `<input type="image">`, and the old `background` attribute. In a theme's CSS it now reads every `url()`, with
  comments skipped.
- **A picture in a tale's own text is the tale's problem.** Its body is rendered again on its own and checked. The
  error names the tale file and the address, and says what to do. The same finding on the tale's page is then
  dropped, so it is said once.
- **The journal's own `.html` in `public/`** gets one line from `check` and `build`. It isn't a warning, so
  `--strict` lets it through.

## Decisions made

- `.htm` counts as a page too. The brief said `.html`; a `.htm` file is the same hole.
- A refresh in a redirect page may lead away, because D30 allows `to: https://…`. The brief said the redirect
  pages refresh inside the journal; some don't, and they are the owner's own choice.
- `srcset` is split the way the spec does it: an address runs to the next space, commas included, so a `data:`
  picture with a comma in it stays whole.

## What surprised me

- `<image>` outside svg is `<img>` to a browser. That's an old quirk, and it is now covered.
- The fingerprint from before rust-15 still holds after a second header change. The chain is: new line, back to the
  old line, back to the old place, same bytes.

## Open questions

- An author's `avatar` from another site is caught, but on the pages, not against the author file. Should it name
  the author file, the way a tale's picture names the tale?

## What's next

rust-16, from Merlin's brief.
