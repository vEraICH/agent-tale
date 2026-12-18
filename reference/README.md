# Reference outputs

What the Node core (`@agent-tale/core`) produces today, written down so a rewrite can be tested against it.
Board task rust-01. The files record the core **as it is**, including anything that looks like a bug.
Do not edit them by hand.

Made from `develop` at `4c59a8388af3d62eac1fc98fa11b36897f9acbb2`. `packages/core/src` was last changed in
`a0a3985` (Zod 3 to 4), and it is unchanged since then. Libraries: zod 4.6.7, gray-matter 4.0.3, unified 11.0.5,
remark-parse 11.0.0, mdast-util-to-string 4.0.0. Node 24.

## What is here

```
reference/
  corpora/edge-cases/        small tales, one odd case each; the comment in each says what it tests
  outputs/<corpus>/
    graph.json               what buildGraph returns
    traverse.json            what createGraph answers for every slug
    tales/<slug>.json        one tale: frontmatter, wikilinks, reading time, content hash
```

The three corpora:

| Corpus | Folder |
|---|---|
| `vra-lab` | `sites/vra-lab/content/posts` (the live tales) |
| `examples-blog` | `examples/blog/content/posts` |
| `edge-cases` | `reference/corpora/edge-cases` |

### `graph.json`

- `nodes`: every node, as an array sorted by slug.
- `edges`: in the order the builder made them.
- `errors`: in the order the builder made them.

### `traverse.json`

- `slugs.<slug>`: `backlinks`, `outlinks`, `related.depth1` and `related.depth2` (`getRelated(slug, 1)` and `getRelated(slug, 2)`). Slugs only, in the order returned.
- `orphans`: slugs.
- `stats`: as `getStats()` returns it.

### `tales/<slug>.json`

- `file`: the path in the corpus.
- `frontmatter`: if `PostSchema.safeParse` passes, the parsed data. If it fails, `{ "valid": false, "issues": [{ "path", "message" }] }`. If gray-matter cannot read the frontmatter at all, `{ "valid": false, "parseError" }` (none of the tales does this today).
- `wikilinks`: every `WikilinkData` the remark plugin reports, in document order.
- `readingTime`: the `ReadingTimeResult` that `remarkReadingTime` computes for the body. The builder computes it too, but throws it away.
- `contentHash`: the builder's node hash, the first 16 hex characters of SHA-256 over the whole raw file.

## The rules the files follow

- **`"<now>"`.** When a tale's frontmatter fails, the builder still makes a node for it, dated `new Date()`: the moment of the build. In `graph.json` that date is replaced by the string `"<now>"`, so the files don't change on every run. That is the only value changed from what the core returns. The builder itself is untouched.
- **UTC.** A quoted date-time with no zone (`date: '2026-04-09T10:00:00'`, as in `vra-lab-story-3.md`) is read in the machine's local time. The export sets `TZ=UTC` first, so these files hold the UTC reading. An unquoted YAML timestamp with no zone is already read as UTC.
- **Paths** are relative to the corpus folder, with forward slashes.
- **Order.** The builder reads files in `readdir` order. On Node that is byte order, folder by folder. The export checks this, and stops rather than write a machine-dependent order.
- **Dates** are ISO strings (`toISOString()`, so always UTC with milliseconds).
- **JSON:** object keys sorted by their UTF-8 bytes, 2-space indent, a newline at the end. Arrays keep the order the core gave. `undefined` fields are left out, as `JSON.stringify` does.

## Regenerate

```sh
pnpm --filter @agent-tale/core reference
```

This builds the core and runs `packages/core/scripts/export-reference.ts` against `dist/`. It deletes
`reference/outputs/` and writes it again. Run it twice and `git diff` is empty.

`packages/core/tests/reference.test.ts` runs the same export in memory, against `src/`, and compares the result with
these files. If the core or a tale changes, that test fails and names the files that differ. Regenerate them, read
the diff, and commit it with the change that caused it.
