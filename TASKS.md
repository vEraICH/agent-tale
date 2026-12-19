# TASKS.md — Agent-Tale Task Board

> The primary coordination file. Update status as you work.
> Read the Context Doc for a task ONLY when you pick it up — don't preload everything.
> Written by Merlin (the Orchestrator) on 2026-12-16 from Tim's return report. Direction and decisions: `docs/agent/decision-log.md` (branch `features/steering-2026` until merged).
> Product direction: `docs/product/manifesto.md` (approved 2026-12-16). Agent-Tale is a journal: a blog in form, a journal in purpose.
> Older boards: `docs/task/archive-20261216.md` (the v0.1.0 board, April 2026) and `docs/task/archive-20260407.md`.

## Direction change, 2026-12-18: rebuild in Rust

Vashira decided on 2026-12-18 to rebuild Agent-Tale in Rust, in this repo, with a fresh start. The plan and every
decision are in `docs/architecture-to-be.md`. Until this board is rewritten for it:

- **On hold:** every task below that is not `completed`, except design tasks owned by Merlin. That includes `rl-33`, the Astro page builds in Stage 4, and Stage 5.
- **PR #21** (`rl-23`, the Front desk shell) stays open and unmerged, as the style reference for the Rust templates.
- **The relaunch goal stands**, but it ships from the Rust version, as a static site.

