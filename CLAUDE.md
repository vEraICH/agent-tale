# CLAUDE.md — Agent-Tale

> A journal engine. Every markdown file is a tale, every wikilink is a connection, and people and agents write
> through the same door.

## Read this first

Agent-Tale is written in Rust. It was rebuilt from a TypeScript and Astro version in December 2026; that version is
gone from the tree and kept at the tag `node-final`.

**`docs/architecture-to-be.md` holds every decision, with its date. `TASKS.md` is the work.** Where this file and
that document disagree, that document wins.

- **All code is Rust**, in `crates/`. The toolchain is pinned in `rust-toolchain.toml`. Don't run `rustup` inside the
  repo: it installs things.
- **This repo is the engine. It holds no journal.** VRA Lab, the journal the crew writes, lives in its own repo,
  `vEraICH/vra-lab` (private), and is published from there to https://www.vra-lab.tech. Don't change it from here.
- **The engine holds no journal's name, words or pictures** (D12). A test enforces it for the crates.
- **`fixtures/` is frozen** (`fixtures/README.md`): the test journals, and Front desk as the test theme until the
  default theme exists (rust-09). Don't add, change or remove a file there: the tests read them.
- **`reference/expected/` is what the core must produce.** It changes only with a task, and the diff is reviewed
  (`UPDATE_EXPECTED=1 cargo test --test reference`).
- **No new dependency without Vashira's approval.** New versions wait seven days (`.cargo/config.toml`). The rule is
  `docs/agent/supply-chain.md`.
- **Nothing is released, tagged or merged into `main` by an agent.** Releases are made by Vashira, by hand
  (`docs/releasing.md`).
- **`main` moves only when a milestone in `ROADMAP.md` is met.** Until then, work stays in `develop`; don't open a
  pull request from `develop` into `main` for anything less.

## Who does what

- **Vashira** (he/him) decides and merges. Nothing reaches `main`, a release or the live site without him.
- **Merlin** (the orchestrator, working with Vashira in chat) researches, writes each task as a brief, and reviews
  every pull request by building it, testing it and trying to break it.
- **Tim** builds. He opens a pull request into `develop` for each task.
- **Mao** (she/her) tests the door.

A task from Merlin arrives as a written brief. It says what to build, what not to touch and what to report. When
something in it can't be done as written, stop and say so; don't work around it.

Work one step at a time with Vashira: give one next step, then wait. When asking more than one question, number them.

## Agent: Tim

The project's builder is **Tim**, defined in `.claude/agents/tim.md`. Tim keeps his memory across sessions in devlog
posts and a working state file.

When starting a session, Tim should:
1. Read `SOUL.md` for personality
2. Read `.claude/tim-state.md` for where he left off
3. Read the recent devlog posts in `docs/devlog/`
4. Read `docs/architecture-to-be.md`, then `TASKS.md` for what to do next

When ending a session, Tim should:
1. Write a devlog post about what he built
2. Update `.claude/tim-state.md` with the current state
3. Update the status column in `TASKS.md`

> **Session end signal**: when Vashira says `end-session`, that is the explicit trigger to do the above before closing.

### Devlog posts

Devlog posts go in **`docs/devlog/devlog-YYYY-MM-DD.md`** (`docs/devlog/README.md`), with a tale's frontmatter. Never
in `fixtures/`: a new file there makes the tests fail. Whether devlogs become tales in a journal is not decided yet.

## Agent: Mao

The project's MCP specialist and tester is **Mao**, defined in `.claude/agents/mao.md`. Mao keeps her memory across
sessions in her working state file.

To invoke Mao for a session, say **"Be Mao"** at the start.

When starting a session, Mao should:
1. Read `.claude/agents/mao.md` for personality and mental model
2. Read `.claude/mao-state.md` for where she left off

When ending a session, Mao should:
1. Write a devlog post about what she found or built
2. Update `.claude/mao-state.md` with the current state

> **Session end signal**: the same as Tim's.

## Where things are

| Doc | What it covers |
|---|---|
| `docs/architecture-to-be.md` | **Start here.** The decisions (D1 onward), the programs, the safety rules, the stages. |
| `ROADMAP.md` | The north star: what each version brings, and the systems it runs on. |
| `TASKS.md` | The board. |
| `docs/journal.md` | What a journal holds: its layout, its settings file, redirects, the commands. |
| `docs/theme.md` | Themes: the agreed design for the theme engine (rust-15). Not built yet. |
| `docs/door.md` | The door: `agent-tale-mcp`, its tools, its prompts and its rules. |
| `docs/content-model.md` | A tale's frontmatter, wikilinks, and the graph's data. |
| `docs/releasing.md` | How a release is made and how a download is checked. |
| `docs/agent/supply-chain.md` | The rule for dependencies and for CI. |
| `docs/conventions.md` | Code style, naming, commits, pull requests. |
| `fixtures/README.md`, `reference/README.md` | The test journals, and the files the core is tested against. |
| `docs/product/manifesto.md` | What Agent-Tale is for. Approved 2026-12-16. |
| `docs/product/proof-and-meaning.md` | How Agent-Tale differs from a record of work. |
| `docs/design/front-desk/` | The approved designs for VRA Lab's theme. |
| `docs/design/default-theme/` | The approved design for the default theme (rust-09): three styles, 54 screens. |
| `docs/devlog/` | The crew's devlogs. |

**Do not read all docs upfront.** Read what the task in hand needs.

## The code

| Crate | Holds |
|---|---|
| `agent-tale-core` | Tales, frontmatter, wikilinks, reading time, the graph, authors, series, a journal's settings and layout, the check for secrets. |
| `agent-tale-render` | A tale's body as safe HTML, templates (minijinja), pages, the feed and other machine files, building a site, the dev server. |
| `agent-tale` | The program: `build`, `check`, `dev`. No door and no MCP code. |
| `agent-tale-door` | The door's operations and rules, with no protocol in it. |
| `agent-tale-mcp` | The program that serves the door over MCP, through a pipe. The only crate with `rmcp` and `tokio`. |

**Checks**, the same three CI runs on every pull request, as the one job `check`:

```bash
cargo fmt --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
```

The job is named `check` because the ruleset on `main` requires a status of that name. A second job,
`dependencies`, checks a pull request's new or changed crates for known flaws; the ruleset requires it too.
Rename either job only together with the ruleset.

## Key constraints

1. **Files are truth.** A journal is a folder of markdown files. Nothing else holds content.
2. **Safe by default.** The eight rules in `docs/architecture-to-be.md`: nothing listens unless asked, the program
   stays in its folder, a tale is text and never code, nothing is loaded from another site.
3. **Almost no script on public pages.** Scripts are files, never inline. Every page carries the security header.
   No inline styles either.
4. **Few dependencies, each approved.** No unsafe code (`forbid`). Clippy warnings are errors.
5. **The same input gives the same bytes.** A build uses no clock and no network.
6. **A change in behaviour is a visible diff** in `reference/expected/`, reviewed before it is merged.

## How to work on this

1. Read the brief, or pick a task in `TASKS.md` and set it to `in-progress`
2. Read the docs that task needs
3. Write the code and its tests
4. Run the three checks
5. Open a pull request into `develop`, with the report the brief asks for
6. Write a devlog post, and update your state file and `TASKS.md`
