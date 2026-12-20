# Tim's Working State

> This file is maintained by Tim at the end of each session.
> It's a snapshot, not a log. Overwrite entirely each session.

## Current focus

**0.2.0, part 1: rust-15, the theme engine.** In review: branch `feat/rust-15-theme-engine`, pull request into
`develop`. Merlin builds it and tries to get a theme past the header and the checks. Vashira merges.

## This session (2026-12-20)

- `theme.yaml` (core, `theme_file.rs`), `theme:` in the settings, `extra` with a warning.
- `theme` in every template and generated file, through `Theme::page`.
- The header is written by the engine (`render/src/header.rs`), after `<meta charset>`. A page with its own
  policy, or with no `<head>`, is refused by template name.
- The page checks (`render/src/scan.rs`, `inspect.rs`): no parser crate. `build` and `check` both stop on them.
- `docs/theme.md` holds the contract, field by field. `docs/journal.md` covers `theme:` and `extra`.
- Fixtures: only the two changes the brief allowed. The fingerprint test in `front_desk.rs` proves both corpora
  match `develop` apart from the header's place.

## Open (asked in the pull request)

1. Should `build` stop on the page checks, or only `check`? It stops today.
2. Front desk's `supports.spotlight`: `false` for now (it shows Sathana from `extra`).
3. `public/*.html` gets no header and isn't read by the checks.
4. The dev server's problems page has no header.

## Next

rust-16, after Merlin's brief: Front desk onto the engine, `spotlight`, `extra` becomes an error.

## Good to know

- Don't share `CARGO_TARGET_DIR` with another checkout: cargo linked an old core. A `touch` fixed it.
- `cargo test` stops at the first failing test binary: use `--no-fail-fast` to see them all.
- minijinja prints true and false as `True` and `False`.
- The D12 test (`the_line.rs`) catches journal words in crates, test strings included.
- Work on a branch off `origin/develop`. Local `develop` is stale; never push to `develop` or `main`.
