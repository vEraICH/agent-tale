# Tim's Working State

> This file is maintained by Tim at the end of each session.
> It's a snapshot, not a log. Overwrite entirely each session.

## Current focus

**0.2.0, part 1: rust-15a**, after Merlin's review of rust-15 (#70, merged). In review: branch
`feat/rust-15a-theme-engine-review`, pull request into `develop`. Merlin attacks it again, with pictures. Vashira merges.

## This session (2026-12-20)

- A script's extension in any letters (`EVIL.JS`), in the files and in `theme.yaml`'s list.
- Six silent cases are errors: media, a manifest, `ping`, SVG `<use>`, a refresh leading away (not in the engine's
  own redirect pages), `dns-prefetch` and `preconnect`.
- Policy `img-src 'self' data:`. Pictures from another site are errors; in a tale's text, against the tale.
- One line about the journal's own `.html` and `.htm` in `public/` (not a warning).
- Docs: `theme.md`, `journal.md`, and safety rule 4 in `architecture-to-be.md`.

## Open (asked in the pull request)

1. `.htm` counted as a page too.
2. A redirect page's refresh may lead to another site (D30); the brief said inside the journal.
3. An author's `avatar` from another site: caught on the pages, not against the author file.

## Next

rust-16, after Merlin's brief: Front desk onto the engine, `spotlight`, `extra` becomes an error.

## Good to know

- Don't share `CARGO_TARGET_DIR` with another checkout: cargo linked an old core.
- `cargo test` stops at the first failing binary: use `--no-fail-fast`. A grep for "panicked" misses compile
  errors: grep `^error` too.
- minijinja prints true and false as `True` and `False`.
- The D12 test (`the_line.rs`) catches journal words in crates, test strings included.
- The fixture fingerprint in `front_desk.rs` is from `develop` before rust-15. Each header change since then is
  undone in that test, one by one.
- Work on a branch off `origin/develop`. Local `develop` is stale; never push to `develop` or `main`.
