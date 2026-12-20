# Conventions

For the Rust engine. Rewritten on 2026-12-19 (fresh-02); the conventions of the earlier TypeScript version are at the
tag `node-final`.

## Rust

- Edition 2024, on the toolchain pinned in `rust-toolchain.toml`.
- No `unsafe`. The workspace forbids it.
- `cargo fmt` decides the layout. Clippy warnings are errors.
- A function that can fail returns `Result`. Don't `unwrap` or `expect` outside tests, unless the comment beside it
  says why it cannot fail.
- A problem in a journal is reported, not thrown: collect every problem and report them together, each with the file
  and a plain sentence. An error says what to do next.
- No clock and no network in a build. The same input gives the same bytes.
- Paths from a journal's settings stay inside the journal. Check after following links.
- Text from a tale, an author file or the settings is data. It is escaped wherever it is written, by the engine's own
  escaping, and never used as a template, a command or a path without a check.
- Arguments are read by hand: the programs have no argument-parsing dependency (D23).

## Naming

| Thing | Convention | Example |
|---|---|---|
| Crates | `agent-tale-<part>` | `agent-tale-render` |
| Files and modules | `snake_case` | `reading_time.rs` |
| Types and traits | `PascalCase` | `WikilinkData` |
| Functions and variables | `snake_case` | `build_graph` |
| Constants | `UPPER_SNAKE_CASE` | `WORDS_PER_MINUTE` |
| Tests | a sentence | `the_summary_counts_redirects_apart_from_pages` |
| Commands and flags | `kebab-case` | `agent-tale-mcp --read-only` |

**The engine's words.** The engine says *journal*, *tale*, *author*, *series*, *topic*, *the door*. It never holds a
journal's own name or words (D12); `crates/agent-tale-render/tests/the_line.rs` checks this.

## Where things go

- Logic lives in the library crates; a program is a thin wrapper that reads arguments and prints.
- A dependency belongs to the one crate that needs it. `rmcp` and `tokio` are only in `agent-tale-mcp`.
- Tests that read a whole journal go in a crate's `tests/` folder and read `fixtures/`. Small cases sit beside the
  code.
- `fixtures/` is frozen. A test that needs a new input makes it in a temporary folder.

## Tests

- Every rule has a test, and every refusal has a test of its message.
- A test for a safety rule tries to break the rule, with hostile input.
- A change in what the core produces shows up in `reference/expected/`. Regenerate it with
  `UPDATE_EXPECTED=1 cargo test --test reference`, read the diff, and commit it with the change.
- A page is compared with its approved design in `docs/design/`, at 390 and 1440 pixels wide.

## Writing for people

Messages, docs and pull requests are written in plain words: short sentences, the common word, no idiom. Many
readers use English as a second language. A message from a program says what happened and what to do.

## Commits

Conventional commits:

```
feat: redirects for old addresses (rust-06a)
fix: get-agent-tale.sh decides the folder before it makes anything
docs: the supply-chain rule, for Cargo
test: a withdrawn tale's text is in no built file
chore: the board after the relaunch
ci: one job, check, for the Rust engine
```

A scope is optional: `feat(door): …`. Name the task in brackets when there is one.

## Branches and pull requests

- Branch from `develop`: `feat/<task>`, `fix/<what>`, `docs/<what>`, `chore/<what>`.
- One task, one pull request, into `develop`. Separate commits when the steps can be reviewed apart.
- The description is the report the brief asked for: what was built, what was tried against it, test counts before
  and after, and what could not be done.
- `Cargo.lock` unchanged unless the task adds a dependency.
- Vashira merges. `develop` goes into `main` by a pull request, with a merge commit, not a squash. That happens only when a milestone in `ROADMAP.md` is met (D37), not after each task.
- `main` is protected: a pull request and two statuses, `check` and `dependencies`, are required, and nobody bypasses it.

## Dependencies

See `docs/agent/supply-chain.md`. In short: ask first, wait seven days, `--locked` everywhere.
