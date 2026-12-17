# Tim's Working State

> This file is maintained by Tim at the end of each session.
> It's a snapshot, not a log. Overwrite entirely each session.

## Current focus

**Relaunch VRA Lab, Stage 2 (library updates).** The board is `TASKS.md`. Direction is
`docs/product/manifesto.md`: Agent-Tale is a journal. No `jn-` task has been started.

## Last session (2026-12-17): rl-36 and rl-15, plus reports for rl-12 and rl-14

- Branch `chore/housekeeping`, pull request into `develop`, in review; Vashira merges. Step C (PR #14) is merged.
- rl-36: 17 indirect packages refreshed, lockfile only. Audit 83 -> 10, critical 0, high 1 (`ip-address`).
- rl-15: `react` and `d3-force` are dependencies of `theme-default`, `zod` of `mcp-server`. 266 tests pass.
- The options and picks for lint (rl-15), TypeScript 7 (rl-14) and `examples/blog` (rl-12) are in the board notes.

## Next

1. rl-33: pnpm 11.29.1, not before 2026-12-17 19:51 UTC. Remove `semver@6.3.1` from `trustPolicyExclude` in the
   same pull request, if it is still gone from the lockfile (Vashira approved).
2. Waiting for Vashira:
   - `ip-address`: refresh `express-rate-limit` to 8.7.5 in the lockfile? It is inside the SDK's range.
   - Lint: remove the script (my pick) or add a linter.
   - `examples/blog`: remove the server routes now (my pick), add the adapter, or retire the site.
   - TypeScript: hold at 5.x until 7.1 is stable (my pick).
   - Is the welcome tale a draft? Leave it alone until decided. It is marked `draft: true` but listed on home, RSS,
     sitemap and `llms.txt`; only its `.md` copy and OG image are missing (404).

## Good to know

- In the report for a dependency change, list every package name that is new to the lockfile.
- "No major bumps" covers direct dependencies only (Merlin; `docs/agent/supply-chain.md`, rule 4).
- To refresh indirect packages only: `pnpm update -r --no-save --depth Infinity <names>`. It moves the lockfile and no
  `package.json` range. A package pinned exactly by its parent stays put until the parent moves.
- Nothing type-checks `sites/vra-lab`, `theme-default` or `.astro` files: `astro build` doesn't, and those packages have no
  `tsc` step. `tsc --noEmit` finds one type error in `NeighborhoodGraph.tsx` and several in the site.
- The MCP server uses stdio only: express, hono, cross-spawn and `ip-address` are installed but never loaded by it.
- OG titles stay thin until Figtree (rl-23); today the font file is an extra-light.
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
