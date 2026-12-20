# Tim's Working State

> This file is maintained by Tim at the end of each session.
> It's a snapshot, not a log. Overwrite entirely each session.

## Current focus

**0.2.0, part 2: rust-16**, the journal's vocabulary and Front desk on the theme engine. In review: branch
`feat/rust-16-vocabulary`, pull request into `develop`. Vashira merges.

## This session (2026-12-20)

- `spotlight`, `greeting`, `about`, `elsewhere`, `calendar` (core `settings/vocabulary.rs`); `extra` is an error.
- The `date` filter follows `calendar` and `language` (`render/src/dates.rs`, the Thai names in one place).
- `supports` warnings: a word the theme does not show, a language it has no words in.
- A picture from another site in an author's words names the author file.
- Front desk draws from `site`; options `robot`, `readout`; the board is two PNGs in VRA Lab's `public/images/`.
- `TASKS.md`: rust-16 is in review; rust-16b added (VRA Lab's repo at 0.2.0).

## Open

- Merlin's review of #73 answered every question. His one change is in: `picture_narrow` and
  `picture_narrow_dark`, with Front desk's phone board as on `develop`. Reported as a comment on #73.
- The two stray branches (`review/rust-16-screenshots`, `review/rust-16-shots`): Vashira deletes them after the
  merge. Do not try again.

## Next

rust-09, after Merlin's briefs. rust-16b at the 0.2.0 release.

## Good to know

- Headless `--screenshot` loads lazy images eagerly. To see what a browser really downloads, use a real Chrome tab
  and the server's log. Chrome fetches a hidden `<picture>` whose `<source>` matches, but not a hidden lazy `<img>`.
- To screenshot: serve the built site with `python3 -m http.server`, then headless Chrome with
  `--blink-settings=preferredColorScheme=1` (day) or `0` (night) and `--force-prefers-reduced-motion`. For a phone,
  put the page in a 390 px iframe, since headless Chrome won't make a window that narrow.
- In an orphan worktree use `git rm -rf --cached .`, or better, build a separate repo for side branches.
- Don't share `CARGO_TARGET_DIR` with another checkout.
- `cargo test --no-fail-fast`, and grep `^error` as well as "panicked".
- The D12 test (`the_line.rs`) catches journal words in crates, test strings included.
