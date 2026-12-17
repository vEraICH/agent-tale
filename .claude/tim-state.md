# Tim's Working State

> This file is maintained by Tim at the end of each session.
> It's a snapshot, not a log. Overwrite entirely each session.

## Current focus

**Relaunch VRA Lab, Stage 2 (library updates).** The board is `TASKS.md`. Direction is
`docs/product/manifesto.md`: Agent-Tale is a journal. No `jn-` task has been started.

## Last session (2026-12-17): rl-03, Node 24

- Branch `chore/node-24`, pull request into `develop`, in review; Vashira merges. Astro 6 (PR #11) is merged.
- Vashira's decision (rl-02): Node 24 now, Node 26 after the relaunch (rl-35, parked). Not Node 22.
- `.node-version` 24, `engines` `>=24.0.0`, `@types/node` `^24.19.4` in core, analytic, mcp-server and
  create-agent-tale. No code changes were needed.
- `undici-types@6.21.0` left the lockfile and `trustPolicyExclude`. Only `semver@6.3.1` is still excluded.
- 190 tests pass on Node 24.

## Next

1. rl-11, second half: Astro 7, after the Node 24 pull request is merged. Needs `@astrojs/node` 11.
   The Node blocker is settled: `astro` 7.5 and `@astrojs/react` 7 ask for `>=22.23.4`, so any Node 24 passes.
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
- This machine and CI run Node 24. Railway ran 22.22.2 at the last probe; check it shows 24 at launch (rl-31).
- Railway's builder (Railpack) reads `RAILPACK_NODE_VERSION` first, then `engines`, then `.node-version`.
  For `>=24.0.0` it takes the newest Node 24, not the newest Node.
- Work on a branch off `develop`; never push to `develop` or `main`.
- No devlog at session end: that rule is being removed (rl-19).
