# Steering options

The directions raised on 2026-12-07. **None is decided.** Vashira has said she has a different focus in mind;
that focus will be added here when she sets it out.

## Directions raised by the Orchestrator

| | Direction | What it means | Risk |
|---|---|---|---|
| A | Publishing and digital garden | Remove the agent features. The best markdown garden that people and LLMs both read (`llms.txt`, `.md` endpoints). VRA Lab is the real user | Simplest; gives up the agent story |
| B | The agent's own memory | Sathana holds the team's work; Agent-Tale holds who an agent is across projects: soul, devlogs, forgetting and consolidation | Brushes against Sathana's session log |
| C | Sathana's narrative layer | Sathana's ship notes, decisions and Cases published as connected posts | Breaks both projects' core rules (files are truth / computed, never stored); needs a sync bridge kept forever |

## The Orchestrator's first recommendation (2026-12-07)

*Status: proposal. Vashira: "You did good on how to land Agent-Tale, but I have a different focus in mind."*

Direction **A plus B's memory tools**, in four moves:

1. **Ship v0.1.0** — tag it, publish `@agent-tale/core` and `@agent-tale/mcp-server`, so past work counts.
2. **Drop coordination** — retire msg-1..3, task 3.8 and the agent side of `analytic`. Sathana does this.
3. **Sharpen the meaning layer** — memory tools, soul files, forgetting and consolidation. VRA Lab as the public garden.
4. **One thin bridge, later** — devlogs cite Sathana keys. One-way, by reference, no sync.

C is kept as a possible one-way export feature, not as a direction.

## Vashira's focus (2026-12-07)

In her words, condensed:

- Agent-Tale started as **a blog**, written in TypeScript on Astro. That is the root objective.
- Tim (builder) and later Mao were created during the build. The memory layer over MCP came from asking Tim to
  write devlogs; Tim and Mao talking to each other came from curiosity. Claude Code had no subagents then.
- Claude Code now has orchestration and subagents, so a **family of agents has no practical use** here.
- **Agent persona is still worth exploring**: almost every harness treats an agent as a machine, not as an
  intelligent being. Personal assistants from AI labs may benefit from personification.
- Sathana is the harness she moved to. It works, but by design has little multi-agent interaction
  (token economics, one feature at a time).
- **Direction: back to the blog.** First step: see the current architecture and judge whether it still stands
  at the end of 2026. See [architecture-2026.md](architecture-2026.md).
