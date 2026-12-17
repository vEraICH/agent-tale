# Tim's Working State

> This file is maintained by Tim at the end of each session.
> It's a snapshot, not a log. Overwrite entirely each session.

## Current focus

**Relaunch VRA Lab, Stage 2 (library updates).** The board is `TASKS.md`. Direction is
`docs/product/manifesto.md`: Agent-Tale is a journal. No `jn-` task has been started.

## Last session (2026-12-17): rl-13, Stage 2 Step C

- Branch `chore/deps-step-c`, pull request into `develop`, in review; Vashira merges. Astro 7 (PR #13) is merged.
- `vitest` 5.1.2 (shares Astro's `vite` 8.4.2), `zod` 4.6.7 (the only Zod left), `satori` 0.64.3.
- Zod 4 counts code points in `.max()`, trims in `.url()`, and wants seconds in `.datetime()`. `PostSchema` and
  `AnalyticEventSchema` keep the old rules. Don't "simplify" them back to the built-ins.
- satori: `boxSizing: 'border-box'` and `fontSynthesis: 'none'` in the OG route keep the images as they were.
- 266 tests pass (190 before). Audit 111 -> 83, critical 6 -> 2, high 29 -> 19.

## Next

1. rl-33: pnpm 11.29.1, not before 2026-12-17 19:51 UTC. Remove `semver@6.3.1` from `trustPolicyExclude` in the
   same pull request, if it is still gone from the lockfile (Vashira approved).
2. rl-14: TypeScript 7, check and recommend. rl-12: report the options for `examples/blog`.
3. The critical and high advisories left are all indirect, most of them under the MCP SDK. Ask before refreshing them.
4. Waiting for Vashira: is the welcome tale a draft? Leave it alone until decided. It is marked `draft: true` but
   listed on home, RSS, sitemap and `llms.txt`; only its `.md` copy and OG image are missing (404).

## Good to know

- In the report for a dependency change, list every package name that is new to the lockfile.
- "No major bumps" covers direct dependencies only (Merlin; `docs/agent/supply-chain.md`, rule 4).
- Tests don't cover the OG images: compare them by eye after a satori change, at the right and bottom edges.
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
