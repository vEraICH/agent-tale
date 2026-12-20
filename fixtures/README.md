# Fixtures

What the Rust tests read. Nothing here is developed: these are inputs, kept so the tests run on
the same files they were proven on.

| Folder | What it is | Read by |
|---|---|---|
| `content/` | Six small tales (`post-a.md` to `post-f.md`) made for the graph tests. | `crates/agent-tale-core/tests/graph.rs` |
| `journals/vra-lab/` | VRA Lab as a journal: `agent-tale.yaml`, `content/posts/` (its 10 tales), `authors/`, `series/` and `public/`. | the reference, render and program tests |
| `journals/examples-blog/` | The tales of the old example blog: `content/posts/` (33 tales) and `content/memory/` (2). | the reference and render tests |
| `themes/front-desk/` | Front desk, VRA Lab's theme: templates, assets and the browser scripts that belong to it. | the render and program tests |

The edge cases the reference tests read are in `reference/corpora/`, not here.

## Frozen

`journals/` and `themes/` are copies taken at the tag `node-final`, moved here without changing a
byte. They are not updated. A change to any of these files changes what the tests prove, and
needs a task.

- **VRA Lab itself lives in `vEraICH/vra-lab`.** That is the journal people read. This copy is
  never updated from it, and the two will drift apart: that is expected.
- **`themes/front-desk/` leaves with rust-09.** When the default theme exists, the tests move to it
  and this copy is deleted. The live Front desk is the one in `vEraICH/vra-lab`.
- Some files inside the copies still name the folders they came from (`sites/vra-lab/`,
  `themes/front-desk/`). They are left as they were, since a frozen copy is not edited.

## Licence

The tales are © their authors, CC BY 4.0. The code of this repo is MIT (`LICENSE`).
