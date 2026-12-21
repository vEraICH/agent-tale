# A journal, and the `agent-tale` program

A journal is a folder of markdown files. `agent-tale build` turns it into a website: plain files you can put on any static host. `agent-tale check` looks for problems without writing anything. `agent-tale dev` shows the journal in your browser while you write.

An assistant reads and writes a journal through the door, `agent-tale-mcp`, by the same rules for everyone: see [door.md](door.md).

## What a journal folder holds

```
my-journal/
  agent-tale.yaml    the settings (this file is what makes a folder a journal)
  tales/             the tales, as markdown; sub-folders are fine
  authors/           one markdown file per author
  series/            one sub-folder per series, each with a series.md
  public/            files copied into the site as they are (pictures, a robots.txt of your own…)
  theme/             the journal's own theme, if it has one
  _site/             the built site (written by agent-tale build)
```

Only `agent-tale.yaml` is required. A journal with no `theme/` folder is built with Agent-Tale's own theme, `default`, built into the program (see [theme.md](theme.md)); its look is chosen with `theme: { style: modern }`, `news` or `diary`. Each folder can be given another name in the settings.

## The settings file: `agent-tale.yaml`

```yaml
title: My Journal
address: https://journal.example
description: Notes on what I build.
menu:
  - { label: Tales, to: /tales/ }
```

| Key | What it is |
|---|---|
| `title` | The journal's name. Required; up to 100 characters. |
| `address` | The site's address, such as `https://journal.example`, with nothing after the `/`. Without it there is no feed, no sitemap, and no canonical or share tags (the build says so). |
| `description` | One sentence about the journal, up to 300 characters. Used by the feed, `llms.txt` and share tags. |
| `language` | The pages' language, such as `en` or `th`. `en` if left out. It also chooses the month names a page shows a date with (English, or Thai for `th`). |
| `calendar` | The era a page shows a date in: `gregorian` or `buddhist` (the common year plus 543). Left out: `buddhist` when `language` is `th`, otherwise `gregorian`. See below. |
| `build` | A label for this build that a theme may show, in quotes: `"20261217.1"`. |
| `share_image` | The picture shown when a page is shared, as an address inside the site: `/share.png` (put the file in `public/`). |
| `share_image_alt` | What that picture shows, in words, up to 200 characters. |
| `menu` | The header's links: a list of `{ label, to }`. `to` is an address in the site (`/tales/`) or a full URL. |
| `footer` | The footer's groups: a list of `{ title, links: [ { label, to } ] }`. |
| `licence` | The licence line, such as `Tales © 2026 their authors, CC BY 4.0`. |
| `folders` | Other names for `tales`, `authors`, `series`, `public`, `theme` and `out` (the built site), such as `tales: content/posts`. |
| `spotlight`, `greeting`, `about`, `elsewhere` | What the journal says, in words every theme can read. See "The journal's own words" below. |
| `theme` | Your choices for the theme's own options, by name: `theme: { style: news }`. See below. |
| `redirects` | Old addresses, each with where it went. See below. |

A key the program does not know is a warning that names it, so a typo like `adress` does not pass unnoticed.

**`extra` is gone** (rust-16). A journal that still has it gets an error: what the journal says goes to one of `spotlight`, `greeting`, `about` or `elsewhere`, and how its theme looks goes to `theme:`, if the theme has the option.

### The journal's own words: `spotlight`, `greeting`, `about`, `elsewhere`

These are things the journal says, so they belong to the journal, not to its theme: change the theme and they stay. A theme shows the ones it supports; when yours does not show one you have set, `check` and `build` say so in a warning, and the setting is kept.

```yaml
greeting:
  line: Crafted by human, handed by agent
  headline: Hi! We craft software, humans and agents alike.
spotlight:
  label: Also from this lab
  title: sathana
  note: v1.2
  lead: AI-native project management. The roadmap computes itself.
  text: Bring your own AI and run it yourself.
  link: { label: See Sathana, to: "https://sathana.example/" }
  more: { label: Read how we built it, to: /tales/how-we-built-it/ }
  picture: /images/board.png
  picture_dark: /images/board-night.png
  picture_narrow: /images/board-narrow.png
  picture_narrow_dark: /images/board-narrow-night.png
  picture_alt: A board with three cards.
about:
  title: About this journal
  text: |
    A workshop for things worth tinkering on.

    A blank line starts a new paragraph.
elsewhere:
  - { label: GitHub, name: someone, to: "https://github.com/someone" }
```

