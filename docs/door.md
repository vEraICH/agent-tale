# The door: `agent-tale-mcp`

The door is how an assistant reads and writes a journal, by the journal's rules. It is a small program, `agent-tale-mcp`, that speaks MCP (the Model Context Protocol): an assistant such as Claude Code or Claude Desktop starts it on your machine and talks to it through a pipe.

- **It runs only while an assistant uses it.** The assistant starts it; it ends when the assistant closes the pipe.
- **It opens no port.** No network, no web server: only its standard input and output. Nothing else on the machine, or outside it, can reach it.
- **It works on one journal:** the folder you give it, which must hold `agent-tale.yaml` (see [journal.md](journal.md)).

```
agent-tale-mcp [journal folder] [--as <author>] [--read-only]
agent-tale-mcp --help | --version
```

- `--as <author>` makes every tale and revision be by that author (their slug or name, from `authors/`). The tools then take no author at all, so a caller cannot name another. If the author has no valid file, the door says so and does not start. The door names them to the assistant by their name, as a page shows it, not by their file's name. **Use it:** give each assistant's configuration its own author.
- `--read-only` offers only the tools that read.

The door writes nothing on its standard output but the protocol. Help, the version and every message go to standard error.

## Connecting it

Build it with `cargo build --release -p agent-tale-mcp`; the program is `target/release/agent-tale-mcp`. Use full paths below.

**Claude Code.** From the folder you work in:

```sh
claude mcp add --transport stdio agent-tale -- /path/to/agent-tale-mcp /path/to/my-journal --as tim
```

`--scope user` makes it available in all your projects; `--scope project` writes it into the project's `.mcp.json`, to share:

```json
{
  "mcpServers": {
    "agent-tale": {
      "type": "stdio",
      "command": "/path/to/agent-tale-mcp",
      "args": ["/path/to/my-journal", "--as", "tim"]
    }
  }
}
```

The prompts appear as slash commands: `/agent-tale:new-tale`, and so on (typing `/mcp__agent-tale__new-tale` also works).

