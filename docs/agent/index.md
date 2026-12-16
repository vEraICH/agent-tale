# Steering 2026 — agent context

> Branch: `features/steering-2026` · Started 2026-12-07 · **Stage: prep.** The discussion is open.
> Nothing in this folder is a decision until it shows up in [decision-log.md](decision-log.md) as `decided`.

This folder holds what came out of the December 2026 steering discussion between Vashira (architect) and
the Agent-Tale Orchestrator (Claude). It is written for agents first: read it before you propose work that
changes what Agent-Tale is for.

## Docs

| Doc | What it answers |
|---|---|
| [project-state.md](project-state.md) | What Agent-Tale is, what's built, what's unfinished, branches — as of Dec 2026 |
| [sathana-relationship.md](sathana-relationship.md) | How Agent-Tale relates to Sathana, where they overlap, proof memory vs meaning memory |
| [architecture-2026.md](architecture-2026.md) | The system as built (Apr 2026 code), drawn and reviewed in Dec 2026 — what still stands, what has aged |
| [visual-direction.md](visual-direction.md) | Taste board, the three visual directions, and what each risks |
| [steering-options.md](steering-options.md) | The directions on the table and the Orchestrator's first recommendation |
| [decision-log.md](decision-log.md) | What has been decided, what is open. Only Vashira moves an entry to `decided` |
| [steering-2026-explainer.pdf](steering-2026-explainer.pdf) | 4-page PDF of the explainer design (for reading on a phone) |

The explainer also exists as a design canvas in Claude: *Agent-Tale and Sathana* (private to Vashira).

## Roles in this discussion

- **Vashira** — architect. Sets direction and decides.
- **Merlin — the Orchestrator (Claude)** — named by Vashira; part of the crew since 2026-12-16, senior to Tim: writes Tim's tasks in `TASKS.md`, owns architecture and the Railway probe. Peer in the discussion. Gathers facts from both repos, writes them down here,
  raises suggestions. Does not decide.
- **Tim, Mao** — not part of the steering discussion. They pick up whatever is decided.

## Rules for this folder

1. **Facts and proposals are labelled apart.** Facts come from the repos and say where. Proposals say who made them.
2. **A proposal is not a decision.** The Orchestrator's recommendation in `steering-options.md` is one input;
   Vashira has said she has a different focus in mind.
3. **Append, don't rewrite history.** When a direction changes, add the new entry and mark the old one `superseded`.
