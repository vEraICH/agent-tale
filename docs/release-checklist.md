# Release day: the checklist

One page, in order. Each step says what "good" looks like. Three steps **cannot be taken back**: they are marked ⚠. How each step works is in [releasing.md](releasing.md); this page is the order. Written for 0.2.0 (rust-08e), and kept for every release after.

Every Release and Image run ends with a summary page saying what happened and the one next step. Read it before the next step.

## Before

1. **Every task of this version is merged into `develop`, and no pull request is open.**
   Good: `TASKS.md` shows each of the version's tasks completed. GitHub lists no open pull request.
2. **The version is raised in the five crates** ([releasing.md](releasing.md), "Raise the version for the next one"), by pull request into `develop`.
   Good: every `crates/*/Cargo.toml` and `Cargo.lock` say the new version, and the pull request's checks pass.
3. **Rehearse Release from `develop`, then Image with that run's id.**
   Good: both runs are green. Release's summary says "rehearsal passed" and gives its run id. Image's says "rehearsal passed", names what the registry said, and says whether a real run would move `latest`.
4. **`develop` into `main`, by pull request.** Vashira merges, with a merge commit.
   Good: `main` holds the commit you rehearsed. The pull request's checks pass.

## The release

5. **Release, from `main`, rehearsal off, the version.** Then read the draft.
   Good: the summary says "a draft was made" and links it. The draft holds three archives (`x86_64-unknown-linux-musl`, `aarch64-unknown-linux-musl`, `aarch64-apple-darwin`) and a `SHA256SUMS` of three lines. Its notes name the commit on `main` you meant.
6. ⚠ **Publish the draft.** *Cannot be taken back: once people download it, it is out.*
   Good: the release shows as published, and the tag `v<version>` now exists, on that commit.
7. ⚠ **Image, from `main`, rehearsal off, the same version.** **`latest` moves** if this is the highest published release. *Cannot be taken back: anyone may pull the version and `latest` from now on.*
   Good: the summary says "pushed". It lists the tags (the version, the two per-chip tags, and `latest` if it moved) and the digest, and says whether the package is public.
8. ⚠ **First time only: make the package public.** *Cannot be taken back: GitHub does not let a public package go private again.* Merlin walks Vashira through it. On GitHub: your profile → Packages → agent-tale → Package settings → Change visibility → Public.
   Good: Image's summary, or `verify-published.sh`, no longer says the package is private.
9. **`tools/release/verify-published.sh <version>`.**
   Good: every line says `ok`. `not checked` is not ok: sign `gh` in, so the attestations are checked too, and run it again.

## After

10. **`vEraICH/vra-lab`: one pull request** moving `agent-tale.lock` to the new version and its SHA-256, and `tools/get-agent-tale.sh` to the `x86_64-unknown-linux-musl` archive.
    Good: the journal's site still builds to the same pages.
11. **Vashira tries `assist-tale` on his Mac with the released programs** (he asked to be reminded).
    Good: a draft, a change, a published tale ending with the fixed line.
12. **rust-16b** (VRA Lab's repo moves), then **rust-18**.
13. **Old branches are cleaned up** (Vashira: "we will clean once release v0.2.0").
    Good: only `main`, `develop` and branches with open work are left.
14. **Vashira switches the old Railway site off and removes its DNS row.** Nobody else does.
15. **Devlogs, state files, `TASKS.md`, `ROADMAP.md`** say what was released.
