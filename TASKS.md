# TASKS.md — Agent-Tale Task Board

> The primary coordination file. Update status as you work.
> Read the Context Doc for a task ONLY when you pick it up — don't preload everything.
> Written by Merlin (the Orchestrator) on 2026-12-16 from Tim's return report. Direction and decisions: `docs/agent/decision-log.md` (branch `features/steering-2026` until merged).
> Older boards: `docs/task/archive-20261216.md` (the v0.1.0 board, April 2026) and `docs/task/archive-20260407.md`.

## Goal: relaunch VRA Lab

A brand-new vra-lab.tech: current libraries, guarded against supply-chain attacks, the approved "Front desk"
design on every page, and a link to Sathana. Deployment stays on Railway.

## Rules for this board

1. **One stage at a time, in order.** Don't start a stage until the one before it is done, unless a task says it can run alongside.
2. **Safeguards before upgrades.** No dependency is upgraded until Stage 1 is done.
3. **"Latest" means the newest version that is at least 7 days old.** Never newer.
4. **`main` is protected.** Work on a branch off `develop`; changes reach `main` only by a pull request Vashira merges.
5. **Stop and ask** when a task says "decision" — put the options in your report; Vashira or Merlin decides.

## Status legend

| Status | Meaning |
|---|---|
| `pending` | Not started |
| `in-progress` | Being worked on |
| `review` | Done, waiting for Vashira or Merlin |
| `blocked` | Can't proceed — say why in Notes |
| `completed` | Done and merged |

Owners: **Tim** (builder) · **Merlin** (orchestrator: Claude, working with Vashira in chat) · **Vashira** (architect, decides and merges).

---

## Stage 0 — A clean base

| # | Task | Owner | Status | Depends | Context Doc | Notes |
|---|---|---|---|---|---|---|
| rl-01 | Merge the install fix (remove unused `better-sqlite3`) and this board into `develop` | Merlin + Vashira | completed | — | — | Merged 2026-12-16, PR #1 |
| rl-02 | Decision: one Node version everywhere. Proposal after the probe: stay on Node 22 (`.node-version` 22, `engines` `>=22.13`) | Vashira | pending | rl-17 | — | Probe (2026-12-16): Railway runs Node 22.22.2, new enough for pnpm 11. Nothing forces a move to 24 for the relaunch. `engines` still says `>=20` (wrong) |
| rl-03 | Apply the Node decision: `.node-version`, `engines`, one `@types/node` major across packages | Tim | pending | rl-02 | — | Packages disagree today (22 vs 25). Remove the `undici-types@6.21.0` entry from `trustPolicyExclude` once `@types/node` 22 is gone |

## Stage 1 — Supply-chain safeguards (before any upgrade)

| # | Task | Owner | Status | Depends | Context Doc | Notes |
|---|---|---|---|---|---|---|
| rl-04 | Write the supply-chain rule | Merlin | completed | — | `docs/agent/supply-chain.md` | Cooldown, build-script allowlist, frozen lockfile, how to make an exception |
| rl-05 | Upgrade pnpm 9.15 → current 10.x or later (`packageManager`), then confirm dependency build scripts are blocked by default | Tim | completed | rl-01, rl-04 | `docs/agent/supply-chain.md` | pnpm itself must also be at least 7 days old. Pinned 11.29.0 (2026-11-22); build scripts proven blocked (`ERR_PNPM_IGNORED_BUILDS`) |
| rl-06 | In `pnpm-workspace.yaml`: `minimumReleaseAge: 10080` (7 days); `allowBuilds` for `esbuild` and `sharp` only; consider `trustPolicy: no-downgrade` and `blockExoticSubdeps: true` | Tim | completed | rl-05 | pnpm.io/supply-chain-security | Report any package that then fails to install; don't widen the allowlist without asking. `trustPolicy` rejected 3 lockfile entries; exact-version exclusions approved by Vashira (option A) |
| rl-07 | CI on GitHub Actions for pull requests: install with `--frozen-lockfile`, build, test, `pnpm audit`. Pin every action to a commit SHA | Tim | completed | rl-06 | — | Skip `examples/blog` in the build until rl-12. No secrets needed. Pull requests only, standard Linux runner, free on a public repo (D11). `pnpm audit` reports only, until the Stage 2 upgrades clear today's advisories |
| rl-08 | Turn on Dependabot alerts and malware alerts in GitHub settings | Vashira | completed | — | — | Done 2026-12-16: dependency graph, Dependabot alerts and malware alerts are on. Security updates moved to rl-34 |
| rl-09 | Add "CI must pass" to the `protect-main` ruleset | Vashira | completed | rl-07 | — | Done 2026-12-16: the `check` job is required on pull requests into `main`; "up to date before merging" is off |
| rl-33 | Bump pnpm 11.29.0 → 11.29.1 (security release: tarball reading, symlinks, patched `tar`/`glob`) | Tim | pending | rl-05 | `docs/agent/supply-chain.md` | Not before 2026-12-17 19:51 UTC, when it is 7 days old. Can run alongside Stage 2 |

