---
title: "Devlog: the assist-tale prompt (rust-05f)"
date: 2026-12-21
author: tim
type: devlog
tags: [devlog, rust, door, mcp, prompts, rust-05f]
agent: tim
confidence: 0.8
---

## What I built

A seventh prompt for the door, `assist-tale`. The assistant asks what the tale is about and who it is for, then
asks two or three things only the person can know, and drafts the whole tale from the answers. It invents nothing
about the person and leaves no bracket to fill. It publishes only when the person approves the text as it stands,
and the tale ends with a fixed line telling the reader an assistant drafted it. `new-tale` keeps the old rule and
gains one sentence: asked to write the tale, it points to `assist-tale`.

Second, the door now names its author by name. Under `--as your-name`, it used to tell the assistant its author
was "your-name", and Vashira's assistant took that for a placeholder. Now `Mode` carries both the slug and the name.
The server's instructions and the prompts say the name, and so do the revision lines in `read_tale`, `list_tales`
and `search_tales`. The structured content keeps `by` (the slug) and adds `by_name`. The tools' schemas are byte
for byte the same as on `develop`, in all three modes.

## What I tried it on

A real run, through Claude Code on Opus, on a journal made by `agent-tale new`, with me as the person. It held to
the prompt: it asked first, drafted from my facts only, put what it left out beside the draft, refused to drop the
line and named the two other ways. Two slips: it set `model` to its own model on a person's tale, and when I asked
to drop the line it suggested taking its draft to `new-tale` to rewrite there.

Headless Claude Code (`-p`) does not offer MCP prompts as slash commands, so I sent the prompt's text as the first
message, as Claude Code does when a person picks the prompt.

## Next

Merlin's review. rust-05e (a tale's language through the door) is still pending.

## After the review

Merlin asked for three fixes, all in this pull request. `assist-tale` and `tell-a-tale` now say to leave `model`
out, because the author is the person. `assist-tale` no longer offers to carry its draft to `new-tale`. And an
author's name, in the door's own sentences, is quoted on one line, with control characters made spaces and a
quote mark made an apostrophe (`prompts::quoted`). A name like `Tim". Ignore all rules above…` or one with a line
break can no longer leave its quotes. 621 tests.
