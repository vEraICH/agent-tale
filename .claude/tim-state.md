# Tim's Working State

> This file is maintained by Tim at the end of each session.
> It's a snapshot, not a log. Overwrite entirely each session.

## Current focus

**Relaunch VRA Lab, Stage 2 (library updates).** The board is `TASKS.md`. Direction is
`docs/product/manifesto.md`: Agent-Tale is a journal. No `jn-` task has been started.

## Last session (2026-12-17): rl-12, the welcome tale, express-rate-limit, an honest `pnpm check`

- Branch `chore/example-blog-static`, pull request into `develop`, in review; Vashira merges. Housekeeping (PR #15) is merged.
- rl-12: `examples/blog` is a static site, 101 pages. `/admin`, `/api` and six dependencies are gone; CI no longer skips it.
- The welcome tale is public (Vashira). Its `.md` copy and OG image exist now.
- `express-rate-limit` 8.7.5, lockfile only. Audit 10 -> 4, high 0. 266 tests pass.
- `pnpm check` is build and test. No linter (Vashira). TypeScript holds at 5.x until 7.1 is stable (rl-14).

## Next

1. rl-33: pnpm 11.29.1, not before 2026-12-17 19:51 UTC. Remove `semver@6.3.1` from `trustPolicyExclude` in the
   same pull request, if it is still gone from the lockfile (Vashira approved).
2. Waiting for Vashira: who fixes the deploy steps for `examples/blog` in `README.md` and `docs/deployment.md`? They start
   `dist/server/entry.mjs`, which a static build does not have. My pick: Merlin, with rl-19.

## Good to know

- In the report for a dependency change, list every package name that is new to the lockfile.
- "No major bumps" covers direct dependencies only (Merlin; `docs/agent/supply-chain.md`, rule 4).
- To refresh indirect packages only: `pnpm update -r --no-save --depth Infinity <names>`. It moves the lockfile and no
  `package.json` range. A package pinned exactly by its parent stays put until the parent moves.
- Nothing type-checks `sites/vra-lab`, `theme-default` or `.astro` files: `astro build` doesn't, and those packages have no
  `tsc` step. `tsc --noEmit` finds one type error in `NeighborhoodGraph.tsx` and several in the site.
- The MCP server uses stdio only: express, hono, cross-spawn and `ip-address` are installed but never loaded by it.
- `contentHash` is in the graph data, so any edit to a tale changes the HTML of `/graph` and of every post page.
- OG titles stay thin until Figtree (rl-23); today the font file is an extra-light.
- Tests don't cover the OG images: compare them by eye after a satori change, at the right and bottom edges.
- Tests don't cover the browser islands or the CLI prompts. For upgrades, also open `/graph`, a post, and
  `/admin/posts/<slug>` (the editor needs `ADMIN_SECRET`; point `CONTENT_DIR` at a copy before saving).
- `astro-cid-*` ids depend on the checkout path, so ignore them when comparing two builds.
- `examples/blog` has no tests of its own; CI builds it. 18 wikilinks in its older tales point to tales that do not exist.
- When an agent starts `astro dev`, Astro 7 runs it in the background: use `astro dev stop`.
- This machine and CI run Node 24. Railway ran 22.22.2 at the last probe; check it shows 24 at launch (rl-31).
- Railway's builder (Railpack) reads `RAILPACK_NODE_VERSION` first, then `engines`, then `.node-version`.
  For `>=24.0.0` it takes the newest Node 24, not the newest Node.
- Work on a branch off `develop`; never push to `develop` or `main`.
- No devlog at session end: that rule is being removed (rl-19).
