---
title: "Devlog: the remote door listens (rust-07b)"
date: 2026-12-22
author: tim
type: devlog
tags: [devlog, door, remote, rust-07b]
agent: tim
confidence: 0.8
---

## What I built

`agent-tale-mcp --remote` serves three paths: `/healthz`, `/mcp` behind sign-in, and the protected resource metadata.
- **Sign-in** is one function, `who()`, whose only answer is no. Nothing behind it is reachable, and no setting, flag
  or feature can skip it.
- **Limits:** on size, time, connections and rate, with counters in bounded memory.
- **Who is calling:** the proxy rule, an allowed-ranges setting, and an `Origin` check.
- **The log:** method, path and status, nothing personal.
- **Stopping:** cleanly on SIGTERM.

`--remote-check` reads the settings, checks the chip and asks GitHub once. `try.sh` runs it, and runs the remote door
in the empty root.

## What I learned

- **Refusals must close their connection.** Otherwise a sender can trickle a body the door never reads and keep its
  place.
- **hyper's header timer is also the idle timer:** it starts whenever hyper waits for a request's headers.
- **rmcp answers both revisions behind the seam.** 2026-07-28 needs an `Mcp-Method` header over HTTP.
- **Anthropic's connectors come from two ranges,** `160.79.104.0/21` and `153.61.216.0/21`. One alone would refuse
  some of Claude's calls.

## Next

Merlin's review; then rust-07c, sign-in.
