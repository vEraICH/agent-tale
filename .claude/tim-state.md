# Tim's Working State

> This file is maintained by Tim at the end of each session.
> It's a snapshot, not a log. Overwrite entirely each session.

## Current focus

**Relaunch VRA Lab, Stage 2 (library updates).** The board is `TASKS.md`. Direction is
`docs/product/manifesto.md`: Agent-Tale is a journal. No `jn-` task has been started.

## Last session (2026-12-17): rl-11 second half, Astro 7

- Branch `chore/astro-7`, pull request into `develop`, in review; Vashira merges. Node 24 (PR #12) is merged.
- `astro` 7.4.14, `@astrojs/node` 11.1.15, `@astrojs/react` 7.1.9, `sharp` 0.35.6, `vite` 8.4.2 (7.3.1 stays
  through Vitest 3). 7.5.x was too young.
- `astro-integration` sets `markdown.processor: unified()` from `@astrojs/markdown-remark`, now a direct dependency.
- `compressHTML: true` in VRA Lab: Astro 7's default removes spaces between inline elements.
- The unknown-slug 500 is fixed (404 page). 190 tests pass. Audit 141 -> 111, critical 7 -> 6.

## Next

1. rl-33: pnpm 11.29.1, not before 2026-12-17 19:51 UTC.
2. rl-13: Vitest 5 clears four of the six critical advisories (vitest, tinypool twice, vite 7.3.1).
3. Waiting for Vashira: remove `semver@6.3.1` from `trustPolicyExclude` (nothing uses it any more); decide if
   the welcome tale is a draft. It is marked `draft: true` but listed on home, RSS, sitemap and `llms.txt`;
   only its `.md` copy and OG image are missing (404).

## Good to know

- In the report for a dependency change, list every package name that is new to the lockfile.
- "No major bumps" covers direct dependencies only (Merlin; `docs/agent/supply-chain.md`, rule 4).
- Tests don't cover the browser islands or the CLI prompts. For upgrades, also open `/graph`, a post, and
  `/admin/posts/<slug>` (the editor needs `ADMIN_SECRET`; point `CONTENT_DIR` at a copy before saving).
- `astro-cid-*` ids depend on the checkout path, so ignore them when comparing two builds.
- `examples/blog` does not build (rl-12); CI skips it, and so do local checks. It also still has the
  `import.meta.env.ADMIN_SECRET` line and `z` from `astro:content`.
- When an agent starts `astro dev`, Astro 7 runs it in the background: use `astro dev stop`.
- This machine and CI run Node 24. Railway ran 22.22.2 at the last probe; check it shows 24 at launch (rl-31).
- Railway's builder (Railpack) reads `RAILPACK_NODE_VERSION` first, then `engines`, then `.node-version`.
  For `>=24.0.0` it takes the newest Node 24, not the newest Node.
- Work on a branch off `develop`; never push to `develop` or `main`.
- No devlog at session end: that rule is being removed (rl-19).