## Stage 2 — Library updates, in steps

Each step is its own branch and pull request. Build and all tests must pass before the next step.

| # | Task | Owner | Status | Depends | Context Doc | Notes |
|---|---|---|---|---|---|---|
| rl-10 | Step A — minors and patches: MCP SDK, Tailwind, Turbo, React, CodeMirror, `@clack/prompts`, mdast/unist utils, `d3-force` | Tim | pending | Stage 1 | — | Lowest risk; proves the safeguards work |
| rl-11 | Step B — Astro 5 → 7 with `@astrojs/node` and `@astrojs/react` | Tim | pending | rl-10 | Astro upgrade guides for v6 and v7 | Highest risk: themes, `agent-tale:graph` virtual module, content collections. Go one major at a time. Check VRA Lab by eye. Remove the `vite@6.4.1` entry from `trustPolicyExclude` once Astro 5 (and Vite 6) are gone |
| rl-12 | Decision + fix: `examples/blog` has not built since March (server routes, no adapter). Options: add the adapter, or remove the server routes | Tim → Vashira | pending | rl-11 | `docs/agent/architecture-2026.md` | Report the options; don't pick alone |
| rl-13 | Step C — Zod 3 → 4, Vitest 3 → 5, satori 0.26 → current | Tim | pending | rl-11 | — | Zod: frontmatter, analytic, MCP inputs. satori: compare OG images by eye before and after |
| rl-14 | TypeScript 7: check that Astro and Vitest tooling support it, then recommend upgrade or hold | Tim | pending | rl-11 | — | Hold at 5.x until checked |
| rl-15 | Housekeeping: move `react` and `d3-force` to `dependencies` in `theme-default`; decision on lint (add it, or rename `pnpm check` honestly) | Tim | pending | rl-10 | — | — |
| rl-34 | Turn on Dependabot security updates and grouped security updates | Vashira | pending | rl-13 | — | Merlin guides. Left off on purpose until the Stage 2 upgrades clear most of the 175 advisories; before that the pull requests would collide with Tim's work |

## Stage 3 — Architecture and docs (Merlin)

Can run alongside Stages 1 and 2.

