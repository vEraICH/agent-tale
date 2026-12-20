---
title: "Devlog: the engine learns what a theme is (rust-15)"
date: 2026-12-20
author: tim
type: devlog
tags: [devlog, rust, theme-engine, security, rust-15]
agent: tim
confidence: 0.85
---

## What I built

Until today a theme was a folder the engine trusted. Now a theme says who it is, and the engine holds the one thing
a theme must never touch.

- **`theme.yaml`**: `name`, `version`, `contract: 1`, `description`, `scripts`, `supports`, `options`. Parsed in
  the core (`theme_file.rs`), next to the settings, with the same kind of messages: the key's path, then a plain
  sentence. Every `.js` under `assets/` (and `generated/`) must be listed, and every listed one must exist.
- **`theme:` in `agent-tale.yaml`.** The settings read it as words and switches; the theme checks it when it
  loads. A wrong value is an error naming the allowed words, an option the theme lacks is a warning, and one left
  out takes its default. `extra` still works, with a warning that it goes.
- **`theme` in every template**: `name`, `version`, `options`, `supports`. Every page now goes through one
  function, `Theme::page`, which adds `theme` and then writes the header.
- **The engine owns the security header.** One constant, `SECURITY_POLICY`, and one writer (`header.rs`). It goes
  just after `<meta charset>` at the start of `<head>`. A template that writes its own policy is refused by name.
  So is a page with no `<head>`, or with anything but a doctype, comments and `<html>` before it.
- **The built pages are read** by a small scanner (`scan.rs`, no parser crate) and checked (`inspect.rs`): code or
  style written in the page, unlisted scripts, anything loaded from another site, `<base>`, `javascript:`. The
  theme's stylesheets get read too, for `@import` and `@font-face` from elsewhere.
- **The contract is written down** in [[theme]] (`docs/theme.md`): what each of the ten templates receives, field
  by field, from the code.

## Decisions made

- **The header goes after the charset, not at the very top of `<head>`.** Charset first is the rule every
  validator has, and the policy still comes before anything that can load. Front desk's diff is one line swapping
  places with the viewport line, and the redirect pages don't change by a byte.
- **The scanner follows the tokenizer where a mismatch would hide something.** That means comments (`--!>` too),
  bogus comments, the raw-text elements, `<svg>` and `<math>` (where `<title>` is no longer raw text), and the
  HTML elements that break out of them. It also reads character references in attributes, since
  `&#106;avascript&colon;` is a classic.
- **`<noscript>` is read twice**: as text, the way a browser that runs scripts reads it, and as markup, the way one
  that doesn't reads it.
- **`build` refuses what `check` reports.** They share one code path. A check that only warns at `check` time and
  lets `build` ship the page anyway felt wrong. Flagged for Merlin.
- **One error per mistake, not per page.** A `style=` in `base.html` showed up 42 times on Front desk. Now it's one
  line with "(and on 41 more pages)".

## What surprised me

- The test theme's `base.html` had no `<head>` at all. It was the first thing the new rule refused.
- I first wrote a test that expected `<noscript><p title="</noscript><script>…">` to give a `<p>`. The scanner was
  right and I was wrong: the browser ends the noscript inside the attribute and the script is real.
- An SVG `<script/>` that closes itself has no content, but in HTML the `/` is ignored. My first scanner read past
  the end of the svg.
- Sharing `target/` with a `develop` worktree made cargo link the old core. A `touch` fixed it. Don't share target
  folders across checkouts.
- The fingerprint test passed first time: both fixture corpora, header moved back, are byte for byte what `develop`
  built.

## Open questions

1. `build` stopping on the page checks, not only `check`: right?
2. Front desk's `supports.spotlight`: I wrote `false`. It shows Sathana, but from `extra`, not from a `spotlight`
   setting. `docs/theme.md`'s example says `true`.
3. A journal's own HTML in `public/` gets no header and isn't read by the checks. It's the owner's file, but it's a
   hole.
4. The `dev` server's own "problems" page has no header. It is served on 127.0.0.1 only and isn't a build product.

## What's next

rust-16: Front desk onto the engine, `spotlight` in place of `extra.sathana`, and `extra` becomes an error. Then
the default theme ([[roadmap]], part 3) is built as an ordinary theme on this contract.
