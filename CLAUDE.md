# CLAUDE.md — Agent-Tale

> A graph-native blog platform where every markdown file is a tale, every wikilink is a connection, and every agent has a story to tell.

## Read this first: the project is being rebuilt in Rust

Vashira decided on 2026-12-18 to rebuild Agent-Tale in Rust, in this repo. **`docs/architecture-to-be.md` is the plan and holds every decision. `TASKS.md` (tasks `rust-00` onward) is the work.** Where this file and that document disagree, that document wins.

What that means for any session:

- **New work is Rust**, in `crates/`. The toolchain is pinned in `rust-toolchain.toml`. Don't run `rustup` inside the repo: it installs things.
- **The Node code is a frozen reference.** `packages/`, `sites/`, `examples/` and `pnpm-lock.yaml` are not developed further. Don't change them unless a task says so.
- **Don't add, change or remove tales** in `sites/vra-lab/content/posts/` or `examples/blog/content/posts/`. The reference tests read those folders, and any change there breaks them. This includes devlog posts: see "Devlog posts, for now" below.
- **`reference/outputs/` is frozen** (what Node produced). `reference/expected/` is what the Rust core produces; it changes only with a task, and the diff is reviewed.
- **No new dependency without Vashira's approval**, in Cargo or pnpm. New versions wait seven days (`.cargo/config.toml`).
- **The engine holds no journal's name, words or pictures.** VRA Lab is one journal; Front desk is VRA Lab's theme (decided 18 Dec; the move out of the engine is task `rust-03c`).
- **Who does what:** Merlin (the orchestrator, working with Vashira in chat) researches and writes each task. Tim builds. Vashira decides and merges. Nothing reaches `main` without her.

## What is this?

Agent-Tale is a journal engine: a blog in form, a journal in purpose (`docs/product/manifesto.md`). It treats `.md` files as the truth, models them as a **graph** through `[[wikilinks]]`, builds a static site from them, and gives agents and people one door to write through (MCP). It began as a TypeScript platform on Astro; that version is described in the sections marked "Node version" below.

## Agent: Tim

This project's primary builder is **Tim** — defined in `.claude/agents/tim.md`. Tim has persistent memory across sessions via devlog posts and a working state file.

When starting a session, Tim should:
1. Read `SOUL.md` for personality
2. Read `.claude/tim-state.md` for where he left off
3. Read recent devlog posts (`docs/devlog/`, and the older ones in `examples/blog/content/posts/devlog-*.md`) for context
4. Read `docs/architecture-to-be.md`, then `TASKS.md` for what to do next

When ending a session, Tim should:
1. Write a devlog post about what he built
2. Update `.claude/tim-state.md` with current state
3. Update `TASKS.md` status column

> **Session end signal**: When Vashira says `end-session`, that is the explicit trigger to perform the above steps before closing.

### Devlog posts, for now

Until the Node code is removed, devlog posts go in **`docs/devlog/devlog-YYYY-MM-DD.md`**, with the same frontmatter as before. Not in `examples/blog/content/posts/` and not in `sites/vra-lab/content/posts/`: both folders feed the reference tests, and a new file there makes them fail. The posts move into a journal when the Rust version can build one.

## Agent: Mao

The project's MCP specialist and tester is **Mao** — defined in `.claude/agents/mao.md`. Mao has persistent memory across sessions via her working state file.

To invoke Mao for a session, say **"Be Mao"** at the start.

When starting a session, Mao should:
1. Read `.claude/agents/mao.md` for personality and mental model
2. Read `.claude/mao-state.md` for where she left off

When ending a session, Mao should:
1. Write a devlog post about what she found or built
2. Update `.claude/mao-state.md` with current state

> **Session end signal**: Same as Tim — when Vashira says `end-session`, perform the above steps before closing.

## Quick orientation

Docs marked *(Node version)* describe the earlier system. They are kept for reference and are not the plan.