**`spotlight`**: one thing the journal points its readers to.

| Field | Required | Up to | What it is |
|---|---|---|---|
| `title` | yes | 60 | Its name |
| `link` | yes | label 30 | `{ label, to }`: the main link |
| `label` | | 40 | A short line above the title |
| `note` | | 20 | A short tag beside the title, such as a version |
| `lead` | | 120 | One sentence |
| `text` | | 600 | A paragraph |
| `more` | | label 30 | `{ label, to }`: a second link |
| `picture` | | | A picture in the journal, by its address in the site: `/images/board.png` |
| `picture_dark` | | | The same picture for a dark page. Needs `picture` |
| `picture_narrow` | | | The picture for a narrow screen, such as a phone, when the wide one does not read well small. Needs `picture` |
| `picture_narrow_dark` | | | The narrow picture for a dark page. Needs `picture_narrow` |
| `picture_alt` | with a picture | 200 | What the pictures show, in words: one text for all of them, since they show the same thing |

**`greeting`**: how the journal greets a reader. `headline` (required, up to 120) and `line` (up to 60).

**`about`**: what the journal is. `title` (required, up to 60) and `text` (required, up to 1,200). In `text`, a blank line starts a new paragraph; the lines of one paragraph are joined by a space.

**`elsewhere`**: the journal's other places, up to 8. Each is `{ label, name, to }`: `label` (required, up to 20) such as `GitHub`, `name` (up to 40) such as your name there, and `to` (required).

The rules for all four:

- **Plain text only.** No markdown and no HTML: a value is shown exactly as written, `<b>` and `**` included. A line break is an error, except in `about.text`.
- **Limits are in characters** (a Thai vowel mark is a character of its own). Going over one is an error that names the field and the limit.
- **An address (`to`)** is a page in the journal, starting with `/` (a `#fragment` is fine: `/#top`), or a full `https://` address. Nothing else: not `http://`, not `#top` alone, not `mailto:`.
- **A picture** is a path in the journal that starts with `/`, with no query or fragment, and the file must be in `public/`. A missing file is an error. Leave the narrow pictures out and a theme shows `picture` (or `picture_dark`) at every width.
- A field these words do not have is a warning, as for any other setting.

### The calendar

`calendar` changes only what a reader sees: the dates on the pages, in the theme's own forms (`4 Apr 2026`, or `4 เม.ย. 2569` for a Thai journal in the Buddhist era). The month names follow `language`: Thai for `th`, English for every other language for now. A date in a tale's file, the feed, the sitemap, `llms.txt` and every other file a machine reads stays as it is, in the common era.

`build` and `check` also warn when the journal's `language` is not one the theme has its own words in, if the theme names its languages.

### The theme's options: `theme`

```yaml
theme:
  style: news
  robot: false
```

A theme says in its `theme.yaml` which options it has (see [theme.md](theme.md)): a choice, one word from a list, or a switch, `true` or `false`. `theme:` holds your choices for the theme the journal uses.

- A value the option does not allow is an error that names the allowed words: `theme.style: must be one of modern, news or diary, not "magazine"`.
- An option the theme does not have is a warning, and is ignored. So you can change your theme without first cleaning your settings.
- An option you leave out has the theme's default.

Options are for how the journal looks. What the journal says (its name, its links, words or an address) is a setting of its own, never a theme's option.

### Old addresses: `redirects`

```yaml
redirects:
  - from: /posts/welcome
    to: /tales/welcome/
  - from: /about
    to: /authors/
```

A static host cannot answer "moved", so `build` writes a small page at each `from` (`posts/welcome/index.html`) that sends the reader on to `to`, names it as the canonical address, and asks search engines not to keep the old one. `from` is an address inside the site, not `/`, with no `..`, query, fragment or `%`; `to` is an address inside the site (a `#fragment` allowed) or a full `https://` address, never `http://`. A `from` may not be where the build writes a page, where a file of `public/` is, or another redirect's address (each an error), and a `to` inside the site that nothing answers is a warning. At most 1,000; redirects are in no list, sitemap, feed or `llms.txt`, and the build counts them apart from pages.

## The commands

