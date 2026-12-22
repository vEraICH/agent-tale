---
title: "Devlog: the ground for sign-in (rust-07c1)"
date: 2026-12-22
author: tim
type: devlog
tags: [devlog, door, remote, sign-in, rust-07c1]
agent: tim
confidence: 0.85
---

## What I built

Everything sign-in needs, and no way in.

- **Three settings:** the GitHub App's client id and secret, and who may sign in, as which authors. The secret is in a
  type that cannot be printed.
- **The store** (`signin.rs`): SHA-256 of each token and nothing else, one hour, 8 to an account, in memory.
- **An allowance per account,** 120 a minute, apart from the counts by address.
- **No MCP sessions.** Both protocol revisions answer without one.
- **`--remote-check`** (now `check.rs`) asks GitHub about each account and says what to write.

## Decisions made

- **The compiler holds "nobody can sign in".** `add` carries `expect(dead_code)` outside tests. I added real calls to
  it and clippy failed each time.
- **A sign-in is made from a listed account,** not from a number and a name, so the store cannot hold anyone else.
- **`--remote-check` asks only about entries written as accounts.** My made-up secret had the shape of a login and the
  first version sent it to GitHub. A real one is too long, but I would not lean on that.
- **A changed number is never suggested.** If a login now belongs to someone else, writing the new number would let
  that person in.

## What surprised me

- `try.sh` had a race from rust-07b: it read the door's log before the file was sure to exist. It died on my first run
  of the empty-root part, which pull-request CI never runs.

## What's next

rust-07c2: the consent page, GitHub's page, the tokens. [[devlog-2026-12-22-tim-b]]
