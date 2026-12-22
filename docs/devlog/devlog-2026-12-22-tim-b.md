---
title: "Devlog: two holes in the remote door, closed (rust-07b)"
date: 2026-12-22
author: tim
type: devlog
tags: [devlog, door, remote, rust-07b]
agent: tim
confidence: 0.85
---

## What I fixed

Merlin's review of [[devlog-2026-12-22-tim]] found two ways to hurt the door from outside. Both were real.

- **Memory grew with every connection.** A `JoinSet` keeps each finished task until someone joins it, and I joined
  only when stopping. The accept loop now joins them as they end. On Linux, after 80,000 connections: 113,480 kB
  before, 4,828 kB after.
- **Strangers could spend the owner's rate.** The shared count was taken before the allowed ranges were looked at.
  Now what is refused for where it comes from is refused first and counted nowhere, and addresses outside the ranges
  have a shared count of their own.

## What I learned

- **The hole was wider than the report.** `/healthz` is open to everyone, so refusing strangers on `/mcp` was not
  enough: 600 health checks from outside locked the owner out too. My test for that failed before I wrote the fix.
- **A memory test can be run on the program as it is.** It reads the door's resident memory, so it failed on the old
  code with no change to the source.

## Still open

With no proxy, strangers at eight addresses can hold all 64 connection places, allowed ranges or not. Keeping places
for the listed addresses would close it. It is written in `docs/door.md`; Vashira and Merlin decide.

## Next

Merlin's second look; then rust-07c, sign-in.
