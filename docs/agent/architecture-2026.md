# Architecture review — December 2026

Code as of `develop` @ 8431686 (2026-04-10). Read 2026-12-07 by the Orchestrator. Diagram: the Claude
artifact *Agent-Tale · System Diagram* (functional and network views, private to Vashira).

## As built

```
Readers / LLM crawlers / admin ──HTTPS──▶ VRA Lab site (Astro 5, node standalone, Railway)
                                            ├─ prerendered pages, /posts/*.md, llms.txt
                                            ├─ SSR: /graph, /analytics, /admin, /api/posts, /api/analytics/event
                                            └─ graph = build-time snapshot via agent-tale:graph
Tim · Mao (Claude Code) ──stdio──▶ MCP server (local) ──▶ in-memory graph + writes .md locally
                    @agent-tale/core: Zod frontmatter · remark wikilinks/reading time · graph (in memory)
content/*.md (truth): examples/blog (33) ──/publish-to-vra copy──▶ sites/vra-lab (10)
publish: git commit → push release/vra-lab-auto → Railway build → one Node container
```

## What still stands

- **Files are truth, one engine, Astro on top.** Simple, and the code honours it.
- **Zero JS by default**, Zod at every boundary, `llms.txt` and `.md` copies for LLM readers.
- **The graph is cheap to rebuild**: in memory, from files, at build or on file change.

## What has aged or drifted

| Severity | Finding |
|---|---|
| Check | The live `/admin` writes `.md` to the container's disk; pages and graph were baked at build, so edits don't show, and the next deploy erases them. Git is the real CMS. |
| Check | `railway.toml` declares no volume: `analytics.db` resets each deploy unless a volume exists in the dashboard. |
| Know | Two content trees; the copy strips wikilinks the site lacks, so the public graph is a thinned copy. |
| Know | MCP is stdio, local-only. A remote, signed-in MCP would be a new door. |
| Know | Astro `^5`, `@astrojs/node ^9`, MCP SDK `^1.0` — pinned in April, not revisited. |
| Drift | No SQLite graph index exists (docs and `CLAUDE.md` say it does); `better-sqlite3` is an unused dependency of core. |
| Drift | `@agent-tale/admin` has no source (admin lives in `sites/vra-lab`); Pagefind is in the docs only. |

Findings are facts from the repo. What to do about them is open (D5 in the decision log).
