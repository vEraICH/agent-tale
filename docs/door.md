# The door: `agent-tale-mcp`

The door is how an assistant reads and writes a journal, by the journal's rules. It is a small program, `agent-tale-mcp`, that speaks MCP (the Model Context Protocol): an assistant such as Claude Code or Claude Desktop starts it on your machine and talks to it through a pipe.

- **It runs only while an assistant uses it.** The assistant starts it; it ends when the assistant closes the pipe.
- **It opens no port.** No network, no web server: only its standard input and output. Nothing else on the machine, or outside it, can reach it.
- **It works on one journal:** the folder you give it, which must hold `agent-tale.yaml` (see [journal.md](journal.md)).

```
agent-tale-mcp [journal folder] [--as <author>] [--read-only]
agent-tale-mcp --help | --version
agent-tale-mcp --remote | --remote-check      (the remote door: see "The remote door (so far)")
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

On your own machine, nothing verifies who is calling. Without `--as`, the door believes the author a caller names, as long as that author has a file. `--as` is the honest control there is: it fixes the author for the whole session, in a configuration you wrote. It does not prove who is typing. Signing in is the remote door's.

## The remote door (so far)

`agent-tale-mcp --remote` is the door for an assistant that is not on your machine, such as Claude reaching it from Anthropic's cloud (D49 to D57). **You sign in with your GitHub account, and your assistant can then read the journal and send it tales.** A tale or a revision arrives as a **pull request** (D51), and the journal's owner publishes it by merging. **The door cannot publish.**

- **Only Claude's apps can ask** (the Claude apps, and Claude Code). That is built into the door (D54): no other app can ask to sign in, and the door never fetches an address a stranger gives it.
- **Only the accounts you list get in** (see [Who may sign in](#who-may-sign-in)). GitHub says who a person is; the door compares the account's number with your list.
- **A restart signs everyone out.** Sign-ins are kept in memory only, so no token is ever stored and there is no key to guard. After each restart, you sign in again.

It speaks plain HTTP/1.1. It never holds a certificate: the host in front of it (Railway, for VRA Lab) gives HTTPS. It takes no journal folder, `--as` or `--read-only`: its journal is a repo on GitHub, and its settings come from the environment, where a container host sets them.

`agent-tale-mcp --remote-check` reads the same settings, checks that the folder for the journal's copy can be written in, checks this processor, and asks `https://api.github.com/zen` once, with no token. It then asks GitHub about each account in `AGENT_TALE_DOOR_ACCOUNTS` (see below). It has no person's token, so **it cannot check the repo**, and says so. It prints one line for each thing that is right or wrong, and exits 0 or 1. It listens on nothing. The door calls GitHub and nothing else.

### Its settings

