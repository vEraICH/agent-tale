# Tim's Working State

> This file is maintained by Tim at the end of each session.
> It's a snapshot, not a log. Overwrite entirely each session.

## Current focus

**Relaunch VRA Lab, Stage 2 (library updates).** The board is `TASKS.md`. Direction is
`docs/product/manifesto.md`: Agent-Tale is a journal. No `jn-` task has been started.

## Last session (2026-12-17): rl-11, first half (Astro 5 → 6)

- Branch `chore/astro-6`, pull request into `develop`, in review; Vashira merges. rl-10 is completed.
- `astro` 6.4.8, `@astrojs/node` 10.1.4, `@astrojs/react` 5.0.7. Astro 6 needs Node 22.12 or newer.
- One site fix: `admin/posts/[slug].astro` asks `isAdminConfigured()` (reads `process.env` at runtime),
  because Astro 6 always inlines `import.meta.env` at build time.
- `vite@6.4.1` left the lockfile and `trustPolicyExclude`. The other two entries are still needed.
- 190 tests pass. VRA Lab looks the same.

## Next

1. rl-11, second half: Astro 7, after the Astro 6 pull request is merged. Needs `@astrojs/node` 11.
   Blocker to settle first: the newest `astro` 7 and `@astrojs/react` 7 need Node 22.23.4; Railway runs 22.22.2.
2. rl-33: pnpm 11.29.1, not before 2026-12-17 19:51 UTC.

## Known on Astro 6, to recheck on 7

- An unknown `/og/<slug>.png` or `/posts/<slug>.md` returns an empty 500 instead of the 404 page.
  Upstream bug withastro/astro#17400, fixed in `@astrojs/node` 11.
- Build warns that `markdown.remarkPlugins` is deprecated (our `astro-integration` sets it), and `z` from
  `astro:content` is deprecated.
- `examples/blog` has the same `import.meta.env.ADMIN_SECRET` line; left for rl-12.

## Good to know

- In the report for a dependency change, list every package name that is new to the lockfile.
- "No major bumps" covers direct dependencies only (Merlin; `docs/agent/supply-chain.md`, rule 4).
- Tests don't cover the browser islands or the CLI prompts. For upgrades, also open `/graph`, a post, and
  `/admin/posts/<slug>` (the editor needs `ADMIN_SECRET`; point `CONTENT_DIR` at a copy before saving).
- `astro-cid-*` ids depend on the checkout path, so ignore them when comparing two builds.
- `examples/blog` does not build (rl-12); CI skips it, and so do local checks.
- This machine runs Node 24; CI and Railway run Node 22.
- Work on a branch off `develop`; never push to `develop` or `main`.
- No devlog at session end: that rule is being removed (rl-19).
