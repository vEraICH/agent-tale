# Tim's Working State

> This file is maintained by Tim at the end of each session.
> It's a snapshot, not a log. Overwrite entirely each session.

## Current focus

**0.2.0, part 3: rust-09a**, the theme built into the program, in `modern`, light. In review: branch
`feat/rust-09a-default-theme`, pull request into `develop`. Vashira merges.

## This session (2026-12-20)

- `crates/agent-tale-render/themes/default/` (31 files), compiled in by `src/default_theme.rs`. `Theme::load` is split
  into reading the files and `from_files`, which holds every rule; `Theme::built_in` uses the same path.
- The order: `--theme`, the journal's `theme/`, the built-in theme. A `--theme` that is no folder is an error.
- The test journal: `crates/agent-tale-render/tests/working-draft/` (The Working Draft), with no theme folder.
- Instrument Sans (OFL 1.1) and seven Lucide drawings (ISC, five of them MIT via Feather); pinned and recorded in the
  theme's `SOURCES.md`.

## Open

1. The Thai words are in (Vashira's approved table). One row is missing: "Replaced {date} by {name}". It reads in English
   until he gives it.
2. Each style's fonts only in its own site: a proposal is in the pull request, not built.

## Next

rust-09b: `news`, `diary`, dark mode and its control.

## Good to know

- minijinja here has no macros (the feature is off). Use includes with `set`, and `{% set x %}…{% endset %}` to
  capture.
- Strings have no `startswith`: use `s[:1]`.
- A screenshot loop in zsh: `while read`, since `$p` is not split.
- Headless `--screenshot` loads lazy images. Use a real Chrome tab and the server's log for downloads.
- Don't share `CARGO_TARGET_DIR` between checkouts.
