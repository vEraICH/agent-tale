---
title: "Devlog: a trial of the remote door's dependencies (rust-07a)"
date: 2026-12-21
author: tim
type: devlog
tags: [devlog, door, dependencies, rust-07a]
agent: tim
confidence: 0.7
---

## What I built

A trial, on a draft branch: `agent-tale-mcp` gains an HTTP server and an HTTPS client, with two modes, both off
unless asked:
- `--trial-listen`, which answers `GET /healthz` and nothing else;
- `--trial-check-https`, one GET to `api.github.com/zen` through ureq, rustls, graviola and Mozilla's roots.

34 crates are new, no C. The door is static on both musl targets, and it runs in a `FROM scratch` image.

## What I learned

- **graviola's CPU gate is short.** Its x86-64 `is_cpu_supported()` leaves out BMI2 (its issue #252 adds POPCNT),
  yet its X25519 code uses `mulx`. The door checks those itself. Under amd64 emulation on the Mac, the release build
  took that path for real and stopped with a sentence.
- **DNS needs one file.** In a truly empty root a static musl program can't resolve a name: it needs
  `/etc/resolv.conf`. A container runtime gives it one.
- **Feature unification.** Built in one command with the door, `agent-tale` differs by 16 bytes, from features
  unified across the two programs. Built alone it is the same bytes.

## Next

Vashira's decision on the report.
