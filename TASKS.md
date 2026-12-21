# TASKS.md — Agent-Tale Task Board

> The primary coordination file. Update status as you work.
> Read the Context Doc for a task ONLY when you pick it up — don't preload everything.
> Written by Merlin (the Orchestrator) on 2026-12-16 from Tim's return report. Direction and decisions: `docs/agent/decision-log.md` (branch `features/steering-2026` until merged).
> Product direction: `docs/product/manifesto.md` (approved 2026-12-16). Agent-Tale is a journal: a blog in form, a journal in purpose.
> Older boards: `docs/task/archive-20261216.md` (the v0.1.0 board, April 2026) and `docs/task/archive-20260407.md`.

> **The roadmap is [`ROADMAP.md`](ROADMAP.md)** (D37): what each version brings. `main` moves only when a milestone
> is met; until then, work stays in `develop`.

## Direction change, 2026-12-18: rebuild in Rust

Vashira decided on 2026-12-18 to rebuild Agent-Tale in Rust, in this repo, with a fresh start. The plan and every
decision are in `docs/architecture-to-be.md`. Until this board is rewritten for it:

- **The older Node board is deleted** (fresh-01): the relaunch stages 0–6 (`rl-` and `jn-` tasks), on hold since 18 Dec. The tag `node-final` keeps it: `git show node-final:TASKS.md`.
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
| rust-05d | A cover through the door: `write_tale` and `revise_tale` take `cover` and `cover_alt`, `read_tale` shows them | Tim | review | rust-09b | `docs/door.md`, `docs/content-model.md`, `docs/architecture-to-be.md` (D26, D45) | Branch `feat/rust-05d-door-cover`. The door still adds no picture: a cover must already be in `public/` |
| rust-05e | A tale's language through the door: `write_tale` takes `lang`, and a correction or a replacement may set, change or take it away, under the core's rule. Today only a person editing the file can give a tale its language (found in rust-09d) | Tim | pending | rust-09d | `docs/door.md`, `docs/content-model.md`, `docs/architecture-to-be.md` (D36, D47) | Small, in the manner of rust-05d. Mao tests it |
| rust-05f | The `assist-tale` prompt: the assistant drafts the whole tale from what the person says, invents nothing about them, leaves no hole, and publishes it only when they approve, ending with a fixed line that tells the reader. `new-tale` points to it. Under `--as`, the door names its author by name, not by file (found by Vashira, 21 Dec) | Tim | review | rust-09e | `docs/door.md` | Branch `feat/rust-05f-assist-tale`. No new tool, no change to the door crate's rules or the tools' schemas. Mao tests it |
| rust-06a | Redirects for old addresses | Tim | completed | rust-05c | `docs/journal.md`; `docs/architecture-to-be.md` (D30) | PR #44. `redirects:` in the settings; a small page at each old address |
| rust-08a | A release of the two programs, built by GitHub, with checksums | Tim | completed | rust-06a | `docs/releasing.md`; `docs/architecture-to-be.md` (D29, D31) | PR #45. Released as 0.1.0 on 19 Dec (a pre-release), from main by hand; the journal's repo downloads it |
| rust-08b | The macOS release: the release workflow builds for macOS on Apple silicon (`macos-15`) beside Linux, tries each archive as a person would, gathers one `SHA256SUMS` for both, and can run as a rehearsal that releases nothing (from `main` or `develop`) | Tim | review | rust-08a, rust-09 | `docs/releasing.md`, `.github/workflows/release.yml`, `ROADMAP.md` ("Systems") | Branch `feat/rust-08b-macos-release`. Not signed with a Developer ID or notarized in 0.2.0 (Vashira, 21 Dec); installed from Terminal with `curl`. The workflow is untested until Vashira's first rehearsal |
| rust-06b | VRA Lab in its own repo | Tim | completed | rust-08a | `docs/architecture-to-be.md` (D29) | `vEraICH/vra-lab` PR #1, private for now: the journal in the default layout, its 33 old addresses, checked on every pull request with the released program, downloaded and verified |
| rust-06c | Go live: Pages, the domain, the old site off | Tim (the workflow), Vashira with Merlin (Pages, the domain) | completed | rust-06b | `docs/architecture-to-be.md` (D29) | `vEraICH/vra-lab` PR #2. Live on 19 Dec 2026: https://www.vra-lab.tech is served by GitHub Pages from `vra-lab`, published on a merge into `main`; the domain is verified, `www` points at GitHub, HTTPS is enforced. Left for Vashira: switch the old site on Railway off and remove its DNS row, after a day or two |
| rust-07 | The remote door, added to the same program, `agent-tale-mcp` (D25). 0.2.0: sign-in, a tale arrives as a commit with its author, limits on size and rate. 0.3.0: answers from readers, and the editor | Tim | pending | rust-09, rust-08; two open questions first | `ROADMAP.md`, `docs/architecture-to-be.md` (D25, D37) | 0.2.0 part 5. Open before a brief: where it runs (a container is the leading answer) and how people sign in. Its check: a tale written from a phone reaches VRA Lab |
| rust-08 | More systems. 0.2.0: macOS on ARM, a static Linux build (musl) for x86-64 and ARM, a container image for both. 0.3.0 ("universal"): Windows, macOS on Intel, installing through a package manager | Tim | pending | rust-09 | `ROADMAP.md` ("Systems"), `docs/releasing.md`, `docs/architecture-to-be.md` (D31, D37) | 0.2.0 part 4. rust-08a, the Linux release of the two programs, is done. To decide in the brief: signing on macOS, and GitHub's registry for the image. To check: the remote door's network code builds for musl |
| rust-09 | The default theme for Agent-Tale: one theme, three styles (`modern`, `news`, `diary`) | Tim | completed | rust-15, rust-16, then five briefs | `docs/architecture-to-be.md` (D12, D35, D36), `docs/design/default-theme/` | 0.2.0 part 3. `agent-tale new` comes with it (D23). In design with Vashira since 20 Dec: the direction is approved at phone width, and Thai is supported from the first version (D36: companion fonts, the theme's words by `language`, a `calendar` setting, a tale's own language). **The design is approved** (Vashira, 20 Dec; D39, D43): 84 screens in `docs/design/default-theme/`, every page for all three styles on a phone and on desktop, dark mode with a control in the footer, a live map, and `news`'s menu and no-cover states. It is built as an ordinary theme on the theme engine (D40), in five briefs (four until 20 Dec, when the second was split): 09a the built-in theme and `modern`; 09b the groundwork in `modern` (files that go with a choice, D44; a tale's cover, D45; dark mode and its control); 09c `news` and `diary`; 09d the map and Thai; 09e `agent-tale new`. **rust-09a is merged** (#75, 20 Dec): the theme built into the program, in `modern`, light, every page, with its Thai words; tested with the design's sample journal, The Working Draft. **rust-09b is merged** (#78): files that go with a choice (D44), a tale's cover (D45), dark mode and its control in `modern`, and a tap area of 44 pixels for a tale's title in a list. The cover through the door is rust-05d, merged (#79). **rust-09c is merged** (#80): the styles `news` and `diary`, each in light and dark, and what they need from the engine (`site.series`, `site.latest`, `readout.authors`, `readout.first_tale`, `tale.series.parts`, `linked_from_count`). **rust-09d is merged** (#81, 21 Dec): the live map, a tale's own language (`lang`), Thai fonts and spacing (D47), D44 lists of folders. **rust-09e is merged** (#83, 21 Dec): `agent-tale new` (D48), and `modern`'s own stylesheet. **The default theme is finished**; moving the tests off Front desk is rust-18 |
| rust-10 | Export a series as a folder of its tales in reading order | Tim | pending | after the relaunch | `docs/architecture-to-be.md` (D17) | 0.3.0. Vashira, 18 Dec |
| rust-11 | Sharing a tale: a share picture for each tale (a separate optional program), and plain share links on the tale page | Tim | pending | after the relaunch | `docs/architecture-to-be.md` (D20, D33) | 0.3.0. Not inside `agent-tale`: drawing text into a picture would add about 75 crates, as many as the whole project has today. The design is approved (`docs/design/front-desk/pages.md`, "Icon, tab icon and share image") Widened on 19 Dec (D33): share links to the networks are ordinary links, with no script and nothing loaded from those networks |
| fresh-01 | The fresh start: the Node code is removed | Tim | completed | rust-06c | `docs/architecture-to-be.md` (D32), `fixtures/README.md` | Tag `node-final` on `9629bab`. The test tales and Front desk are frozen fixtures; CI is one job, `check` |
| fresh-02 | The documents, rewritten for the Rust engine | Merlin | completed | fresh-01 | — | Rewritten for Rust: `README.md`, `CLAUDE.md`, `docs/agent/supply-chain.md`, `docs/conventions.md`, `docs/content-model.md`. Updated: the status of `docs/architecture-to-be.md`, Tim's and Mao's agent files (paths only). New: `docs/product/proof-and-meaning.md`. Removed: `.impeccable.md` |
| fresh-03 | The merged branches are deleted | Tim | completed | fresh-01 | — | 19 Dec, deleted by Vashira from Tim's checked list. Engine: 61 branches → 6 (`main`, `develop`, `feat/sec-01-dependency-review`, three `release/vra-lab-*` kept for Railway); 55 deleted, three of them unmerged by decision (`feat/rl-23-shell`, `features/steering-2026`, `hotfix/image-passthrough`). `vra-lab`: 6 → 1 (`main`). Tags untouched |
| rust-12 | Analytics for the Rust engine, planned fresh | — | pending | after the fresh start | — | Not placed in a version yet. Vashira, 19 Dec |
| rust-13 | Announcing new tales on social networks, as a separate optional program | — | pending | rust-09, rust-11 | `docs/architecture-to-be.md` (D33) | 0.3.0. Vashira, 19 Dec. Research first: each network's current terms and cost. Open networks first (Mastodon, Bluesky); Instagram takes no links, so it stays a picture posted by hand |
| rust-14 | A quick-start page: from nothing to a journal on your own machine in five minutes, written down and timed | — | pending | rust-09, rust-08 | `ROADMAP.md`, `docs/architecture-to-be.md` (D37) | 0.2.0 part 6. Its check: someone who is not us follows it without help |
| rust-15 | A theme engine in three layers (the journal's intent, what a theme supports, a theme's look-only options): a theme's own description, a `theme:` section in the settings, the written contract, the security header owned by the engine | Tim | completed | the brief | `docs/theme.md`, `docs/architecture-to-be.md` (D40, D41) | 0.2.0 part 1. Found on 20 Dec: the header is written in the theme's own template today, so a theme could weaken it. Built on branch `feat/rust-15-theme-engine`, pull request into `develop`: `theme.yaml`, `theme:`, the contract written in `docs/theme.md`, the header written by the engine, and `build` and `check` reading every page they write. Front desk passes every check; its pages differ from `develop`'s only in where the header sits. Merged in #70 (20 Dec). Merlin's review found four changes, which are rust-15a |
| rust-15a | After the review of rust-15: a script file's name whatever its letters; six silent cases reported by `check` (media, a manifest, `ping`, an SVG `use`, a refresh that leads away, `dns-prefetch`); pictures only from the journal's own site (`img-src 'self' data:`); one line about a journal's own HTML in `public/` | Tim | review | — | Merlin's note of 20 Dec, `docs/theme.md` | 0.2.0 part 1. Decided by Vashira on 20 Dec. Before rust-16 Built on branch `feat/rust-15a-theme-engine-review`, pull request into `develop`. Both fixture journals give no finding; their pages differ from `develop`'s only in the header line |
| rust-16 | Front desk on the theme engine, as VRA Lab's own theme and the first custom one | Tim | review | rust-15 | `docs/theme.md`, `docs/architecture-to-be.md` (D40 to D42) | 0.2.0 part 2. Its check: VRA Lab builds to the same pages as before. It adds the journal's vocabulary (D42: `spotlight`, `greeting`, `about`, `elsewhere`, and `calendar` beside `language`), moves VRA Lab's own words out of Front desk into settings, gives Front desk two switches (the robot, the readout) and removes `extra` Built on branch `feat/rust-16-vocabulary`, pull request into `develop`: the five words, `supports` warnings, `extra` an error, Front desk drawn from the settings with two options (`robot`, `readout`), and the board as two pictures in VRA Lab's `public/`. VRA Lab's pages differ only on the home page, where the board is a picture |
| rust-16b | VRA Lab's repo (`vEraICH/vra-lab`) moves at 0.2.0: its theme, its settings and the two board pictures are brought across then from these fixtures (`fixtures/themes/front-desk/`, `fixtures/journals/vra-lab/agent-tale.yaml` and `public/images/sathana-board*.png`). Until then it builds with release 0.1.0, untouched | Tim | pending | rust-16, the 0.2.0 release | `docs/theme.md`, `docs/journal.md` | Its settings' `extra` must go in the same change, or 0.2.0 refuses them |
| rust-17 | An open question, then a task: how a tale says it is a retelling of another. The manifesto describes retelling (a new tale that links back to the first); nothing in a tale's frontmatter states it, so a theme cannot show it. The design drew the word "Retelling" in "Linked from"; the default theme leaves it out until this is decided | — | pending | a decision by Vashira first | `docs/product/manifesto.md` ("Retelling"), `docs/content-model.md`, `docs/design/default-theme/README.md` | Not placed in a version. Found in the review of rust-09a, 20 Dec |
| rust-18 | The tests move off Front desk: the render and program tests that read `fixtures/themes/front-desk/` and `fixtures/journals/vra-lab/` move to the default theme and The Working Draft, and the frozen copies are deleted (D12: the engine holds no journal's name, words or pictures) | Tim | pending | rust-16b | `fixtures/README.md`, `docs/architecture-to-be.md` (D12, D48) | Not before VRA Lab's repo has taken its theme from these fixtures. Until then Merlin's byte check in every review reads them |
| sec-01 | Check a pull request's new dependencies for known flaws: the `dependencies` job | Tim | completed | — | `docs/agent/supply-chain.md` ("Known flaws"), `docs/architecture-to-be.md` (D34) | GitHub's dependency review action v5.0.1, pinned by SHA; fails on any severity. `check` unchanged. Merged in #57. Proven by #58 (closed unmerged): `smallvec 0.6.13` failed the job. Required on `main` by the ruleset since 19 Dec |

## Ready for contribution (towards 1.0.0)

Work that matters once people outside the crew send pull requests. Vashira expects that state around the first major version, a long way off.

| # | Task | Owner | Status | Depends | Context Doc | Notes |
|---|---|---|---|---|---|---|
| ready-01 | `cargo deny` in CI: advisories, licences, banned crates, sources | — | pending | — | `docs/agent/supply-chain.md` ("Known flaws"), `docs/architecture-to-be.md` (D34) | Its sources check would enforce supply-chain rule 7 (the registry only) by machine |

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
