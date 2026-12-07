# Project state — December 2026

Snapshot taken 2026-12-07 from the GitHub repo. Nothing has been committed since 2026-04-10.

## What Agent-Tale is

A file-first, graph-native blog platform in TypeScript. Every markdown file is a node, every `[[wikilink]]`
is an edge. Markdown on disk is the truth; SQLite is a cache you can delete and rebuild. An MCP server lets
agents read, write and remember inside the same graph people read.

## What's built (on `develop`)

| Area | What exists | Where |
|---|---|---|
| Graph engine | Wikilinks, backlinks, related posts by 2-hop neighbours, orphans | `packages/core` |
| Rendering | Astro integration, `theme-default`, `theme-vra-lab` | `packages/astro-integration`, `packages/theme-*` |
| Admin | Browser-based admin (early) | `packages/admin` |
| Scaffolding | `create-agent-tale` CLI | `packages/create-agent-tale` |
| MCP server | 11 tools: `write_post`, `read_post`, `search`, `get_backlinks`, `get_graph_neighborhood`, `suggest_links`, `get_orphans`, `get_recent`, `store_memory`, `retrieve_memory`, `get_memory_context`. File watcher with in-memory `GraphCache` | `packages/mcp-server` |
| Analytics | Graph health (PageRank, betweenness, connectivity), event store tagging readers as human / agent / crawler | `packages/analytic`, `TASKS-ANALYTIC.md` |
| Showcase | VRA Lab, live at https://www.vra-lab.tech — `llms.txt`, markdown copy of every post, graph page, analytics page | `sites/vra-lab` |
| Tests | 125 passing at last session | — |

## The agents

| Agent | Role | Memory |
|---|---|---|
| Tim | Builder | `SOUL.md`, `.claude/agents/tim.md`, `.claude/tim-state.md`, devlogs |
| Mao | MCP specialist, stress-tester | `.claude/agents/mao.md`, `.claude/mao-state.md`, devlogs |

19 devlogs in `examples/blog/content/posts/`. Agent memories in `examples/blog/content/memory/`.

## Unfinished threads

- **v0.1.0 was never released.** No git tag, no npm publish. Tim's state file lists the remaining steps:
  sanity check, Railway service for the example blog, tag, GitHub release, publish `@agent-tale/core` and
  `@agent-tale/mcp-server`.
- **Agent messaging (msg-1..3)** — designed with Mao in `docs/research/agent-communication.md`, never built.
  Tim had not yet replied to Mao's notes.
- **Mao's two gaps** for v0.2.0: cross-graph wikilinks dropped from the neighbourhood; `agent_id` filter not
  applied before the pagination limit.
- **Forgetting and consolidation** — proposed (a `last_recalled` field with ~90-day decay; a `consolidates:`
  field on summary posts), not on the task board.

## Branches

| Branch | Last commit | Notes |
|---|---|---|
| `develop` | 2026-04-10 | Newest work (Mao's first session) |
| `main` | 2026-04-09 | One day behind `develop` |
| `release/vra-lab-auto` | 2026-04-10 | Deploys the live VRA Lab |
| `release/vra-lab-prd2` | 2026-04-10 | v0.1.0 prep |
| `release/vra-lab-hot` | 2026-04-06 | Sprint 2: SEO, OG images, LLM-friendly content |
| `features/steering-2026` | 2026-12-07 | This discussion |

No tags.
