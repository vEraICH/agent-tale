# Tim's Working State

> This file is maintained by Tim at the end of each session.
> It's a snapshot, not a log. Overwrite entirely each session.

## Current focus

**Relaunch VRA Lab, Stage 2 (library updates).** The board is `TASKS.md`. Direction is
`docs/product/manifesto.md`: Agent-Tale is a journal. No `jn-` task has been started.

## Last session (2026-12-17): rl-10, Step A

- Branch `chore/deps-step-a`, pull request into `develop`. Status `review`; Vashira merges.
- Minor and patch updates for MCP SDK, Tailwind, Turbo, React, CodeMirror, `@clack/prompts`, mdast/unist
  utils and `d3-force`. `pnpm-workspace.yaml` untouched; all three `trustPolicyExclude` entries are still needed.
- One code change: `exitIfCancelled` in `packages/create-agent-tale/src/prompts.ts` uses clack's
  `CANCEL_SYMBOL` type, because 1.9 no longer returns a plain `symbol`.
- 190 tests pass (core 63, theme-default 55, mcp-server 48, analytic 14, create-agent-tale 10).
  `astro-integration` has no tests.

## Next

1. rl-33: pnpm 11.29.1, not before 2026-12-17 19:51 UTC.
2. rl-11: Astro 5 → 7, one major at a time, after rl-10 is merged.

## Good to know

- Tests don't cover the browser islands or the CLI prompts. For upgrades, also open `/graph`, a post, and
  `/admin/posts/<slug>` (the editor needs `ADMIN_SECRET`), and press Ctrl+C in the create CLI.
- `astro-cid-*` ids depend on the checkout path, so ignore them when comparing two builds.
- `examples/blog` does not build (rl-12); CI skips it, and so do local checks.
- This machine runs Node 24; CI and Railway run Node 22.
- Work on a branch off `develop`; never push to `develop` or `main`.
- No devlog at session end: that rule is being removed (rl-19).
