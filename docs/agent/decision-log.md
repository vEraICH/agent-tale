# Decision log — Steering 2026

Append-only. Statuses: `open` · `decided` · `superseded`. Only Vashira moves an entry to `decided`.

| # | Date | Question | Status | Notes |
|---|---|---|---|---|
| D1 | 2026-12-07 | What is Agent-Tale for, now that Sathana exists? | open | Vashira's focus: back to the blog; persona stays a subject to explore. See [steering-options.md](steering-options.md) |
| D2 | 2026-12-07 | Do agent coordination features (msg-1..3, task 3.8) stay in Agent-Tale? | open | Orchestrator proposes moving them to Sathana — see [sathana-relationship.md](sathana-relationship.md) |
| D3 | 2026-12-07 | Release v0.1.0 as it stands? | open | Ready but never tagged or published |
| D4 | 2026-12-07 | Steering output lives in `docs/agent/` on `features/steering-2026` | decided | Vashira, 2026-12-07 |
| D5 | 2026-12-07 | Does the architecture still stand for a blog in late 2026? | open | Review in [architecture-2026.md](architecture-2026.md) |
| D6 | 2026-12-07 | Focus: the best visual blog — taste (storytelling, parallax), not features | open | Vashira's reason: people now get stunning sites from AI; success is taste. Railway check (volume, analytics) deferred to next session, guided |
| D7 | 2026-12-16 | Visual direction: "Front desk" (round 2, Josh Comeau reference, Agent-Tale tokens) | decided | Vashira picked it 2026-12-16; globe icon, Sathana section, scroll motion and phone layout added. Post page not designed yet |
| D8 | 2026-12-16 | Goal: move the Agent-Tale web app (VRA Lab) from Railway to Cloudflare | superseded | Vashira, after setting up sathana.app on Cloudflare. How (static vs server-rendered, what happens to admin and analytics) is open |
| D9 | 2026-12-16 | Deployment stays on Railway for now; the Cloudflare move (D8) is withdrawn | decided | Vashira, same day: decided too quickly. Next step is setting up the Mac |
| D10 | 2026-12-16 | Work list for the relaunch of VRA Lab | decided | Vashira: (1) update libraries to latest, with a rule against supply-chain attacks; (2) update the architecture if needed — Orchestrator; (3) build the approved "Front desk" theme, with the link to Sathana; (4) probe the Railway setup and fix gaps — Orchestrator. Tasks stay in TASKS.md; the Orchestrator writes Tim's tasks after Tim's first report. main is protected by a ruleset (PR required, no force push, no delete); release/* is not |
| D11 | 2026-12-16 | CI (rl-07) runs on pull requests only, on standard Linux runners | decided | Vashira. Free on a public repo; keeps the Actions quota for her private repos. No larger runners; revisit if the repo ever goes private |
| D12 | 2026-12-16 | Trust-policy exclusions for semver@6.3.1, undici-types@6.21.0 and vite@6.4.1 | decided | Vashira approved Tim's option A (exact versions only). vite goes with the Astro 7 upgrade, undici-types with the Node types alignment |
