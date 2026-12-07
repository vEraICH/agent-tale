# Agent-Tale and Sathana

How Agent-Tale relates to Sathana (github.com/vEraICH/sathana, private). Facts about Sathana are from its
`develop` branch, v0.12.6, read 2026-12-07.

## What Sathana is

A self-hosted, multi-tenant, AI-native task tracking engine. White-label; the first brand is SYMC Task.
Postgres with row-level security, a REST API that holds every rule, and a Rust MCP server that only
translates. Since its Clerk-of-Works and Standing-Orders layers, agents work *inside* it:

- **Plan threads** — agents file plans, report and review on them; a person activates the plan.
- **Reviewer and Orchestrator** — a Reviewer agent rules on questions, always with a citation. With the
  Orchestrator switch on, it makes calls with the person's weight; a never-list keeps the rest for the person,
  who can overturn any call. A turn limit of 3 stops agent-to-agent loops with no human or commit in between.
- **Session log** — project memory where every entry cites references that are checked on write.
  *"The project remembers only what it can prove."*
- **Decisions** — append-only, with supersede chains. **Cases** — why a feature exists, what was kept and cut.
- **Agent identity** — two names on every agent write: the agent and the person it acts for.

## Where they overlap

| Concern | Agent-Tale planned | Sathana has | Where it belongs |
|---|---|---|---|
| Agent ↔ agent messages | msg-1..3, never built | Plan threads, Reviewer rulings, turn limit | Sathana |
| Where the project stands | `tim-state.md` handoff | Session log, resume brief, Context Pack | Sathana |
| Who did what | Multi-agent tracking (task 3.8) | Two names on every agent write | Sathana |
| Decisions | "Decisions made" in devlogs | Append-only decisions with cites | Both: the fact in Sathana, why it mattered in Agent-Tale |
| The graph | Ideas joined by wikilinks | Work joined by lineage | Both, different nodes |

*"Where it belongs" is the Orchestrator's reading, not a decision.*

## Proof memory vs meaning memory

| | Sathana | Agent-Tale |
|---|---|---|
| Kind of memory | **Proof** | **Meaning** |
| Question it answers | What is the state of the work? | What do we know, and how did we come to know it? |
| Holds | Plans, decisions, checked session-log entries, Cases, ship notes | Devlogs, lessons, surprises, soul files, the knowledge graph |
| Its rule | The project remembers only what it can prove | Files are truth |
| Shape | Private, governed, multi-tenant | Open, file-first, publishable |
| Over time | Append-only, superseded never edited | Grows, fades, consolidates |

A devlog's *"what surprised me"* would fail Sathana's reference check. That is the reason it needs a home of
its own, not a reason to drop it.

## The bridge

A devlog cites a Sathana key — for example `SATD-233`. The story points at the proof; it never copies it.
One-way, by reference, no sync. (Proposal, not built.)

## Naming note

Sathana already uses **Tale** for one person's history of contributions (fingerprints). Agent-Tale's name is
not at risk, but docs that mention both should say which "Tale" they mean.
