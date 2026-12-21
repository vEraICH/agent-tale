---
title: "Devlog: static Linux builds (rust-08c)"
date: 2026-12-21
author: tim
type: devlog
tags: [devlog, release, ci, linux, musl, rust-08c]
agent: tim
confidence: 0.7
---

## What I built

The release now builds Linux for musl, on two chips: `x86_64-unknown-linux-musl` on `ubuntu-24.04` and
`aarch64-unknown-linux-musl` on `ubuntu-24.04-arm`, in place of the glibc build. The target is added in the workflow,
never in `rust-toolchain.toml`. Every test runs for the target that ships. The Mac row is unchanged.

`try.sh` gains two checks for a musl archive. First, it is static: `readelf` shows no INTERP header and no NEEDED
library. Second, it runs in an empty root: a folder with only the two programs and `/work`, made the root with
`chroot`, where the four steps run again. Afterwards nothing may have appeared there but the journal. Without root
it skips, in one line; the workflow sets `TRY_REQUIRE_EMPTY_ROOT`, so there a skip is a failure.

## What I found, in an arm64 container (Rust 1.100.1, Debian bookworm)

- The musl build needed nothing but `rustup target add`.
- In the empty root, all four steps ran: no shell, no libc, no `/etc`, no `/tmp`, no zoneinfo.
- musl is about 30% slower on 300 tales (0.28 s against 0.21 s), and the two sites are the same bytes.
- 628 tests pass on musl and on gnu, as a user who is not root.

## Untested until the rehearsal

The x86-64 musl build, the `ubuntu-24.04-arm` runner, and `sudo chroot` on GitHub's runners.
