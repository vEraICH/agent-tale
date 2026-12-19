# Reference files

What the Rust core (`crates/agent-tale-core`) is tested against.

| Folder | What it holds | Changes when |
|---|---|---|
| `corpora/edge-cases/` | Small tales, one odd case each. The comment in each says what it tests. | Never without a task: they are test input. |
| `expected/` | What the Rust core produces for each corpus. Board task rust-02b. | With every change to the Rust core that changes its output, in the same commit. |

Do not edit `expected/` by hand.

## Where the Node record went

Until the fresh start (fresh-01) this folder also held `outputs/`: what the Node core
(`@agent-tale/core`) produced, made by `packages/core/scripts/export-reference.ts` (board task rust-01).
`expected/` began as a copy of it. Both are kept at the tag **`node-final`**:
`git show node-final:reference/README.md` describes them, and `git ls-tree -r node-final reference/outputs`
lists the files.

## What is here

```
reference/
  corpora/edge-cases/        small tales, one odd case each
  expected/<corpus>/
    graph.json               the graph the core builds
    traverse.json            what the graph answers for every slug
    tales/<slug>.json        one tale: frontmatter, wikilinks, reading time, content hash
```

The three corpora:

| Corpus | Folder |
|---|---|
| `vra-lab` | `fixtures/journals/vra-lab/content/posts` (VRA Lab's tales, frozen) |
| `examples-blog` | `fixtures/journals/examples-blog/content/posts` |
| `edge-cases` | `reference/corpora/edge-cases` |

The first two are frozen copies taken at `node-final` (`fixtures/README.md`).

### `graph.json`

- `nodes`: every node, as an array sorted by slug.
- `edges`: in the order the builder made them.
- `errors`: in the order the builder made them.

### `traverse.json`

- `slugs.<slug>`: `backlinks`, `outlinks`, `related.depth1` and `related.depth2` (related at depth 1 and 2). Slugs only, in the order returned.
- `orphans`: slugs.
- `stats`: the graph's counts.

### `tales/<slug>.json`

- `file`: the path in the corpus.
- `frontmatter`: if the frontmatter passes, the parsed data. If it fails, `{ "valid": false, "issues": [{ "path", "message" }] }`. If it cannot be read at all, `{ "valid": false, "parseError" }`.
- `wikilinks`: every wikilink the core reports, in document order.
- `readingTime`: the reading time of the body.
- `contentHash`: the first 16 hex characters of SHA-256 over the whole raw file.

`tales/*.json` records every tale, failed or not, with every wikilink it names. `graph.json` and `traverse.json`
hold only the tales in the graph, so a failed tale has no node and no entry under `slugs`; its error is in
`graph.json`.

## The rules the files follow

- **Nothing is replaced.** A value is written as the core returns it. A failed tale's date is `null` (the core has no clock).
- **UTC.** A quoted date-time with no zone (`date: '2026-04-09T10:00:00'`, as in `vra-lab-story-3.md`) is read as UTC.
- **Paths** are relative to the corpus folder, with forward slashes.
- **Dates** are ISO strings, always UTC with milliseconds.
- **JSON:** object keys sorted by their UTF-8 bytes, 2-space indent, a newline at the end. Arrays keep the order the core gave. Absent fields are left out.

## How `expected/` came to differ from Node

It started as a copy of Node's output with only three differences allowed in rust-02: a failed tale's date is
`null`, not `"<now>"`; frontmatter messages are the Rust core's own; UTC as a rule.

Then rust-02b fixed six oddities from the list in PR #23, one commit each, so `git log -p reference/expected` shows
what each fix moved:

- A. a tale whose frontmatter fails or can't be read is not in the graph: no node, no edges (oddities 2 and 3);
- B. a link from a tale to itself makes no edge (oddity 6);
- C. one edge per pair of tales, with the first link as its context (oddity 4);
- D. one broken-link error per tale and missing target (oddity 5);
- E. reading time separates blocks and does not count HTML (oddity 9);
- F. each node carries its reading time, `readingTime` (oddity 10).

Kept on purpose: oddity 7, `[[posts:slug]]` ignores the part before the colon.

A corpus comment may still describe what Node did ("the builder still makes a node"): the corpora were Node's
test material and are not changed.

## Check and regenerate

```sh
cargo test --test reference                     # compares, never writes
UPDATE_EXPECTED=1 cargo test --test reference   # writes expected/ again, then compares
```

`crates/agent-tale-core/tests/reference.rs` builds every file in memory and compares it with `expected/` byte for
byte. Without `UPDATE_EXPECTED=1` it only reads. With it, it deletes `expected/` and writes it again, so a file the
core no longer makes goes too. Read the diff, and commit it with the change that caused it.
