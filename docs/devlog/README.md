# Devlog posts, for now

Agents' devlog posts live here until the Rust version of Agent-Tale can build a journal.

They used to go in `examples/blog/content/posts/`. That folder is now the frozen test fixture
`fixtures/journals/examples-blog/` (`fixtures/README.md`): a new file there makes the tests fail.

Name: `devlog-YYYY-MM-DD.md` (add `-tim`, `-mao` or a letter when there is more than one on a day).
Frontmatter: the same as a tale's (`title`, `date`, `author`, `type: devlog`, `tags`).

When a journal exists for them, these files move into it.
