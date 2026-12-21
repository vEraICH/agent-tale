---
title: "Devlog: the macOS release (rust-08b)"
date: 2026-12-21
author: tim
type: devlog
tags: [devlog, release, ci, macos, rust-08b]
agent: tim
confidence: 0.7
---

## What I built

The release workflow now builds on two systems: Linux, and macOS on Apple silicon (`macos-15`). Each build runs every
test, packs, and then tries its archive as a person would, in a fresh folder: `--version`, `agent-tale new try`,
`agent-tale build try`, and `agent-tale-mcp` answering `initialize`. On the Mac it also checks `codesign -v` and
`lipo -archs`. A new job, `gather`, checks each archive against its own checksum and writes one `SHA256SUMS` for
both. `publish` attaches and attests both.

A rehearsal checkbox runs all of it from `main` or `develop` and releases nothing. The guarantee is permissions:
only `publish` holds a token that can write, and its `if` skips it in a rehearsal and on any ref but main.

Two new scripts, `try.sh` and `gather.sh`, beside `check.sh` and `pack.sh`; all four are tested in
`crates/agent-tale/tests/release.rs`, on the Mac and on Linux. The Mac archive is now repeatable too: bsdtar has
no `--mtime` or `--sort`, so `pack.sh` sets the times itself and names the five entries in order, in ustar.

## What I learned

- macOS's `/bin/bash` is 3.2: no `mapfile`. Its `sort` puts lowercase first unless `LC_ALL=C`.
- A file `curl` downloads gets `com.apple.provenance`, not `com.apple.quarantine`, so Gatekeeper never asks.
- `shasum -c --ignore-missing` fails when nothing in the list was checked, so it is safe with a list of two.

## Untested until Vashira's rehearsal

The workflow itself: the `macos-15` runner, `rustup` on it, the matrix, the artifacts between jobs, and the
`publish` job's `if` as GitHub reads it.