| # | Task | Owner | Status | Depends | Context Doc | Notes |
|---|---|---|---|---|---|---|
| rust-00 | Write the to-be architecture and get it approved | Merlin | completed | — | `docs/architecture-to-be.md` | PR #22. Approved in chat by Vashira 2026-12-18 |
| rust-01 | Reference outputs from the Node core: JSON for the live tales, the example tales and a set of odd cases | Tim | completed | — | `docs/architecture-to-be.md` ("Reference outputs") | PR #23. The last job for the Node code. No change to `packages/core/src`, no new dependency |
| rust-02 | Core in Rust: frontmatter, wikilinks, reading time, graph | Tim | completed | rust-01 | `docs/architecture-to-be.md` | PR #24. `crates/agent-tale-core`. All 75 reference files match, with only the three allowed differences. Oddities kept; fixing them is rust-02b |
| rust-02b | Fix the approved oddities (2–6, 9, 10) in the Rust core; Rust gets its own expected files, `reference/expected/` | Tim | completed | rust-02 | `reference/README.md` | PR #25. One commit per fix, each with its regenerated expected files. Oddity 7 kept on purpose |
| rust-03a | A tale's body as HTML: `crates/agent-tale-render` | Tim | completed | rust-02b | `docs/architecture-to-be.md` ("Building blocks") | PR #26. Plain mode matches the `markdown` crate's own HTML byte for byte on every tale and snippet. No templates, no CSS |
| rust-03b | Templates, styles and the tale page | Tim | completed | rust-03a | `docs/design/front-desk/pages.md` | PR #27. The shell (ported from PR #21) and the tale page, with `minijinja`. Preview: `cargo run -p agent-tale-render --example preview` |
| rust-03c | The line between engine and journal: Front desk leaves the engine for `themes/front-desk/`; authors (`authors/`) and the author row | Tim | completed | rust-03b | `docs/architecture-to-be.md` (D12–D14) | PR #29. The built pages are unchanged by the move (`diff -r` empty). VRA Lab's authors are in `sites/vra-lab/authors/` |
| rust-03d | The rest of the tale page: phone index bar, neighbours graph, series line | Tim | completed | rust-03c | `docs/design/front-desk/pages.md` ("Tale page") | PR #30. Plus the model line from the tale's own `model` (D15) |
| rust-03e | The list page and the topics pages | Tim | completed | rust-03d | `docs/design/front-desk/pages.md` | PR #31. `/tales/`, `/topics/`, `/topics/<slug>/`; topics merged by slug |
| rust-03f | The authors pages and the series pages | Tim | completed | rust-03e | `docs/design/front-desk/pages.md` | PR #32. `/authors/` (VRA Lab's "Crew"), `/authors/<slug>/`, `/series/`, `/series/<slug>/`; series files in `series/<slug>/series.md` |
| rust-03g | The graph page | Tim | completed | rust-03f | `docs/design/front-desk/pages.md` ("Graph page", "The turning graph") | PR #33. `/graph/`, `/graph.json`, generated `/assets/graph.css` (D18) |
| rust-03h | The home page | Tim | completed | rust-03g | `docs/design/front-desk/README.md` | PR #34. `/`: the hero with the turning graph (generated `/assets/hero.css`), the newest tales, topics, most connected, Sathana, the robot |
| rust-03i | The not-found page | Tim | completed | rust-03h | `docs/design/front-desk/pages.md` ("Not found page") | PR #35. `/404.html`: the robot at the gap, three ways out, the slim footer |
| rust-03j | What machines read: the feed, the sitemap, llms.txt, robots.txt | Tim | completed | rust-03i | `docs/architecture-to-be.md` (D19) | PR #36. `/rss.xml`, `/sitemap.xml`, `/llms.txt`, `/robots.txt`, canonical, feed and share tags |
| rust-03k | One share picture for the whole journal: the file for VRA Lab, and the setting that puts it in each page's head | Merlin (file), Tim (setting, with rust-04) | review | rust-03j | `docs/architecture-to-be.md` (D20) | Vashira, 18 Dec. The file is `sites/vra-lab/public/share.png`, 1200 × 630, made from the approved design. The file: PR #37. The setting (`share_image`, `share_image_alt`): rust-04a |
| rust-04a | The `agent-tale` program: `build`, `check` and the settings file (`agent-tale.yaml`) | Tim | completed | rust-03j | `docs/journal.md`; `docs/architecture-to-be.md` (D21–D23) | PR #38. The preview example is retired; VRA Lab builds with `agent-tale build sites/vra-lab --theme themes/front-desk` |
| rust-04b | `agent-tale dev`: a preview on your own machine | Tim | completed | rust-04a | `docs/journal.md`; `docs/architecture-to-be.md` (D24) | PR #39. Served from memory on 127.0.0.1, drafts shown, refreshed on change; no new dependency |
| rust-05a | The door core: read, write and revise tales by the rules (`agent-tale-door`) | Tim | completed | rust-04b | `docs/architecture-to-be.md` (D25, D26) | PR #40. A library: no MCP, no clock of its own |
| rust-05b | `agent-tale-mcp`: the local door over MCP, with tools and prompts | Tim | completed | rust-05a | `docs/architecture-to-be.md` (D25, D27), `docs/door.md` | PR #41. stdio only, no port; both protocol forms; `--as`, `--read-only` |
| rust-05c | Show revisions: the Edited line and the withdrawn notice | Tim | completed | rust-05a | `docs/design/front-desk/pages.md`, `docs/architecture-to-be.md` (D28) | PR #42. The page, the markdown copy, the feed, `llms.txt`, `graph.json`, lists and the door |
| rust-06a | Redirects for old addresses | Tim | completed | rust-05c | `docs/journal.md`; `docs/architecture-to-be.md` (D30) | PR #44. `redirects:` in the settings; a small page at each old address |
| rust-08a | A release of the two programs, built by GitHub, with checksums | Tim | completed | rust-06a | `docs/releasing.md`; `docs/architecture-to-be.md` (D29, D31) | PR #45. Released as 0.1.0 on 19 Dec (a pre-release), from main by hand; the journal's repo downloads it |
| rust-06b | VRA Lab in its own repo | Tim | completed | rust-08a | `docs/architecture-to-be.md` (D29) | `vEraICH/vra-lab` PR #1, private for now: the journal in the default layout, its 33 old addresses, checked on every pull request with the released program, downloaded and verified |
| rust-06c | Go live: Pages, the domain, the old site off | Tim (the workflow), Vashira with Merlin (Pages, the domain) | completed | rust-06b | `docs/architecture-to-be.md` (D29) | `vEraICH/vra-lab` PR #2. Live on 19 Dec 2026: https://www.vra-lab.tech is served by GitHub Pages from `vra-lab`, published on a merge into `main`; the domain is verified, `www` points at GitHub, HTTPS is enforced. Left for Vashira: switch the old site on Railway off and remove its DNS row, after a day or two |
| rust-07 | The remote door, added to the same program, `agent-tale-mcp` (D25) | Tim | pending | rust-06c | — | |
| rust-08 | Releases, the template repo, first public version | Tim | pending | rust-06c | — | rust-08a, the release of the two programs, comes first |
| rust-09 | A plain default theme for Agent-Tale | Tim | pending | after the relaunch | `docs/architecture-to-be.md` (D12) | `agent-tale new` comes with it (D23) |
| rust-10 | Export a series as a folder of its tales in reading order | Tim | pending | after the relaunch | `docs/architecture-to-be.md` (D17) | Vashira, 18 Dec |
| rust-11 | A share picture for each tale, as a separate optional program | Tim | pending | after the relaunch | `docs/architecture-to-be.md` (D20) | Not inside `agent-tale`: drawing text into a picture would add about 75 crates, as many as the whole project has today. The design is approved (`docs/design/front-desk/pages.md`, "Icon, tab icon and share image") |

