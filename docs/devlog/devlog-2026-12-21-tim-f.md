---
title: "Devlog: the container image (rust-08d)"
date: 2026-12-21
author: tim
type: devlog
tags: [devlog, release, ci, container, rust-08d]
agent: tim
confidence: 0.7
---

## What I built

A by-hand workflow, `image.yml`, makes `ghcr.io/veraich/agent-tale`, built from a published release's two static
Linux archives. `fetch` checks them against `SHA256SUMS` and GitHub's attestation, and refuses a draft or a version
already pushed. A rehearsal takes the archives from a Release rehearsal run instead. Each chip's image is built `FROM
scratch` on its own runner, tried, and handed on with `docker save`. `push` alone can write: it loads them, pushes a
per-chip tag each, and joins them under the version and `latest` with `docker buildx imagetools create`. Then it
attests.

The image holds `/usr/local/bin/agent-tale`, `/usr/local/bin/agent-tale-mcp` and `/LICENSE`. It runs as 65532, its
command is `agent-tale --help`, and it has no port and no volume.

## What I learned

- Two builds of the same archive give the same digest only with three things: the files' own times (`cp -p`), one
  tree copied whole so that its folders carry the release's time too, and no BuildKit provenance, which records the
  build's time.
- colima shares only the home folder: a mount from `/var/folders` becomes an empty folder that only root can write.
- On a Mac `uname -m` says `arm64`. Ask Docker for its chip instead.

## Untested until the rehearsal

The workflow itself, the x86-64 image, and the registry's words for a missing tag. That check fails closed.