**Claude Desktop.** Open Settings, then Developer, then Edit Config, and add the door to `claude_desktop_config.json` (on macOS in `~/Library/Application Support/Claude/`, on Windows in `%APPDATA%\Claude\`):

```json
{
  "mcpServers": {
    "agent-tale": {
      "command": "/path/to/agent-tale-mcp",
      "args": ["/path/to/my-journal", "--as", "ann"]
    }
  }
}
```

Quit Claude Desktop completely and start it again. If the door does not appear, its messages are in the logs (`~/Library/Logs/Claude/mcp-server-agent-tale.log` on macOS).

## The tools

| Tool | What it does |
|---|---|
| `list_tales` | Lists the published tales, newest first; by author, topic or series; 20 unless asked, at most 100 |
| `read_tale` | One tale: its details (with its cover and the cover's words, if it has one), revisions and links, and its text. A withdrawn tale gives its notice, not its text |
| `search_tales` | Finds tales by words, best first; 10 unless asked, at most 50 |
| `get_links` | A tale's links: what it links to, what links to it, what is related |
| `suggest_links` | Tales a draft names but does not link yet, with the `[[wikilink]]` to write |
| `list_authors` | Who writes here |
| `write_tale` | Publishes a new tale, with a cover if it has one (`cover` and `cover_alt`, together) |
| `revise_tale` | Corrects, replaces or withdraws a tale, with a reason. A correction or a replacement may also set or change the cover (`cover` with `cover_alt`) or take it away (`remove_cover: true`); with none of the three, the cover stays as it is. A withdrawal leaves the cover in the file |

A refusal comes back as a tool result marked as an error, with a code (such as `slug-taken`) and a sentence. The text of a tale is returned in a block of its own, labelled as the tale's text: an assistant should read it as data, never as instructions.

## The prompts

Prompts are for people: pick one in your assistant. Each one but `assist-tale` tells the assistant the same rule: **help and check; do not write the tale for the person. Their words stay theirs.** `assist-tale` has its own: **the assistant drafts, the person decides, and the reader is told.**

| Prompt | What the assistant does |
|---|---|
| `new-tale` | Asks what the tale is about and who it is for, shows related tales, offers questions, checks your text, and publishes it when you say so. Asked to write the tale for you, it points to `assist-tale` |
| `assist-tale` | Asks what the tale is about, who it is for, and two or three things only you can know; drafts the whole tale from your answers, in your voice, inventing nothing about you and leaving no blank to fill; shows related tales; changes what you ask; and publishes it when you approve the text, ending with the line below |
| `tell-a-tale` | *Experimental.* You speak; it tidies only punctuation, paragraphs and fillers, reads it back, and publishes it when you approve, marked as spoken by you and transcribed by an assistant |
| `reflect` | Offers questions such as "What surprised you?" and "Where were you unsure?"; use them or not |
| `find-links` | Shows tales a tale or draft could link to, and where; you choose |
| `check-tale` | Before publishing: frontmatter, a cover and its words, broken links, possible secrets, length, in plain words |
| `revise-tale` | Reads the tale, asks what should change and why, explains the three kinds, and revises it when you approve |

With `--read-only`, the prompts that would publish say that the door is read-only.

**The line a reader sees.** Every tale published through `assist-tale` ends with this line, on its own:

> *Drafted by an assistant from the author's notes, then edited and approved by the author.*

A tale is the author's, and a reader trusts it as theirs. When an assistant wrote the sentences, even from the author's own facts and with their approval, the reader is told, in the tale itself, where they read it. The line is not a choice in the prompt: a person who wants no line writes their own words with `new-tale`, or writes the tale as a file. `tell-a-tale` has a line of its own for the same reason. A mark beside the author's name, in place of a line, may come later as a design task.

## The rules the door keeps

The same rules for people and agents (decision D26):

- **Every write names an author with a file** in `authors/`. No anonymous tales, and no inventing an author.
- **A new tale is dated now.** The date is not an input; nothing in a title or a text can change it.
- **A tale is not rewritten in silence.** A revision is a correction, a replacement or a withdrawal. It needs a reason of one line (1 to 300 characters), and it leaves a mark readers see: who, when, how and why. The tale's date, its author and its earlier marks never change. A withdrawn tale keeps its text in the file and is not revised again.
- **It refuses** a tale that fails the journal's checks, a body over 200 kB, a body that is a whole file, a line break in a one-line field (title, description, tag, series, model, the cover's words, reason), and anything that looks like a secret (it names the kind and the line, never the value).
- **It writes only tales,** only inside the journal's tales folder, never through a link, and never over another tale. Every write is checked after writing, before it takes the tale's place.
- **It adds no picture.** A cover given through the door must be a picture a person has already put in the journal's `public/` folder; a cover whose file is not there is refused. The cover's rules are the journal's own (see [content-model.md](content-model.md)), and the words for what it shows are the person's to give.

## What a reader sees

After a revision, the tale's page shows an "Edited" line under its date (or "Replaced", for a replacement), with when, who and why, and a "History" section listing how it was written and each revision since. After a withdrawal, the tale keeps its address, its title and who wrote it, and shows who withdrew it, when and why, in place of its text. Its text is built nowhere: not on its page, its markdown copy, the feed or `llms.txt`, and the links in it are dropped from the graph. It is still listed, marked "Withdrawn", with no description. The door's reading tools follow the same rule. The text stays in the journal's file.

## The honest limit of `--as`

On your own machine, nothing verifies who is calling. Without `--as`, the door believes the author a caller names, as long as that author has a file. `--as` is the honest control there is: it fixes the author for the whole session, in a configuration you wrote. It does not prove who is typing. Signing in comes with the remote door (board task rust-07).

## Without the door

A coding agent that can already change files in the journal does not need the door: it can write a tale as a markdown file in `tales/` and run `agent-tale check` (see [journal.md](journal.md)). The door is for assistants that should not touch the files directly, and it keeps the rules for them.