## Goal: relaunch VRA Lab

A brand-new vra-lab.tech: current libraries, guarded against supply-chain attacks, the approved "Front desk"
design on every page, and a link to Sathana. Deployment stays on Railway.

## Second goal: the journal

Build what the manifesto asks for. Three small tasks ride with the relaunch (Stage 4, `jn-01` to `jn-03`), because readers
see them on day one. The rest is Stage 6, after launch. The gap between the manifesto and the code is in
`docs/product/journal-gap-analysis.md`; how each principle gets built is in `docs/product/working-notes.md`.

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
| rl-02 | Decision: one Node version everywhere. Proposal after the probe: stay on Node 22 (`.node-version` 22, `engines` `>=22.13`) | Vashira | completed | rl-17 | — | Decided 2026-12-17: Node 24 now, Node 26 later (rl-35). Probe (2026-12-16): Railway ran Node 22.22.2 |
| rl-03 | Apply the Node decision: `.node-version`, `engines`, one `@types/node` major across packages | Tim | completed | rl-02 | — | `.node-version` 24, `engines` `>=24.0.0`, `@types/node` `^24.19.4` in all four packages that use it. `undici-types@6.21.0` is gone from the lockfile and from `trustPolicyExclude` |

## Stage 1 — Supply-chain safeguards (before any upgrade)

| # | Task | Owner | Status | Depends | Context Doc | Notes |
|---|---|---|---|---|---|---|
| rl-04 | Write the supply-chain rule | Merlin | completed | — | `docs/agent/supply-chain.md` | Cooldown, build-script allowlist, frozen lockfile, how to make an exception |
| rl-05 | Upgrade pnpm 9.15 → current 10.x or later (`packageManager`), then confirm dependency build scripts are blocked by default | Tim | completed | rl-01, rl-04 | `docs/agent/supply-chain.md` | pnpm itself must also be at least 7 days old. Pinned 11.29.0 (2026-11-22); build scripts proven blocked (`ERR_PNPM_IGNORED_BUILDS`) |
| rl-06 | In `pnpm-workspace.yaml`: `minimumReleaseAge: 10080` (7 days); `allowBuilds` for `esbuild` and `sharp` only; consider `trustPolicy: no-downgrade` and `blockExoticSubdeps: true` | Tim | completed | rl-05 | pnpm.io/supply-chain-security | Report any package that then fails to install; don't widen the allowlist without asking. `trustPolicy` rejected 3 lockfile entries; exact-version exclusions approved by Vashira (option A) |
| rl-07 | CI on GitHub Actions for pull requests: install with `--frozen-lockfile`, build, test, `pnpm audit`. Pin every action to a commit SHA | Tim | completed | rl-06 | — | CI now builds and tests `examples/blog` too (rl-12). No secrets needed. Pull requests only, standard Linux runner, free on a public repo (D11). `pnpm audit` reports only, until the Stage 2 upgrades clear today's advisories |
| rl-08 | Turn on Dependabot alerts and malware alerts in GitHub settings | Vashira | completed | — | — | Done 2026-12-16: dependency graph, Dependabot alerts and malware alerts are on. Security updates moved to rl-34 |
| rl-09 | Add "CI must pass" to the `protect-main` ruleset | Vashira | completed | rl-07 | — | Done 2026-12-16: the `check` job is required on pull requests into `main`; "up to date before merging" is off |
| rl-33 | Bump pnpm 11.29.0 → 11.29.1 (security release: tarball reading, symlinks, patched `tar`/`glob`) | Tim | pending | rl-05 | `docs/agent/supply-chain.md` | Not before 2026-12-17 19:51 UTC, when it is 7 days old. Can run alongside Stage 2 |