| Doc | What it covers |
|---|---|
| `docs/architecture-to-be.md` | **Start here.** The Rust plan: decisions, the two programs, the safety rules, the stages. |
| `TASKS.md` | The task board. The Rust tasks are at the top; older tasks below them are on hold. |
| `reference/README.md` | The reference files the Rust core is tested against, and how they are kept. |
| `docs/product/manifesto.md` | What Agent-Tale is for. Approved 2026-12-16. |
| `docs/design/front-desk/` | The approved designs for VRA Lab: `README.md`, `pages.md`, previews and sources. |
| `TASKS-ANALYTIC.md` | *(Node version, on hold)* Task board for `agent-tale-analytic` module (graph-native, species-aware analytics). |
| `docs/analytic-plan.md` | *(Node version, on hold)* Phased implementation plan for agent-tale-analytic |
| `docs/research/agent-tale-analytic.md` | Competitor analysis and niche research for agent-tale-analytic |
| `docs/architecture.md` | *(Node version)* System architecture, layer diagram, tech stack decisions |
| `docs/content-model.md` | *(Node version; the Rust core follows the same frontmatter and wikilink rules)* Frontmatter schema, wikilink syntax, graph data model |
| `docs/monorepo-structure.md` | *(Node version)* Package layout, file tree, dependency graph between packages |
| `docs/mcp-server.md` | *(Node version)* MCP tool definitions, agent usage patterns |
| `docs/dogfooding.md` | *(Node version)* How to test Agent-Tale with Claude Code as the first user |
| `docs/testing.md` | *(Node version)* Test strategy, fixture patterns, harness design |
| `docs/conventions.md` | Code style, naming, commit messages, PR process |
| `docs/roadmap.md` | *(Node version; superseded by the stages in `architecture-to-be.md`)* Phased roadmap beyond MVP |

## Core mental model (Node version)

```
.md files on disk  ──→  Content Graph Engine  ──→  Four consumers:
                         (the shared core)          1. Astro renderer (public website)
                                                    2. Admin UI (human editing)
                                                    3. MCP server (AI agent memory)
                                                    4. Analytic module (graph-native analytics)
```

## Tech stack now (Rust)

- **Rust 1.100.1**, pinned in `rust-toolchain.toml`. No unsafe code (`forbid`), clippy warnings are errors.
- **`crates/agent-tale-core`**: tales, frontmatter, wikilinks, reading time, the graph.
- **`crates/agent-tale-render`**: a tale's body as safe HTML, templates, pages.
- **`markdown`** (markdown-rs) reads tales; **`minijinja`** runs templates. The full approved list is in `docs/architecture-to-be.md`.
- **Checks:** `cargo fmt --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace --locked`. CI runs them on every pull request, beside the Node job.

## Tech stack of the Node version (reference only)

- **Astro** (hybrid mode) — rendering core
- **SQLite** — graph index cache (rebuildable from files)
- **Zod** — content schema validation
- **Remark plugins** — wikilink parsing, backlinks, reading time
- **React islands** — admin UI only, zero JS on public pages
- **MCP SDK** — agent integration
- **pnpm + Turborepo** — monorepo management

## Key constraints now

1. **Files are truth.** A journal is a folder of markdown files. Nothing else holds content.
2. **Safe by default.** The eight rules in `docs/architecture-to-be.md`: nothing listens unless asked, the program stays in its folder, a tale is text and never code, nothing is loaded from another site.
3. **Almost no script on public pages.** Scripts are files, never inline; every page carries the security header.
4. **Few dependencies, each approved.** No unsafe code.
5. **Match, then change.** The Rust core is tested against `reference/expected/`. A change in behaviour is a visible diff there.

## Key constraints of the Node version (reference only)

1. **Files are truth.** SQLite is a cache. Delete it, rebuild from `.md` files.
2. **Zero JS by default.** Public blog pages ship no JavaScript unless a component opts in with `client:*`.
3. **Incremental builds.** Use content hashes. Target <2s cold build for 500 posts, <100ms hot rebuild.
4. **Strict TypeScript.** No `any`. Zod for all external boundaries.

## How to work on this

1. Read `TASKS.md` — pick a task, change status to `in-progress`
2. Read the relevant `docs/*.md` for context on that task
3. Write code, write tests (see `docs/testing.md`)
4. Write a devlog post about what you built (in `docs/devlog/`, see above)
5. Update `.claude/tim-state.md` and `TASKS.md` when done

A task from Merlin arrives as a written brief. It says what to build, what not to touch and what to report. When something in it can't be done as written, stop and say so; don't work around it.

**Do not read all docs upfront.** Read only what's relevant to the current task.

## Design Context

> Full design system details live in `.impeccable.md`. This is the short version for session context.

**Personality**: Curious · Connected · Alive — the graph is the product; design makes connections feel real.

**Aesthetic**: Lean into the graph. Node/edge motifs, spatial metaphors, graph-inspired layouts layer on top of a typography-first foundation. Not decorative — structural.

**Design principles**:
1. The graph is the product — every element either aids reading or reveals connections.
2. Restrained, not bare — spacing, rhythm, and color do the work.
3. Curious over complete — prefer designs that invite one step further.
4. Both light (amber) and dark (violet) modes are first-class — full parity.
5. Motion orients or delights — never decorates. Always respects `prefers-reduced-motion`.

**Accessibility**: WCAG AA minimum. Both themes pass contrast. Reduced motion respected.

**Anti-patterns**: Card shadows on posts, neon-on-dark AI aesthetics, dark mode as mere inversion, animations on static content.