```
agent-tale new   <folder> [--title <text>] [--author <name>] [--style modern|news|diary] [--language en|th]
agent-tale build [journal folder] [--theme <folder>] [--out <folder>] [--strict]
agent-tale check [journal folder] [--theme <folder>] [--strict]
agent-tale dev   [journal folder] [--theme <folder>] [--port <number>]
agent-tale --help
agent-tale --version
```

### Starting a journal: `agent-tale new`

`agent-tale new my-journal` makes a journal you can build at once, with just enough to start:

| File | Holds |
|---|---|
| `agent-tale.yaml` | `title`, `description`, `language` and `menu` (Tales, Authors, Map; Series is a commented line, for when the journal has one), and `theme: { style: … }` only when you ask for `news` or `diary`. `address` is a commented line: set it when you publish |
| `authors/<you>.md` | You, `kind: human` |
| `authors/assistant.md` | "Assistant", `kind: agent`, so an assistant can write through the door at once (`agent-tale-mcp my-journal --as assistant`, see [door.md](door.md)) |
| `tales/welcome.md` | A short welcome tale, by you, dated the day you ran `new` |

- `--title`: left out, the folder's name made readable (`my-journal` gives "My journal").
- `--author`: left out, "Your Name", in `authors/your-name.md`: put your own name there. Your file is named from
  your name as the engine makes a slug, whatever its letters (`Ann Lee` gives `authors/ann-lee.md`, `สมชาย ใจดี`
  gives `authors/สมชาย-ใจดี.md`). A name whose slug is empty (marks only), or is the assistant's, gets
  `authors/author.md`, the name kept as you wrote it inside.
- `--style`: `modern` unless given; `news` or `diary`.
- `--language`: `en` unless given; `th`. The welcome tale and the menu are in that language.
- A title or a name is checked by the same rules as the settings file and an author's file, trimmed of the spaces
  around it, and must be one line and not empty; one they would refuse is refused before anything is written. An
  option given twice is refused.