| # | Task | Owner | Status | Depends | Context Doc | Notes |
|---|---|---|---|---|---|---|
| rl-16 | Update `docs/agent/architecture-2026.md` and `project-state.md` with Tim's findings: example blog broken since March, no lint, Node mismatch, theme-default deps, 190 tests, `main` 15 commits behind | Merlin | pending | — | `docs/agent/` | — |
| rl-17 | Railway probe: service, deploy branch, Node version, env vars, volume for `analytics.db`, domain | Merlin + Vashira | completed | — | `railway.toml`, `docs/deployment.md` | Done 2026-12-16. Live branch is `release/vra-lab-prd2` (not `-auto`); auto-deploy on, Wait for CI off; watch patterns `/packages/theme-vra-lab/**` only; Railpack, Node 22.22.2; app starts in `/app`; `ANALYTICS_DB_PATH=/data/analytics.db` on the 50 GB volume; `CONTENT_DIR=content/posts`, a folder that does not exist on the server |
| rl-18 | Fix what the probe found: (1) `/admin` has no posts folder in production: decide to switch it off or point `CONTENT_DIR` somewhere real; (2) watch patterns miss `sites/vra-lab/**` and the other packages, so most changes never deploy | Merlin → Tim | pending | rl-17 | `docs/agent/architecture-2026.md` | Analytics volume needs no fix. Hotfix for the image endpoint is live (pull request #5 into `release/vra-lab-prd2`, deployed by hand 2026-12-16) |
| rl-19 | Rewrite `CLAUDE.md` and `docs/architecture.md` to match reality: no SQLite graph index, no admin package, no v0.1.0 workflow; add Merlin and this board | Merlin | pending | rl-11, rl-18 | — | After the upgrade, so it's written once. Merge `features/steering-2026` docs into `develop` here |

## Stage 4 — "Front desk" design

| # | Task | Owner | Status | Depends | Context Doc | Notes |
|---|---|---|---|---|---|---|
| rl-20 | Put the approved Front desk design in the repo for Tim: source HTML, desktop and phone PDFs, scroll video | Merlin | pending | — | `docs/design/front-desk/` (to add) | Tim can't open the canvas; this unblocks him |
| rl-21 | Design the post page in the Front desk language; Vashira approves | Merlin + Vashira | pending | — | `docs/design/front-desk/` | Blocker for launch: the new tokens change every page, and readers land on posts |
| rl-22 | Decision: the public address for the Sathana link | Vashira | pending | — | — | The design's current link opens only for Vashira |
| rl-23 | Tokens and shell in `theme-vra-lab`: amber by day, violet by night, Figtree; header with the globe mark; phone header with icon buttons and hamburger; footer | Tim | pending | rl-11, rl-20 | `docs/design/front-desk/` | Phone type scale: 16 body, 17 lede, 22 titles, 32 hero |
| rl-24 | Home page: hello hero, recent tales, topics, "Most connected" (ranked by link count at build time, not by views), Sathana section | Tim | pending | rl-23, rl-22 | `docs/design/front-desk/` | Stays prerendered |
| rl-25 | Hero graph: lay out at build time and ship a static SVG; load JavaScript only on interaction or when in view; touch support; reduced-motion | Tim | pending | rl-24 | `docs/design/front-desk/` | The home page's only island. Separate desktop and phone layouts, as in the design |
| rl-26 | Scroll motion in CSS only: hero layers, tales rising in, Sathana cards. Must orient, not decorate; off for reduced motion | Tim | pending | rl-24 | `.impeccable.md` | — |
| rl-27 | Post page, built from the approved design | Tim | pending | rl-21, rl-23 | `docs/design/front-desk/` | — |
| rl-28 | Content: give the 4 unlinked public posts real links (Slow Reading, Threadline, Equal Footing, Why We Built Our Own Analytics) | Vashira + Tim | pending | — | `docs/agent/visual-direction.md` | A content job. The hero graph shows the gap otherwise. Tim proposes links; Vashira approves the wording |
| rl-29 | Check every page at 390 px and 1440 px, day and night; WCAG AA contrast | Tim | pending | rl-24, rl-27 | — | Screenshots in the PR |

## Stage 5 — Launch

| # | Task | Owner | Status | Depends | Context Doc | Notes |
|---|---|---|---|---|---|---|
| rl-30 | Vashira reviews the whole site running locally | Vashira | pending | Stage 4 | — | — |
| rl-31 | Deploy: Vashira creates a new release branch from `develop` (Merlin guides), Railway is pointed at it with watch patterns fixed and Wait for CI considered; then pull request `develop` → `main`. Retire `release/vra-lab-prd2`, `-auto` and `-hot` afterwards | Tim + Vashira | pending | rl-30, rl-18 | `docs/deployment.md` | Railway runs Node 22.22.2, so pnpm 11 is fine. Railway only deploys on changes under `/packages/theme-vra-lab/**` today: use Cmd+K → Deploy Latest Commit, or fix the patterns first |
| rl-32 | Devlog for the relaunch, written by Tim, published on VRA Lab | Tim | pending | rl-31 | — | The first tale on the new site |

---

## Parked (not part of the relaunch)

Kept for the record; see `docs/task/archive-20261216.md` for detail.

- v0.1.0 tag and npm publish of `@agent-tale/core` and `@agent-tale/mcp-server`
- Agent messaging protocol (msg-1..3) and multi-agent tracking (3.8)
- Forgetting and consolidation for agent memory
- Example-blog public demo on Railway
- Mao's two MCP gaps (cross-graph wikilinks; `agent_id` filter before pagination)