| Setting | What it is | If it is missing | If it is wrong |
|---|---|---|---|
| `AGENT_TALE_DOOR_URL` | The door's public address, exactly as people reach it: `https://`, the host, an optional port, and the path `/mcp`, such as `https://door.example.com/mcp`. Its origin (`https://door.example.com`) is the door's own, and the metadata's `resource` is that origin with `/mcp`, in one spelling: the host in small letters and no `:443`, however you wrote it | The door does not start | The door does not start: not `https://`, a path other than `/mcp`, or a user, query or fragment in it |
| `AGENT_TALE_DOOR_GITHUB_CLIENT_ID` | Your GitHub App's client id | The door does not start | The door does not start: anything but letters, digits, dots and hyphens |
| `AGENT_TALE_DOOR_GITHUB_CLIENT_SECRET` | Your GitHub App's client secret. The door never prints it | The door does not start | The door does not start: spaces, line breaks or other marks that are not plain letters and signs |
| `AGENT_TALE_DOOR_ACCOUNTS` | Who may sign in, and as which authors: see [Who may sign in](#who-may-sign-in) | The door does not start | The door does not start, naming the entry by its place |
| `PORT` | The port to listen on. Railway sets it | 8787 | The door does not start |
| `AGENT_TALE_DOOR_LISTEN` | `localhost` (127.0.0.1 only) or `all-addresses`, which a container needs. All addresses must be asked for in these words | `localhost` | The door does not start |
| `AGENT_TALE_DOOR_PROXIES` | How many proxies stand in front of the door, 0 to 9 (Railway: 1). Only then is `X-Forwarded-For` read, and only its trusted end | 0: the header is never read, as anyone can forge it | The door does not start |
| `AGENT_TALE_DOOR_ALLOW` | Address ranges allowed to reach `/mcp`, separated by commas. Others get 403. It covers `/token` too. It does not apply to `/healthz`, the metadata, or the pages a person's browser opens to sign in | Every address may try | The door does not start, naming which entry |
| `AGENT_TALE_DOOR_LOG_ADDRESSES` | `yes` adds the caller's address to each log line | `no` | The door does not start |
| `AGENT_TALE_DOOR_LOOK` | The full path of a folder with your own look for the sign-in pages: see [Your own look](#your-own-look) | The built-in look (empty counts as missing) | The door does not start, naming the file. It never uses the built-in look in its place |
| `AGENT_TALE_DOOR_REPO` | The journal's repo on GitHub, `owner/name`. The journal sits at the top of the repo | The door does not start | The door does not start: not a name GitHub would take, or an address in place of a name. A repo that is not there, or not yours to read, shows only when someone reads |
| `AGENT_TALE_DOOR_BRANCH` | The branch the tales are read from, and that pull requests ask to be merged into | `main` | The door does not start: not a name a branch can have, or `tale`, or one that starts with `tale/`, which are the names of the door's own branches |
| `AGENT_TALE_DOOR_COPY` | The full path of a folder the door may write in, for its copy of the journal: see [On the door's disk](#on-the-doors-disk). A container needs it: our image has no `/tmp` | The system's temporary folder | The door does not start: not a full path, not there, or it cannot write there |

A wrong setting stops the door with one sentence for each, naming the setting and never repeating its value. A name that starts with `AGENT_TALE_DOOR_` but is none of these is refused too, so a misspelt setting is never silently ignored, and nothing like `AGENT_TALE_DOOR_SIGN_IN=off` exists.

**For Claude, the allowed ranges are Anthropic's outbound ones.** Anthropic's page [IP addresses](https://platform.claude.com/docs/en/api/ip-addresses) says connectors come from `160.79.104.0/21` or `153.61.216.0/21`, so both are needed: `AGENT_TALE_DOOR_ALLOW=160.79.104.0/21,153.61.216.0/21`. They are not built in, because Anthropic can change them; read that page when you set it. Behind a proxy, `AGENT_TALE_DOOR_PROXIES` must be set too, or every caller looks like the proxy.

**Claude Code calls from your own computer, not from Anthropic's cloud.** With only Anthropic's ranges listed, you can open the sign-in pages from anywhere, but Claude Code is refused at `/token` and `/mcp`. To use it, add your own address range too.

**Listing the ranges is what protects your calls before you have signed in.** A signed-in account has its own allowance (below), but the door takes only 600 requests to `/mcp` and `/healthz` a minute from those it does not know.

- **With no ranges**, every address shares that one count. This holds a crowd back, but a stranger can fill it: ten addresses sending 60 requests a minute each are enough, and then your own calls get 429 too.
- **With ranges**, an address outside them gets 403 on `/mcp` and is not counted. On the paths open to everyone, the addresses outside the ranges share a count of 600 of their own. So they cannot use up the count of the addresses you listed.
- **A range you share with others does not keep them out.** Anthropic's ranges carry the calls of everyone who uses Claude, so someone who adds your door's address to their own Claude is inside them. Signing in is what tells them apart.
- **It does not protect the places for connections.** There are 64 for everyone. With no proxy in front, strangers at eight addresses can hold them all, and then your connection is closed unread.

### What your assistant can do

The six reading tools, as on your own machine: `list_tales`, `read_tale`, `search_tales`, `get_links`, `suggest_links` and `list_authors`. Five more send tales and look after what waits:

| Tool | What it does |
|---|---|
| `write_tale` | Sends a new tale, as a pull request. Its fields are the local door's; `author` may be left out |
| `revise_tale` | Sends a correction, a replacement or a withdrawal, as a pull request. `by` may be left out |
| `list_waiting` | What waits for the owner: number, kind (new, correction, replacement, withdrawal), title, link |
| `read_waiting` | One waiting tale as it stands, labelled as data like any tale |
| `change_waiting` | Changes a waiting tale in the same pull request: the fields given, the rest kept |

The prompts are the local door's, told in this door's words where they speak of publishing: the tale **waits for the journal's owner**, and the assistant gives the link. `assist-tale` keeps its rules and its line. What a tool returns from a tale is labelled as somebody's words, to be read as data.

A tale that is sent is not yet in the journal: the reading tools show what is on the branch.

**Who may read is asked every time.** Being on the list lets a person sign in. Before any tool or prompt answers, GitHub also has to say that this person may read the repo *today*: the door asks for the branch's head commit **with that person's own token**. One answer is used again for that account for 10 seconds, so a burst of calls asks once. The copy the door keeps is shared; the right to read it is not.

| GitHub says | What happens |
|---|---|
| Yes, and names the commit | The call is answered from the copy of that commit |
| 401: the person took the app's permission away | That sign-in ends, with 401 and `error="invalid_token"`, so Claude asks them to sign in |
| 403 or 404 | A tool error: this account cannot open the journal's repository, or the app is not installed on it |
| A rate limit (403 or 429) | A tool error: GitHub asks the door to wait, for as long as `retry-after` or `x-ratelimit-reset` says, else a minute. The door does not ask again for that account before then |
| Nothing in 8 seconds, or a 5xx | A tool error: GitHub did not answer. **The copy is not read** |
| The repo has moved (301), or there is no such branch (409 or 422) | A tool error: the owner has to look at the settings |

**The copy.** When GitHub names a commit the door does not have, the door fetches it: the list of its files, then `agent-tale.yaml`, then the tales (`.md` and `.mdx`), the authors and each `series/<name>/series.md`, in the folders the settings name. A file that has not changed is not asked for again. **Pictures are never downloaded:** each file of `public/` is written empty, so that a cover can be checked for being there. Links and submodules are left out, and so is a file whose path is not a plain name (the local door follows a link that stays inside the journal; this one follows none).

The new copy is made beside the old one and then swapped in; a call that is reading the old one finishes on it. There is one fetch at a time, and the other callers wait for it. A fetch that takes longer than 20 seconds goes on by itself, and the caller is told to try again in a moment. If it fails, the caller is told, and **the old copy is never given in place of the new one.** A commit that does not read as a journal (bad settings, over a limit) is not fetched again; the next commit is.

**Reading.** Every call reads the journal's files afresh, which takes longer the bigger the journal is: a few milliseconds at VRA Lab's size, several seconds near the limits. Two calls are read at once, for the whole door, and the next waits its turn. If its wait outlasts GitHub's answer, GitHub is asked again before it reads.

For VRA Lab's journal (17 text files), with 150 ms before each of GitHub's answers, the first call takes about 0.8 seconds; after that, about 0.17 seconds when the door has to ask GitHub, and about 0.01 when it asked within 10 seconds.

### How it writes

**The door cannot publish.** It has no code that merges, that moves the journal's branch, or that deletes or overwrites anything it did not make, although the person's token could do these things.

- It writes to branches named `tale/<slug>/<6 random characters>` and to no other. A branch is moved forward only, and only when it still holds what the door just read.
- The only file it writes is one tale's `.md` file in the tales folder.
- The commit names no author and no committer, so GitHub names the person who signed in.
- The one thing it deletes is a branch it made a moment before, when its pull request could not be opened.

**The file is the one the local door writes,** byte for byte, by the same rules (see [The rules the door keeps](#the-rules-the-door-keeps)): the two doors share the code. The door's copy of the journal is never changed by a write.

**Who the author is.** A tale's author, and `by` in a revision, must be one of the authors listed for the account (see [Who may sign in](#who-may-sign-in)). Left out, it is the first one listed. That author needs a file in `authors/`.

**The pull request** is titled `New tale: …`, `Correction: …`, `Replacement: …` or `Withdrawal: …`. Its description holds a few lines about the tale (who, when, its topics and one-line description, or for a revision its kind, reason and reviser), the journal's warnings, **the whole text as markdown**, and a note that the file under "Files changed" is what will be published. A withdrawal shows its reason and no text. GitHub takes 65,536 characters; a longer tale is cut between two paragraphs, and the description says where the rest is.

**A tale cannot act through its description.** On GitHub, `@name` notifies someone, `closes #3` closes an issue when the request is merged, an HTML comment hides words from the one who approves, and `[skip ci]` in a commit message stops the journal's checks from running. In the description, the title and the commit message the door puts a word joiner (U+2060, which shows as nothing) after each `@` and `<`, after the `[` of `[skip ci]`, `[ci skip]`, `[no ci]`, `[skip actions]` and `[actions skip]` in any case, after a `#` before a digit, after `GH-`, after an `&` that starts an entity and before the number in an `…/issues/3` or `…/pull/3` address. **Never in the tale's file.** A consequence: an address or a mention copied from a description carries the invisible character. Not every word of a tale shows there: a link definition, such as `[//]: # (words)`, shows nothing, so the file is what counts.

**What counts as waiting** is an open pull request into the journal's branch, from a branch named as above, **in the same repo**. In a public repo a stranger can open one from a fork under such a name: the door does not list, read or change it. The door looks through at most 300 open pull requests into the branch; with that many or more open, it sends nothing until some are closed.

**Changing what waits.** `change_waiting` composes the file again with the changed values, adds one commit to the same branch, and brings the pull request's title and description up to date. A new tale keeps its date and its address, even under a new title. A revision is made again from the published tale, with one mark of the same kind and date; its reason changes only if a new one is given.

- It first composes the file with **no** change. If that does not give the waiting file byte for byte, somebody edited it on GitHub; and for a revision, if the published tale has changed since the request was opened, it cannot be made again from it. In both cases nothing is changed, and the person finishes it on GitHub.
- A person changes only what waits under one of their own authors.
- If the branch moved after the door read it, nothing is written: read it again.
- Who wrote it cannot be changed. `series`, `part`, `model`, `draft` and `answers` belong to a new tale, `reason` to a revision.
- A tale that ends with `assist-tale`'s or `tell-a-tale`'s line keeps that line: a new text must end with it.

**When it refuses** (each refusal has a code and a sentence):

| Code | When |
|---|---|
| The local door's codes | The same rules: an unknown author, a secret, a title that makes no slug, and so on |
| `not-your-author` | The author named, or the author of what waits, is not one the account writes as |
| `slug-taken` | A new tale whose slug is published, or waits (the number is given) |
| `already-waiting` | A revision of a tale that has one waiting: change that one |
| `slug-too-long` | The slug is over 180 bytes. It is part of a branch's name. A Thai letter or mark is 3 bytes, so a Thai title of about 60 is the most |
| `cannot-send` | The tale's file is not a `.md` file in the tales folder, or its name cannot be a branch's |
| `too-many-waiting`, `too-many-writes`, `too-many-pulls`, `try-again` | A limit (see [Its limits](#its-limits)) |
| `may-not-write` | GitHub says the account may read the repo and not write to it, or the app may not |
| `no-such-waiting`, `cannot-read` | No waiting tale has that number, or it holds no file the door can read |
| `line-stays` | The new text drops the line that says how the tale was written |
| `not-as-composed` | The waiting file was changed by hand, or the published tale has moved on |
| `branch-moved` | What waits changed while the door was changing it |
| `github-refused`, `github-silent` | GitHub would not take it, or did not answer. Nothing was sent |
| `may-have-arrived` | An answer was lost after the door began to write. Look at what waits before trying again |

**When something fails on the way.** The door writes in four steps: the files, the commit, the branch, the pull request. A failure before the branch leaves nothing. If the pull request cannot be opened, the branch is deleted. If the answer about the pull request is lost, the door asks GitHub: a pull request that is there is reported as sent. Otherwise it says `may-have-arrived`, and it deletes its branch only when GitHub says there is no pull request from it. A sign-in that ends in the middle of a write can leave a branch with no pull request: the log says so, and it can be deleted on GitHub.

Once the door has begun to write, it goes on to the end even if the assistant stops waiting.

A new tale takes 7 calls to GitHub when the door has the journal's copy: may this person read, what waits, the commit's tree, the new tree, the commit, the branch and the pull request. With 150 ms before each of GitHub's answers it takes about 1.1 seconds, and about 1.6 when a small journal's copy has to be fetched first.

### On the door's disk

The door makes one folder of its own in `AGENT_TALE_DOOR_COPY`, named `agent-tale-door-copy-<port>`, that only its user can open. It clears that folder when it starts, touches nothing else there, and does not start if it cannot write there, or if something of that name is a link or a file.

**The tales, drafts and withdrawn ones too, sit unencrypted on the door's disk until it restarts.** A restart is when they are cleared: a door that is stopped and not started again leaves them there (in a container, until the container goes). Only the copy in use is kept, and an older one while a call is still reading it. The history of the repo is never fetched.

### Who may sign in

`AGENT_TALE_DOOR_ACCOUNTS` lists up to 32 accounts, apart from each other by `;`. Each is a GitHub login, that account's number, then the authors it may write as:

```text
ann-gh:12345=ann,assistant;bo-gh:678=bo
```

- **The number is who the person is; the login is only a label.** A login can be renamed, and then someone else can take the old name. The door goes by the number.
- **An author** is the name of its file in `authors/`, without `.md`, in any script (`สมชาย-ใจดี`): lowercase letters, digits, `-` and `_`, with no spaces or dots. The first one listed is the default, and a tale may carry any of them and no other. An author with no file in `authors/` is refused when a tale is written. Reading is the same for everyone on the list who GitHub lets read the repo; writing needs GitHub to let them write too.
- Refused: an account with no number or no author, the same number or login twice (logins compare without case), the same author twice in one account, and an empty entry, such as a `;` at the end. The same author may be in two accounts.

**To find an account's number,** write the account without it and run `--remote-check`, which asks GitHub and tells you what to write:

```text
WRONG  ann-gh has no account number: write ann-gh:12345=…
```

For an account with its number, the check asks too, and says `WRONG` if the login now belongs to a different number, or to nobody. **Do not change the number just because the check names another one:** someone else may have taken the name. GitHub answers only so many questions an hour from one address with no token; when it stops, the check says so.

### Make the GitHub App

The door signs people in through a GitHub App that you own. You make it once. It takes about five minutes, and you need the door's address first (`https://<host>/mcp`).

1. Sign in on github.com. Click your picture (top right), then **Settings**.
2. At the bottom of the left side, click **Developer settings**, then **GitHub Apps**, then **New GitHub App**.
3. **GitHub App name:** any name not yet taken, at most 34 characters, such as `vra-lab-door`. People see it on GitHub's page.
4. **Homepage URL:** any address of yours, such as your journal's.
5. **Callback URL:** `https://<host>/callback`. The host is the same as in `AGENT_TALE_DOOR_URL`, and the path is `/callback`, not `/mcp`.
6. **Expire user authorization tokens:** leave it **ticked**. With it off, the door refuses to sign anyone in.
7. Leave **Request user authorization (OAuth) during installation** and **Enable Device Flow** unticked.
8. Under **Webhook**, **untick Active**. The door takes no webhooks.
9. Under **Permissions**, open **Repository permissions**, and set **Contents** to **Read and write** and **Pull requests** to **Read and write**. Nothing else. (If GitHub adds **Metadata: Read-only** by itself, leave it.)
10. **Where can this GitHub App be installed?** **Only on this account.**
11. Click **Create GitHub App**.
12. On the page that follows, copy the **Client ID**: that is `AGENT_TALE_DOOR_GITHUB_CLIENT_ID`. It is not the "App ID".
13. Click **Generate a new client secret** and copy it at once, as GitHub shows it only once: that is `AGENT_TALE_DOOR_GITHUB_CLIENT_SECRET`. Put it only where your host keeps secrets. You do not need a private key.
14. On the left, click **Install App**, then **Install** next to your account. Choose **Only select repositories**, pick your journal's repo and nothing else, and click **Install**.

**If someone else is on your list:** GitHub's documents say that a private app owned by an organisation can be authorised only by its members. For an app your own account owns, they do not say whether another person can sign in, and this has not been tried yet.

### Add the door to Claude

**In the Claude apps** (Pro and Max): open [claude.ai/customize/connectors](https://claude.ai/customize/connectors), click **+ Add**, then **Add custom connector**, give the door's address (`https://<host>/mcp`), click **Continue**, choose **OAuth**, and click **Add**. On Team and Enterprise plans an owner adds it under Organization settings, Connectors, and each member clicks **Connect**. Claude only takes an address on port 443.

**In Claude Code:** `claude mcp add --transport http <name> https://<host>/mcp`, then run `/mcp` inside Claude Code and follow the sign-in in your browser.

### What you see when you sign in

1. **The door's page, "Allow claude.ai?"** (or "Allow Claude Code?"). It names the app and the host of its identity (`claude.ai`), where the answer goes, the door's address, and what allowing means. For Claude Code it adds that any program on your computer could be asking. It has two buttons, **Allow** and **Cancel**. It names no account or journal, because anyone can open it.
2. **GitHub's own page**, on github.com. Choose your account and authorise your app.
3. **Back to Claude.** You are signed in.

Other pages the door can show say that nothing was allowed, why, and what to do: **"This account is not on the list."** (the account you chose on GitHub is not in `AGENT_TALE_DOOR_ACCOUNTS`; give the owner your GitHub username), "This sign-in has expired.", "GitHub did not answer." and so on. In each case go back to Claude and connect again.

The pages follow your browser's light or dark setting. Their stylesheet, font and pictures come from the door itself, and nothing from anywhere else ([the design](design/sign-in/README.md), of the built-in look).

**Press Allow only for a sign-in you started yourself.** Anyone can send you a link to the door's first page with their own sign-in inside it. If you then allow and sign in, the answer goes to claude.ai carrying their mark, and it is claude.ai that must refuse it, as it was not your session that asked. The door cannot check that.

### Your own look

The sign-in pages have a look built in. To give your door yours, put a stylesheet and its files in a folder, and set `AGENT_TALE_DOOR_LOOK` to the folder's full path. The door reads the folder **once, when it starts**, so restart it after a change.

| In the folder | The rule |
|---|---|
| `sign-in.css` | Required. UTF-8, 64 KB at most |
| Other files | `.woff2`, `.svg`, `.png` and `.txt` only, the ending in small letters |
| How many, how big | 16 files, the stylesheet among them; 256 KB each; 1 MB in all |
| Names | `A-Z a-z 0-9 . - _`, up to 64 characters, starting with a letter or a digit |
| Names that start with a dot | Ignored (`.DS_Store`, `.gitattributes`) |
| Sub-folders, links, anything that is not a plain file | Refused. The folder the setting names may itself be a link |
| In the stylesheet | No `@import`. Every `url(…)` names a file of the folder by its name alone: no path, no `#part`, no `data:`. The door only searches the text for these, so the rule holds in comments too |

A folder that breaks a rule stops the door with a sentence that names the setting and the file. These checks find a typo at start; what fences a page in is its security header, which allows styles, fonts and pictures from the door itself and nothing else. The files are served at `/look/<hash>/<name>`, where the hash covers every name and every byte: a browser keeps them for a year, and any change gives new addresses.

**Keep every word on the page visible.** A look cannot change a page's HTML, but a stylesheet can hide words, move them, cover them or add its own, and a font can draw one letter as another. On the consent page, who is asking, which door, where the answer goes, the warning and the two buttons are how a person knows what they are allowing. So the door trusts a look as far as it trusts itself: use only one you have read.

**The classes a stylesheet can use.**

- Every page: `bar` and `foot` (the header and the footer), `in` (the column inside each), `page` (the main part), `label` (the line above the title), `lead` (the sentence under it).
- A message page: `steps side` (the numbered list), `quiet` (the closing line).
- The consent page: `path side` (the three facts, a `dl`), `door` (the middle one), `care` (the warning) or `alert` (the warning for a program on your computer), `quiet` (the warning's second sentence), `choose` (the form with its buttons), `go` (Allow), `small` (the line under the buttons).

The built-in [sign-in.css](../crates/agent-tale-mcp/src/remote/look/sign-in.css) is a place to start.

**Trying it on your own computer.** Start a door with made-up values, from the folder that holds `look/`:

```bash
AGENT_TALE_DOOR_LOOK="$PWD/look" \
AGENT_TALE_DOOR_URL=https://door.example.com/mcp \
AGENT_TALE_DOOR_GITHUB_CLIENT_ID=made-up \
AGENT_TALE_DOOR_GITHUB_CLIENT_SECRET=made-up \
AGENT_TALE_DOOR_ACCOUNTS=me:1=me \
AGENT_TALE_DOOR_REPO=me/journal \
agent-tale-mcp --remote
```

A broken folder says why here. Then open these; the buttons lead nowhere with made-up values.

- A message page: `http://127.0.0.1:8787/callback`
- The consent page for Claude: `http://127.0.0.1:8787/authorize?response_type=code&code_challenge_method=S256&code_challenge=E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM&state=try&client_id=https://claude.ai/oauth/mcp-oauth-client-metadata&redirect_uri=https://claude.ai/api/mcp/auth_callback`
- The consent page for Claude Code: the same, with `client_id=https://claude.ai/oauth/claude-code-client-metadata` and `redirect_uri=http://localhost:5000/callback`

At `127.0.0.1` the look loads whole, fonts and `mask` pictures too: the door gives its look's files whatever origin asks.

### Signing everyone out, and taking one person away

- **Everyone:** restart the door. As it stops, it asks GitHub to stop their access tokens.
- **One person:** take them out of `AGENT_TALE_DOOR_ACCOUNTS` and restart the door. Everyone else signs in again; that person cannot.
- **By the person:** on GitHub, Settings, Applications, Authorized GitHub Apps, **Revoke**. The door learns of it only when it next refreshes their GitHub token, which can take up to about eight hours. To be sure at once, restart the door.

### Its paths

| Path | Who calls it | Answer |
|---|---|---|
| `GET /healthz` | your host | 200, `ok`. Nothing about the version, the journal or the machine |
| `/mcp` | Claude, signed in | rmcp's Streamable HTTP service with the [reading tools and prompts](#what-your-assistant-can-do), **behind the sign-in check, which runs before any MCP code**. With no valid token: 401, with `WWW-Authenticate: Bearer resource_metadata="https://<host>/.well-known/oauth-protected-resource/mcp"`, and `error="invalid_token"` after it when a token was sent. Each request is answered on its own: there are no MCP sessions, and GET and DELETE get 405 |
| `GET /.well-known/oauth-protected-resource`, and the same with `/mcp` added | Claude | The protected resource metadata (RFC 9728): its `resource` is the door's address (`AGENT_TALE_DOOR_URL` in its one spelling), and its `authorization_servers` holds the door's own origin |
| `GET /.well-known/oauth-authorization-server` | Claude | The door as an authorization server (RFC 8414). Its `issuer` is the door's origin |
| `GET /authorize` | the person's browser | The consent page. It stores nothing |
| `POST /authorize` | the consent page | Allow: on to GitHub. Cancel: back to the app with `access_denied` |
| `GET /callback` | GitHub, through the browser | Asks GitHub who this is. A listed account goes back to the app with a code |
| `POST /token` | the app | Swaps the code, or a refresh token, for tokens. A `resource` that is not this door is refused (`invalid_target`) |
| `GET /look/<hash>/…` | the person's browser | The sign-in pages' stylesheet and its files. A browser may keep them for a year. Each comes with `Content-Security-Policy: default-src 'none'; sandbox`, so that an SVG opened on its own, at the address where the sign-in cookies live, can run nothing |

Every other path is 404; another method on these paths is 405. `/favicon.ico`, which a browser asks for by itself, is 404 and counted with the sign-in pages, not with `/mcp`. A request with an `Origin` that is not the door's own is refused with 403 and is not counted in the rate, on every path but one: `GET /look/…` is answered whatever the origin, since those files are public and read no cookie. No CORS header is sent, so another site's page still cannot read them. A token is read only from the `Authorization: Bearer` header: never from a query, a cookie or any other header, and not when there are two such headers. Every refusal closes its connection.

### Signing in: its rules

The door's tokens and GitHub's tokens are different things. Claude never sees GitHub's; GitHub never sees the door's.

| What | Lasts, and how often it works |
|---|---|
| The consent page's form | 10 minutes, in the browser it was shown in |
| The sign-in, from Allow to GitHub and back | 10 minutes; its cookie signs in once. One browser may have two on the way at once; a third drops the oldest |
| The door's code | 60 seconds, once. It is for one app, one address and one verifier. A wrong try uses it up, and a second use ends the sign-in it made |
| Access token | 1 hour |
| Refresh token | Once. The new pair stops the old access token. The one just replaced, asked with again by the same app within 30 seconds, gets the same new pair again: an answer may have been lost, or two requests crossed. Later than that, or for an older one, someone has a copy, and the sign-in ends |
| A sign-in | At most 30 days from GitHub's page, however often it is refreshed |
| Codes and sign-ins for one account | 8 of each; a ninth ends the oldest |

The door answers an app only at an address it knows: for the Claude apps exactly `https://claude.ai/api/mcp/auth_callback`, and for Claude Code `http://localhost/callback` or `http://127.0.0.1/callback` with any port.

**When GitHub does not answer a refresh** (503), the door's refresh token still works, and the app tries again. GitHub's own refresh token works once: if GitHub took it and its answer was lost or came too late, the next try ends that sign-in, and the person signs in again.

**When a sign-in ends, the door asks GitHub to stop its access token**, however it ends: an old code or refresh token seen again, a ninth sign-in, 30 days, GitHub refusing it, or the door stopping. The same goes for a token that never becomes a sign-in: a code nobody swapped, a wrong try, an account that is not on the list. A write that has begun goes on to its end first. After a refresh there is nothing to ask: GitHub has stopped the old token itself.

- **It is a best effort.** Nothing waits for it, and no answer depends on it. If GitHub does not answer, the sign-in has ended all the same, and the token runs out by itself, at most 8 hours after GitHub gave it. The one exception is a token with no end, which GitHub gives when the app's "Expire user authorization tokens" is off (the door refuses it): if GitHub cannot be told to stop that one, only the person can.
- **GitHub's page does not say what happens to the refresh token.** It can live for 6 months. It works only together with the app's secret, and the door has forgotten it. The door does not claim that it is stopped.
- **A door that is killed, or loses power, gives nothing back.** A door that is asked to stop gives back what it can within its stop time, after the requests in hand, and says how many it could not.
- **A person can always end everything themselves**, on GitHub: Settings, Applications, Authorized GitHub Apps.

### Its limits

Wherever a limit says "from one address", that is one IPv4 address, or one IPv6 /64 network, which is what a single connection is commonly given.

| Limit | Number | Why |
|---|---|---|
| GitHub's tokens waiting to be given back | 64, sent one at a time (8 at once while the door stops), 8 seconds each, once each | They never take one of the calls that sign-ins use. One more than 64 is left to run out |
| A request's body | 512 KiB | A tale's text is at most 200 KiB (the door's own limit), and JSON's escaping can double it. A long tale today, `docs/architecture-to-be.md` as one, weighs 32 kB as a `write_tale` request |
| A request's headers | 16 KiB in all, at most 64 headers | A request from Claude carries a token and a few headers; 431 beyond |
| Headers, and an idle connection | 10 seconds | A slow sender does not hold a place: the clock starts whenever the door waits for a request's headers |
| One request, once its headers are in | 30 seconds | 503 after it |
| A sign-in form, or a request to `/token` | 8 KiB, 5 seconds to arrive, 32 parameters | They are a few short fields |
| An app's `state` | 1,024 characters | It is carried in a cookie |
| Connections at once | 64 in all, 8 from one address | Beyond them, a connection is closed unread. **Behind a proxy (`AGENT_TALE_DOOR_PROXIES` set), the limit of 8 from one address is not applied**: every connection comes from the proxy, so only the total of 64 applies |
| Requests to `/mcp` and `/healthz` | 60 a minute from one address, 600 in all. With allowed ranges, 600 for the addresses inside them and 600 for all the others | 429 with `Retry-After` beyond them. A request refused for where it comes from (an address outside the ranges on `/mcp`, another `Origin`) is not counted |
| Requests of a signed-in account, to `/mcp` | 120 a minute, over all its tokens | An allowance of its own: these are not counted against any address, and a crowd of strangers cannot use it up. A request with no token or a wrong one is counted by address, as above |
| The sign-in pages, their files and both metadata | 60 a minute from one address, none in all | They cost nothing to answer, so a crowd does not stop them for you |
| A look's big files: each over 8 KB, the stylesheet apart | 60 a minute in all, for all of them together | So a crowd cannot make the door send them without end. When the count is spent a page does without (the system's font, a picture missing), so nobody is stopped. The built-in look has one, its font (89 KB) |
| `/token` | 60 a minute from one address, none in all | Claude asks once an hour |
| Returns from GitHub that make the door call GitHub | 10 a minute from one address, 120 in all | Each costs a call with your app's secret |
| Refreshes of one sign-in | 10 a minute | Claude needs one an hour |
| Calls to GitHub to sign in | 4 at once (one more waits 1 second, then 503), 8 seconds for a whole sign-in or refresh, 64 KiB read, no redirect followed | Claude gives up on `/token` after 10 seconds. While GitHub hangs, the rest of the door answers as ever |
| Questions about who may read | 4 at once, apart from those; 8 seconds each; an answer is used for 10 seconds | A slow fetch does not stop them, and they do not stop a sign-in |
| Calls to GitHub to fetch the journal | 8 at once, apart from the rest; 8 seconds each; one fetch at a time | |
| A call's wait for a fetch, and then for its turn to read | 20 seconds from its start, the question to GitHub included | Then "try again in a moment"; the fetch goes on |
| Readings of the journal at once | 2, for the whole door | Each on a thread of its own, so that signing in and `/healthz` are answered meanwhile. A caller who goes away does not free the turn before the reading ends |
| Writes at once | 1, for the whole door; the next waits, within its own 20 seconds. One with less than 4 seconds left is not begun | So two writes cannot take one slug |
| Writes for one account | 5 a minute, 30 an hour | Counted when the writing to GitHub begins: a tale refused by the rules does not count |
| Tales waiting at once | 20, for the whole journal | An owner who is away is not buried |
| A slug | 180 bytes | It is part of a branch's name |
| A journal's text files | 800 | GitHub allows 900 reads a minute |
| One text file | 1 MB | |
| All its text | 32 MB | |
| Entries in the repo's tree, folders and all | 20,000 | |
| Its counters | At most 4,096 addresses at once in each count | They live in memory only. Beyond 4,096, new addresses share one count on `/mcp` and `/healthz`, and are not counted on the sign-in pages and `/token` |
| Stopping | 5 seconds | On SIGTERM it stops taking requests, finishes those in hand, and exits 0, all within 5 seconds. A request still waiting on GitHub then is cut off |

### What a crowd can still do to someone who wants to sign in

- **Stop you finishing, while they keep at it.** A stranger can press Allow and then come back to `/callback` with a made-up code, which makes the door ask GitHub. Twelve or more addresses (for IPv6, twelve or more /64 networks) doing that fill the 120 a minute, and then your own return from GitHub gets "Too many tries just now." (429). The same crowd can keep all 4 calls to GitHub busy if GitHub is slow (503). Sign-ins you already have go on working.
- **Fill the 64 places for connections** (above).
- **What GitHub does** about many bad codes for one app is not known to us.

What a crowd cannot do: push your sign-in out (nothing is kept for a sign-in until GitHub has named a listed account), grow the door's memory, spend the allowance of `/mcp` or `/healthz` through the sign-in pages, or touch your refreshes (they need a token only the door can make; one that must ask GitHub can get 503 while the 4 calls are busy, and the app tries again).

### What it keeps in memory about a person

Nothing about a person is written to disk (the journal is: see [On the door's disk](#on-the-doors-disk)). A restart forgets all of it.

| What | For how long |
|---|---|
| For each account that has written, a count of its writes | 1 minute, and 1 hour |
| For each sign-in: the GitHub account's number, the login and authors as you wrote them in the settings, GitHub's access and refresh tokens, hashes of the door's code and access token, which app, and when | Until it ends: at most 30 days |
| The same, for a code not yet swapped | 60 seconds |
| After a refresh, the new access token itself, to give again if the answer was lost | 30 seconds |
| A random number that says a sign-in cookie has been used | 10 minutes |
| GitHub's last answer on whether an account may read, by its number | Used for 10 seconds, or until GitHub's wait is over |
| The caller's network address, with a count of requests | 1 minute |

GitHub's access token can outlast its sign-in in the door's memory for a moment: while a write that has begun is still using it, and while it waits to be given back ([Signing in: its rules](#signing-in-its-rules)). The door forgets the refresh token when the sign-in ends. It does not tell GitHub to stop that one, and GitHub's page does not say whether stopping the access token does.

In the person's own browser there are cookies, each for 10 minutes: one ties the consent page to that browser, and one carries each sign-in on the way to GitHub and back (at most two). A sign-in's cookie is cleared when GitHub sends the browser back with its `state`; nothing else touches it. All are only for the door, and only over HTTPS.

### What it writes down

On standard error, one line when it starts, saying where it listens and that sign-in is required, and one line per request: method, path (no query) and status, such as `agent-tale-mcp: POST /mcp 401`. Signing in adds lines such as `agent-tale-mcp: sign-in: a listed account signed in`, `… an account that is not on the list was refused`, `GitHub did not answer`, and the name of GitHub's error when it is one of GitHub's known ones. Reading adds one line for each copy fetched, such as `agent-tale-mcp: fetched the journal: 17 files, 45218 bytes, 17 asked of GitHub, 635 ms`, one for a fetch that failed, and, when GitHub refuses, its status alone (`GitHub refused the journal: 404`). Writing adds `a tale was sent` or `a waiting tale was changed`, and when something fails `GitHub refused a write:` and the status, `GitHub did not answer about a write`, or `a branch with no pull request was left`. Giving tokens back adds a line only when something is wrong: `GitHub did not take a token back:` and the status or `no answer` (401 means the app's client secret is wrong), `the queue of tokens to give back is full: one was not given back`, and at a stop `3 tokens were not given back`, with the number. **Never a tale's name, title, slug or number, a path or the repo's name.** **Never a header, a token, a body, a query, a code, a cookie, a secret or a GitHub login.** Never an address unless `AGENT_TALE_DOOR_LOG_ADDRESSES=yes`: an address is personal data (Thailand's PDPA). Turning it on means the log holds who reached the door and when, so it must be kept and deleted like any other personal data, and said so in the journal's privacy note. A setting's value is never printed, even when it is wrong.

### Its chip

The remote door's secure connections need a processor with certain instructions (D52): on x86-64 aes, pclmulqdq, bmi1, bmi2, popcnt, adx, avx and avx2; on ARM neon, aes, pmull and sha2. A Raspberry Pi 4, for one, lacks them. On such a chip `--remote` and `--remote-check` say so in a sentence and exit 1. The local door does not check the chip at all, and works on every one.

## Without the door

A coding agent that can already change files in the journal does not need the door: it can write a tale as a markdown file in `tales/` and run `agent-tale check` (see [journal.md](journal.md)). The door is for assistants that should not touch the files directly, and it keeps the rules for them.