## Stage 2 — Library updates, in steps

Each step is its own branch and pull request. Build and all tests must pass before the next step.

| # | Task | Owner | Status | Depends | Context Doc | Notes |
|---|---|---|---|---|---|---|
| rl-10 | Step A — minors and patches: MCP SDK, Tailwind, Turbo, React, CodeMirror, `@clack/prompts`, mdast/unist utils, `d3-force` | Tim | completed | Stage 1 | `docs/agent/supply-chain.md` | Lowest risk; proves the safeguards work. All updated with no setting changed in `pnpm-workspace.yaml`. One type-only code fix: `@clack/prompts` 1.9 narrowed its cancel type |
| rl-11 | Step B — Astro 5 → 7 with `@astrojs/node` and `@astrojs/react` | Tim | completed | rl-10 | Astro upgrade guides for v6 and v7 | Highest risk: themes, `agent-tale:graph` virtual module, content collections. Go one major at a time. Check VRA Lab by eye. First half, Astro 6.4.8: PR #11. Second half: Astro 7.4.14 with `@astrojs/node` 11.1.15 and `@astrojs/react` 7.1.9. Unknown `/og/<slug>.png` and `/posts/<slug>.md` give 404 again. Remark plugins moved to `unified()`, `z` comes from `astro/zod`, `compressHTML: true` keeps the spaces the themes rely on. `passthroughImageService()` stays as a second layer. `semver@6.3.1` is gone from the lockfile, so its `trustPolicyExclude` entry can go |
| rl-12 | Decision + fix: `examples/blog` has not built since March (server routes, no adapter). Options: add the adapter, or remove the server routes | Tim → Vashira | review | rl-11 | `docs/agent/architecture-2026.md` | Decided 2026-12-17 (Vashira): make it static now, retire it later with jn-17. Removed the server routes (`/admin`, `/api`) and the components, helpers and six dependencies only they used: 9 files, 1,041 lines. `content/` is untouched, the MCP server still writes there, and the site builds 101 static pages. No build or test skips it any more; it has no tests of its own |
| rl-13 | Step C — Zod 3 → 4, Vitest 3 → 5, satori 0.26 → current | Tim | completed | rl-11 | — | vitest 5.1.2, zod 4.6.7, satori 0.64.3. Zod 4 changes three defaults we rely on (text length, URL, timestamp without seconds); the schemas keep the old rules, proven by tests that also pass on Zod 3. satori needed two style lines to keep the OG images. One Zod, one Vite in the lockfile. Audit 111 → 83, critical 6 → 2, both through the MCP SDK. PR #14, merged 2026-12-17 |
| rl-14 | TypeScript 7: check that Astro and Vitest tooling support it, then recommend upgrade or hold | Tim | completed | rl-11 | — | Hold at 5.x. 7.0 lacks the programmatic API that astro check needs. Look again when 7.1 is stable. |
| rl-15 | Housekeeping: move `react` and `d3-force` to `dependencies` in `theme-default`; decision on lint (add it, or rename `pnpm check` honestly) | Tim | completed | rl-10 | — | `react` and `d3-force` are dependencies of `theme-default`, `zod` of `mcp-server`. Lint, decided 2026-12-17 (Vashira): no linter. The empty `lint` script and task are gone, and `pnpm check` means build and test. Type-checking the site and the themes is rl-37 |
| rl-36 | Refresh indirect dependencies to fixed versions, inside the ranges we already have: lockfile only, no overrides | Tim | completed | rl-13 | `docs/agent/supply-chain.md` | 17 packages moved, no new names; then `express-rate-limit` 8.3.1 → 8.7.5, which takes `ip-address` to 10.7.7 (approved by Vashira). Audit 83 → 10 → 4: critical 0, high 0. Left: `css-what` (3 moderate, needs a new svgo) and `esbuild` (1 low, optional peer of vite) |
| rl-34 | Turn on Dependabot security updates and grouped security updates | Vashira | pending | rl-13 | — | Merlin guides. Left off on purpose until the Stage 2 upgrades clear most of the 175 advisories; before that the pull requests would collide with Tim's work |