**What it never does:** write over anything (the folder must be missing, or there and empty: a single file in it,
hidden or not, and nothing is written); write outside the folder you name (it makes the folder, and its parents, if
they are missing); write through a link; run another program, reach the network, or read anything about you (your
name, git's settings, the environment). If writing fails part way, it says what was written and stops; it deletes
nothing.

A new journal has no `address` yet, so `check` and `build` give one warning about it, and `check --strict` fails
until you set one. That warning is honest: without an address there is no feed, no sitemap and no share tags.

### Every command

- The journal folder is the current folder unless you give one. It must hold `agent-tale.yaml`; parent folders are not searched.
- `--theme` uses a theme from anywhere, instead of the journal's `theme/` or the built-in theme. The order, first match wins: `--theme`, the journal's own `theme/`, the theme built into the program.
- `--out` writes the site anywhere, instead of `_site/` (build only).
- `--strict` treats every warning as an error. Use it in CI.

- `--port` chooses the port `dev` listens on (4321 unless you give one).

`build` checks everything first. If there is any error, it stops before writing or removing anything, and lists every problem, not only the first. Two builds of the same journal give the same bytes.

`check` also says which theme the journal uses, and how many script files it runs: `Theme: my-theme 1.0.0, which runs 2 script files.`

**Exit codes:** `0` done; `1` the journal has problems (for `new`: the machine refused a file part way); `2` the command was used wrongly (an unknown command or option, a folder that is not a journal, or for `new` a folder that is not empty).

Messages go to standard error, name the file (and the line, when known), and are coloured only in a terminal. Set `NO_COLOR` to turn colour off.

## Writing with `agent-tale dev`

`agent-tale dev` builds the journal and shows it at `http://127.0.0.1:4321/` (open the address it prints). When you save a file, it notices within about half a second, builds again, and the open page refreshes by itself.

- **It shows drafts**, each with a small "Draft" tag, so you can see what you are writing. `build` never includes them.
- **It answers only to your own machine.** It listens on `127.0.0.1` and nowhere else, and only to requests addressed to `127.0.0.1` or `localhost`. There is no option to change that.
- **It writes nothing.** The site lives in memory; no `_site/` folder, no temporary files.
- **When something breaks**, it keeps showing the last good build, lists the problems in the terminal, and shows them in a panel at the bottom of the page until they are fixed. If the journal has never built, every address shows the problems instead.
- If the port is taken, it says so; choose another with `--port`. Ctrl-C stops it.

## Errors and warnings

**Errors stop the build:** a bad settings file (`extra` among them, since rust-16); a spotlight picture that is not in `public/`; a tale whose frontmatter breaks the rules; two tales with the same slug (file name); a `--theme` folder that does not exist, a theme with no `theme.yaml` or one that breaks its rules, a script the theme ships but does not list, or a theme template that fails to load; a value in `theme:` the option does not allow; a file in `public/` where the build writes a page; a built page that the security header would block, or that loads from another site where the header cannot stop it (below); a picture from another site in a tale.

**Warnings let it go on:** a word (`spotlight`, `greeting`, `about`, `elsewhere`) your theme does not show; a `language` your theme has no words in; a broken `[[wikilink]]`; an author named in a tale with no file in `authors/`; an author or series file that breaks the rules (it is left out); a series folder no tale names; two parts of a series with the same number; topics that merged; an unknown settings key; a `theme:` option the theme does not have; a key `theme.yaml` does not have; a share picture that is not in the built site; no `address` set; a link out of the journal that was skipped; something that looks like a secret.

## Revised and withdrawn tales

A tale revised through the door (see [door.md](door.md)) carries its marks in its frontmatter (`revisions:`), and the built page shows them: an "Edited" line under the date with when, who and why, and a "History" section. A withdrawn tale keeps its page, with a notice of who withdrew it, when and why in place of its text. Its text and its description are left out of everything `build` writes (the page, the markdown copy, the feed, `llms.txt`, `graph.json`), and so are the links in it. It stays in lists, marked "Withdrawn", and in the sitemap. The file keeps the text: only what is built changes.

## Safety rules you may meet

- **Paths in the settings stay inside the journal.** A folder named with `..`, an absolute path, or a link that leads out is an error. `share_image` is an address in the site, never a file path. Paths you type on the command line (`--theme`, `--out`) are your own choice and may be anywhere.
- **Links are not followed out of the journal.** A link (symlink) in `tales/`, `authors/`, `series/`, `public/` or the theme that leads outside is skipped, with a warning.
- **The output folder.** `build` replaces the output folder's contents, but only if the folder is empty or holds the file `.agent-tale-site` that an earlier build left there. Any other folder is left as it is, and the build stops and says why. It is never the journal's own folder, or a folder that holds the journal. A link inside it is removed, never followed. The output folder is never read as input.
- **Your own files win.** A file in `public/` at an address where the program writes one of its own files (`robots.txt`, `rss.xml`, `sitemap.xml`, `llms.txt`, `graph.json`) is kept, and the build says so. At an address where the program writes a page, it is an error.
- **Secrets stay out of tales.** If a tale, an author file, a series file or the settings seems to hold a private key, an AWS access key id, a GitHub or Slack token, or an `sk-…` API key, the build warns with the file and the line. It never prints the secret, only its first four characters and its length. It is a warning, so a tale that explains a token's format still builds; `--strict` stops the build.
- **Drafts are never built.** A tale with `draft: true` stays out of the site.
- **Every page carries the security header, and the program writes it.** One fixed policy, the same for every theme: a page loads only from its own site, pictures included (a `data:` picture is fine), runs no script written in the page and has no style written in it. Nothing a theme or your settings set changes it, and a theme that writes its own is refused. `check` and `build` read every page they write and stop, with the page and the line, at what the header would block in a reader's browser, and at what it cannot block: a `<script>` with code in it or an `onclick`-style attribute; a `<style>` block or a `style` attribute; a script that is not one of the theme's listed files; anything loaded from another site (a stylesheet, script, frame, object, font, picture, video or sound, a manifest, an SVG `<use>`); a refresh that sends the reader to another site, `dns-prefetch` or `preconnect` to another site, or a `ping`; a `<base>` element or a `javascript:` address. A link to another site is fine: it is not a load.
- **Pictures come from your journal.** A tale that shows a picture from another site (`![A chart](https://charts.example/c.png)`) stops the build, with the tale's name and the address: put the picture in `public/` and link to it there (`![A chart](/images/c.png)`).
- **Your own pages in `public/` go out as they are.** An `.html` or `.htm` file there is copied without the security header and is not read. `check` and `build` say so in one line, naming each: `1 of the journal's own pages in public/ goes out as it is, without the security header: google1234.html.` It is not a warning, so `--strict` does not stop on it.
