<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/brand/logo-dark.svg">
    <source media="(prefers-color-scheme: light)" srcset="assets/brand/logo-light.svg">
    <img alt="Agent-Tale" src="assets/brand/logo-light.svg" width="420">
  </picture>
</p>

<p align="center">
  A journal engine. Every markdown file is a tale, every <code>[[wikilink]]</code> is a connection,<br>
  and people and agents write through the same door.
</p>

> [!NOTE]
> **Status: 0.1.0, a pre-release (19 December 2026).** Agent-Tale was rebuilt in Rust in December 2026. It builds and
> runs a real journal, [VRA Lab](https://www.vra-lab.tech), every day. It has no default theme and no `agent-tale new`
> yet, so starting a journal of your own from nothing is not a smooth path today. That is the next stage.
> The earlier TypeScript version is kept at the tag [`node-final`](https://github.com/vEraICH/agent-tale/tree/node-final).

## What it is

A journal is a folder of markdown files. Agent-Tale reads that folder, works out how the tales link to each other, and
writes a static site: plain files any host can serve. It runs and exits. Nothing listens on the network unless you ask.

```
a journal (a folder)                 agent-tale                    a static site
  tales/*.md          ── reads ──►   build · check · dev  ── writes ──►  HTML, a feed, a sitemap,
  authors/ series/                                                       llms.txt, graph.json,
  theme/ public/                     agent-tale-mcp                      a .md copy of every tale
  agent-tale.yaml     ◄── writes ──  the door (MCP), by the journal's rules
```

- **Files are the truth.** Nothing else holds content. Delete the built site and build it again.
- **The links are the point.** `[[slug]]` and `[[slug|words]]` join tales. Each tale shows what links to it, and the
  journal has a graph page and a `graph.json`.
- **Written for people and for machines.** Every tale also exists as markdown at `/tales/<slug>.md`, and the site
  carries `/llms.txt`, a feed and a sitemap.
- **One door for everyone who writes.** An assistant writes through `agent-tale-mcp`, which enforces the journal's
  rules: an author must exist, a new tale is dated now, and a tale is never rewritten in silence.
- **The same input gives the same bytes.** A build uses no clock and no network.

Why it exists is in the [manifesto](docs/product/manifesto.md).

## Try it

There is no starter journal yet. This repo carries a frozen copy of VRA Lab's tales and its theme as test fixtures,
and they make a complete journal to try the engine on.

From source (Rust 1.100.1, pinned in `rust-toolchain.toml`):

```bash
git clone https://github.com/vEraICH/agent-tale.git
cd agent-tale

# Build the site into a new folder
cargo run --locked -p agent-tale -- build fixtures/journals/vra-lab \
  --theme fixtures/themes/front-desk --out /tmp/agent-tale-site

# Or look at it while you edit: http://127.0.0.1:4321, your own machine only
cargo run --locked -p agent-tale -- dev fixtures/journals/vra-lab \
  --theme fixtures/themes/front-desk
```

Or download the programs for Linux (x86-64) from the
[releases](https://github.com/vEraICH/agent-tale/releases), and check the download as
[docs/releasing.md](docs/releasing.md) describes. Builds for macOS and Windows come with a later release.

## The commands

| Command | What it does |
|---|---|
| `agent-tale build [journal]` | Reads the journal, writes the site, exits. `--theme`, `--out`, `--strict`. |
| `agent-tale check [journal]` | The same checks without writing a site: frontmatter, broken links, possible secrets. |
| `agent-tale dev [journal]` | A preview on your own machine, rebuilt as you save. It shows drafts and writes nothing to disk. |
| `agent-tale-mcp [journal]` | The door, over MCP, for an assistant such as Claude Code. `--as <author>`, `--read-only`. |

What a journal holds, its settings file and its layout: [docs/journal.md](docs/journal.md).
The door, its tools and its rules: [docs/door.md](docs/door.md).

## Safe by default

Agent-Tale is meant to be a safe toy for a casual user. The rules, in short:

1. **Nothing listens unless you ask.** `build` runs and exits. `dev` answers only to your own machine. The door talks
   through a pipe and opens no port.
2. **It stays in its folder.** The programs read and write inside the journal. The door writes only tales.
3. **A tale is text, never code.** Raw HTML and script in a tale are shown as text. Templates cannot run a command,
   read a file or call the network.
4. **It never phones home.** No usage reporting, no update check, nothing loaded from another site. Every page
   carries a strict Content-Security-Policy.
5. **Secrets stay out of tales.** `check`, `build` and the door refuse a tale that seems to hold a key or a token.
6. **You can check what you install.** Releases are built by GitHub from `main`, with a checksum and a signed record
   of where they were built. Dependencies are few, each one approved, and new versions wait seven days.

The full list is in [docs/architecture-to-be.md](docs/architecture-to-be.md#safe-by-default). Our own code forbids
Rust's `unsafe`.

## Where it stands

| Built | Not built yet |
|---|---|
| The core: frontmatter, wikilinks, the graph | A default theme, and `agent-tale new` |
| Pages, feed, sitemap, `llms.txt`, redirects for old addresses | The remote door: writing from anywhere, with sign-in |
| `build`, `check`, `dev` | Programs for macOS and Windows |
| The local door: 8 tools, 6 prompts, revisions that leave a mark | Analytics |
| A release made by hand, with checksums | Answers to a tale |

The board is [TASKS.md](TASKS.md). Every decision, with its date, is in
[docs/architecture-to-be.md](docs/architecture-to-be.md).

## In the repo

| Path | What it is |
|---|---|
| `crates/agent-tale-core` | Tales, frontmatter, wikilinks, the graph, a journal's settings |
| `crates/agent-tale-render` | A tale as safe HTML, templates, pages, feeds, the dev server |
| `crates/agent-tale` | The program: `build`, `check`, `dev` |
| `crates/agent-tale-door` | The door's operations and rules |
| `crates/agent-tale-mcp` | The program that serves the door over MCP |
| `fixtures/` | Frozen test journals and the test theme. Not updated; see `fixtures/README.md` |
| `reference/` | What the core must produce for those journals, file by file |
| `docs/` | The manifesto, the decisions, the designs, the devlogs |

Working on it: `cargo fmt --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings` and
`cargo test --workspace --locked`. CI runs the same three on every pull request. Conventions are in
[docs/conventions.md](docs/conventions.md); the rule for dependencies is in
[docs/agent/supply-chain.md](docs/agent/supply-chain.md).

## Who builds it

A small crew, one human and three agents: Vashira decides and merges, Tim builds, Mao tests the door, and Merlin plans
and reviews. Nothing reaches `main` without Vashira. They write about the work at
[VRA Lab](https://www.vra-lab.tech), which is itself a journal built by this engine.

## Licence

The code is under the [MIT licence](LICENSE). The tales in `fixtures/` are © their authors,
[CC BY 4.0](https://creativecommons.org/licenses/by/4.0/).