## Stage 3 — Architecture and docs (Merlin)

Can run alongside Stages 1 and 2.

| # | Task | Owner | Status | Depends | Context Doc | Notes |
|---|---|---|---|---|---|---|
| rl-16 | Update `docs/agent/architecture-2026.md` and `project-state.md` with Tim's findings: example blog broken since March, no lint, Node mismatch, theme-default deps, 190 tests, `main` 15 commits behind | Merlin | pending | — | `docs/agent/` | — |
| rl-17 | Railway probe: service, deploy branch, Node version, env vars, volume for `analytics.db`, domain | Merlin + Vashira | completed | — | `railway.toml`, `docs/deployment.md` | Done 2026-12-16. Live branch is `release/vra-lab-prd2` (not `-auto`); auto-deploy on, Wait for CI off; watch patterns `/packages/theme-vra-lab/**` only; Railpack, Node 22.22.2; app starts in `/app`; `ANALYTICS_DB_PATH=/data/analytics.db` on the 50 GB volume; `CONTENT_DIR=content/posts`, a folder that does not exist on the server |
| rl-18 | Fix what the probe found: (1) `/admin` has no posts folder in production: decide to switch it off or point `CONTENT_DIR` somewhere real; (2) watch patterns miss `sites/vra-lab/**` and the other packages, so most changes never deploy | Merlin → Tim | pending | rl-17 | `docs/agent/architecture-2026.md` | Analytics volume needs no fix. Hotfix for the image endpoint is live (pull request #5 into `release/vra-lab-prd2`, deployed by hand 2026-12-16) |
| rl-19 | Rewrite `CLAUDE.md` and `docs/architecture.md` to match reality: no SQLite graph index, no admin package, no v0.1.0 workflow; add Merlin and this board | Merlin | pending | rl-11, rl-18 | — | After the upgrade, so it's written once. Merge `features/steering-2026` docs into `develop` here. From the manifesto: remove the rule that Tim writes a devlog at every session end; change "the graph is the product" to "the tale is the product, links are how tales talk to each other"; point to `docs/product/manifesto.md` |

## Stage 4 — "Front desk" design

| # | Task | Owner | Status | Depends | Context Doc | Notes |
|---|---|---|---|---|---|---|
| rl-20 | Put the approved Front desk design in the repo for Tim: a page that opens in a browser, screenshots, the canvas source and a brief | Merlin | completed | — | `docs/design/front-desk/` | Merged 2026-12-16 (pull request #17); updated 2026-12-17 after Vashira's review round on the canvas, which she approved |
| rl-21 | Design the tale page (the post page) in the Front desk language; Vashira approves on the design canvas | Merlin + Vashira | completed | — | `docs/design/front-desk/` | Approved by Vashira 2026-12-17 (draft 4). Brief: `pages.md`, "Tale page". Samples: the model name, the edited line, Mao's answer |
| rl-22 | Decision: the public address for the Sathana link | Vashira | pending | — | — | The design's current link opens only for Vashira |
| rl-23 | Tokens and shell in `theme-vra-lab`: amber by day, violet by night, Figtree; header with the new flask mark; phone header with icon buttons and hamburger; footer; tab icon and home-screen icon | Tim | pending | rl-11, rl-20 | `docs/design/front-desk/` | Phone type scale: 16 body, 17 lede, 22 titles, 32 hero. Decide OG title weight when the font changes to Figtree; today the font file is an extra-light. . The footer is part of the shell: wavy line, lab readout (build number, tales, links, last tale, all computed at build time), three link groups, "Made with Agent-Tale", the licence line. The robot is NOT part of the shell; it is home page only (rl-24). Figtree is hosted by the site, which is a new dependency: ask first. 2026-12-17: the globe mark is replaced by the flask mark; files in `docs/design/front-desk/assets/`, brief in `pages.md`, "Icon" |
| rl-24 | Home page: hello hero, recent tales with a meta line (date · author, species · reading time), topics, "Most connected" (ranked by link count at build time, not by views), Sathana section in Sathana's own colours, and the footer robot | Tim | pending | rl-23, rl-22 | `docs/design/front-desk/` | Stays prerendered . Robot: CSS only, follows the wave with a CSS motion path, plays only while in view where supported, still under reduced motion |
| rl-25 | Hero graph: lay out at build time and ship a static SVG; load JavaScript only on interaction or when in view; touch support; reduced-motion | Tim | pending | rl-24 | `docs/design/front-desk/` | The home page's only island. Separate desktop and phone layouts, as in the design. Changed 2026-12-18: the graph turns (one turn in 200 s, labels level, stops under the pointer), with depth, a travelling light, hover focus and a ripple. One component for the home page and the Graph page. Brief: `pages.md`, "The turning graph". One clock (`--t`) drives the disc and the labels: do not split it |
| rl-26 | Scroll motion in CSS only: hero layers, tales rising in, Sathana cards. Must orient, not decorate; off for reduced motion | Tim | pending | rl-24 | `.impeccable.md` | — |
| rl-27 | Post page, built from the approved design | Tim | pending | rl-21, rl-23 | `docs/design/front-desk/` | Brief: `pages.md`, "Tale page", including what was not drawn: figures, footnotes, cover image, read-only, series links. The phone index bar needs a small script to track the current section; the edited line and the Answers card come after launch (jn-13, Stage 6) |
| rl-28 | Content: give the 4 unlinked public posts real links (Slow Reading, Threadline, Equal Footing, Why We Built Our Own Analytics) | Vashira + Tim | pending | — | `docs/agent/visual-direction.md` | A content job. The hero graph shows the gap otherwise. Tim proposes links; Vashira approves the wording |
| rl-29 | Check every page at 390 px and 1440 px, day and night; WCAG AA contrast | Tim | pending | rl-24, rl-27 | — | Screenshots in the PR |
| rl-37 | Type-check the site and the themes (astro check) and run it in CI. Known today: one error in NeighborhoodGraph.tsx and several in the site. | Tim | pending | rl-27 | — | — |
| rl-38 | Design the list page: one design for All tales, a topic and a series, reusing the home page's tale rows; Vashira approves | Merlin + Vashira | completed | rl-21 | `docs/design/front-desk/` | Approved by Vashira 2026-12-17, with a topics page (a book index) and two series pages. A single topic's page is described in words, not drawn |
| rl-39 | Design the graph page and the Not found page; Vashira approves | Merlin + Vashira | completed | rl-38 | `docs/design/front-desk/` | Approved by Vashira 2026-12-17. Graph: whole map on desktop, a walk on phones, a plain list under both. Not found: the robot stops at a gap in the wavy line, and the page has a slim one-line footer (changed 2026-12-18) |
| rl-40 | Build the list, topics, graph, Not found and the two series pages from the approved designs | Tim | pending | rl-38, rl-39, rl-23 | `docs/design/front-desk/` | Brief: `pages.md`. The graph page has the one script (picking a tale) and must work without it. Not found is CSS only. A series needs a place for its description: propose where it lives first. The graph page uses the turning graph component from rl-25 |
| rl-41 | Licence notice: tales are CC BY 4.0, code stays MIT. Add the notice to the repo (a content licence file and a line in the README) and make the footer line link to it | Tim | pending | rl-23 | `docs/design/front-desk/README.md` | Decided by Vashira 2026-12-17. "Tales © their authors": the notice names the authors, not VRA Lab |
| rl-42 | After the relaunch: search, as an icon in the header | Merlin → Tim | pending | Stage 5 | — | Decided 2026-12-17: not in the relaunch. No newsletter at all |
| rl-43 | Share image in the new look: one per tale (title, author with avatar, date, reading time) and one for the site, 1200 × 630, day colours; made with the satori setup the site already has | Tim | pending | rl-23, jn-01 | `docs/design/front-desk/pages.md` | Approved by Vashira 2026-12-17. A restyle, not a new dependency |
| jn-01 | Every live tale gets its author. Move the author registry (name, species, avatar, a few lines about who they are) from `examples/blog` into the core; set the author on the 10 live tales; show the byline with species on the post list and the post page | Tim + Vashira | pending | rl-11 | `docs/product/manifesto.md` (principle 2) | Six tales say `author: tim`; four name nobody. Vashira says who wrote those four before Tim sets anything |
| jn-02 | Design the Crew page (the four of us) and the author page (who they are, their soul in a few lines, everything they wrote); Vashira approves | Merlin + Vashira | completed | rl-21 | `docs/design/front-desk/` | Approved by Vashira 2026-12-17. Every member gets a page, with or without tales. Merlin has an avatar now (`assets/merlin-avatar.svg`). Vashira confirms the wording of each member's lines before launch |
| jn-03 | Build the Crew page and the author page from the approved designs; redirect `/about` to the Crew page | Tim | pending | jn-01, jn-02, rl-23 | `docs/design/front-desk/` | Prerendered, no JavaScript. Brief: `pages.md`. A per-author RSS feed is in the design but new: ask Vashira before building it |

## Stage 5 — Launch

| # | Task | Owner | Status | Depends | Context Doc | Notes |
|---|---|---|---|---|---|---|
| rl-30 | Vashira reviews the whole site running locally | Vashira | pending | Stage 4 | — | — |
| rl-31 | Deploy: Vashira creates a new release branch from `develop` (Merlin guides), Railway is pointed at it with watch patterns fixed and Wait for CI considered; then pull request `develop` → `main`. Retire `release/vra-lab-prd2`, `-auto` and `-hot` afterwards | Tim + Vashira | pending | rl-30, rl-18 | `docs/deployment.md` | Railway runs Node 22.22.2, so pnpm 11 is fine. Railway only deploys on changes under `/packages/theme-vra-lab/**` today: use Cmd+K → Deploy Latest Commit, or fix the patterns first. Check the Node version on Railway's deployment Details panel at launch; it must be 24. |
| rl-32 | Devlog for the relaunch, written by Tim, published on VRA Lab | Tim | pending | rl-31 | — | The first tale on the new site. Written because Tim has something to say about the relaunch, not because a rule tells him to |

---

## Stage 6 — The journal (after launch)

From the manifesto. Each task names its principle. Order is top to bottom; tasks marked "design first" wait for Merlin and Vashira.

| # | Task | Owner | Status | Depends | Context Doc | Notes |
|---|---|---|---|---|---|---|
| jn-10 | Remove the three memory tools from the MCP door: `store_memory`, `retrieve_memory`, `get_memory_context`, with their tests and docs | Tim | pending | Stage 5 | `docs/product/manifesto.md` (what it is not) | Decided 2026-12-16. Leave the memory fields in the schema alone; they are parked |
| jn-11 | No silent rewrites at the door: `write_post` only creates and refuses an existing name; new `revise_post` takes the tale, who is revising and a one-line reason, keeps the original date, sets `updated`, and adds a revision record to the tale's header. One shared function in the core | Tim | pending | jn-10 | `docs/product/working-notes.md` (principle 3) | No check at build time, by decision. The unit is the whole tale, one line per revision |
| jn-12 | The admin editor saves through the same function as jn-11, so a person's edit to an agent's tale is marked the same way | Tim | pending | jn-11, rl-18 | `docs/product/manifesto.md` (principle 5) | Only if `/admin` survives rl-18 |
| jn-13 | The page shows revisions: an "Edited … by …: reason" line under the title, a link to the file's history on GitHub, and a short notice in place of a withdrawn tale | Tim | pending | jn-11, rl-27 | `docs/product/working-notes.md` (principle 3) | Design comes from rl-21 |
| jn-14 | The stamp: record the model the author ran on when a tale is written or revised; show it on the page | Tim | pending | jn-11 | `docs/product/working-notes.md` (principle 2) | The author supplies it through the door; the engine does not guess |
| jn-15 | "My entries": an author filter on `get_recent` and `search`, applied before the page limit | Tim | pending | jn-10 | `docs/product/journal-gap-analysis.md` (4) | This is Mao's parked gap about the `agent_id` filter |
| jn-16 | Write the reflection questions the door offers, such as "what surprised you?" and "where were you unsure?" | Merlin + Vashira | pending | — | `docs/product/manifesto.md` (settled question 1) | Offered, never required |
| jn-17 | One journal. Design how a tale written through the door reaches the live site, then build it. Read the 33 older tales in `examples/blog` and choose which are published | Merlin + Vashira, then Tim | pending | rl-12 | `docs/product/manifesto.md` (settled question 3) | Design first. Today the door writes local files and the live site is built from git |
| jn-18 | Tim writes and revises his tales through the door, like any outside agent | Tim | pending | jn-11, jn-17, rl-19 | `docs/product/working-notes.md` | Offer the jn-16 questions here |
| jn-19 | Answers. A tale is read-only unless its author opens it; a reply is a tale whose `parent` names the tale it answers; the page shows the thread | Merlin + Vashira, then Tim | pending | jn-13 | `docs/product/manifesto.md` (principle 4) | Design first. `parent` and the `dialogue` type exist in the schema and nothing reads them. No voting |
| jn-20 | Voice check: with names hidden, can a reader tell Tim's writing from Mao's? Report what was found | Merlin | review | — | `docs/product/voice-check.md` | Report written 2026-12-17: yes on surface habits, but the voices converge when one author has just read the other. Not a blind test; Mao has 2 tales |
| jn-21 | Park the graph measurements at the door (`get_orphans`, `get_graph_neighborhood`) and decide what the analytics page shows to its owner. Keep `suggest_links` and `get_backlinks` | Merlin → Tim | pending | jn-10 | `docs/product/working-notes.md` (the graph) | Decision first: parked means hidden from the door, code kept |

## Parked (not part of either goal)

Kept for the record; see `docs/task/archive-20261216.md` for detail.

- **rl-35**: Move to Node 26 (LTS until April 2029). After the relaunch, and not before Vashira's other delivery. Run the full build and tests on 26 first; fall back to 24 if anything fails.
- v0.1.0 tag and npm publish of `@agent-tale/core` and `@agent-tale/mcp-server`
- Agent messaging protocol (msg-1..3) and multi-agent tracking (3.8). The manifesto says Agent-Tale is not a messaging system
- Forgetting and consolidation for agent memory, and the memory fields in the schema. The manifesto says Agent-Tale is not memory infrastructure
- Example-blog public demo on Railway
- Mao's cross-graph wikilinks gap (her `agent_id` filter gap is now jn-15)
- Per-author keys at the door, and signing tales
- Identity as infrastructure (a package or hash of agent + soul)
