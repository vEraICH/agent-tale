# Themes

Vashira agreed this shape on 20 Dec 2026 (D40, D41).

**Built:** a theme's description (`theme.yaml`) and its options, the `theme:` section of a journal's settings, the
contract below (the data each template receives), the security header written by the engine, and the checks of the
built pages (rust-15, rust-15a). The journal's vocabulary (`spotlight`, `greeting`, `about`, `elsewhere`) and
`calendar`, given to every template; `supports`, with a warning for each word a journal sets that its theme does not
show; and `extra` gone (rust-16). Front desk, VRA Lab's theme, is on this engine. **The theme built into the
program**, `default`, with its three styles, `modern`, `news` and `diary` (rust-09a to 09c), each in light and dark:
an ordinary theme under this contract, loaded through the same code as a theme in a folder.

**Still the plan:** `agent-tale new` (rust-09e), and distributing themes (0.4.0). Where this page says what a theme
or a journal *will* do, it is marked so.

## The idea: a journal says what it means, a theme decides how it looks

A journal must be able to change its theme and lose nothing that matters. So every setting has to pass one test:

> Is it something the journal says, or how one theme looks?

That gives three layers.

| Layer | Who defines it | Example | When the theme changes |
|---|---|---|---|
| **1. The journal's intent** | The engine: one vocabulary, the same for every theme | `title`, `menu`, `language`, `spotlight` | It stays. The new theme shows it its own way |
| **2. What a theme supports** | The theme, in its description | "shows a spotlight", "has a dark mode", "has Thai" | `check` says what the new theme does not show |
| **3. A theme's own options** | The theme | `style: news` | An option the new theme does not have is ignored, with a warning |

A setting that holds words or an address is content, so it belongs to layer 1. Layer 3 is for look only.

**The first case.** Front desk shows a section about Sathana, and VRA Lab's settings named it by a key only that
theme knew (`extra: { sathana: … }`). Another theme would have dropped it without a word. In this design the journal
states an intent instead:

```yaml
spotlight:
  title: sathana
  lead: AI-native project management. The roadmap computes itself.
  link: { label: See Sathana, to: "https://sathana.example/" }
  picture: /images/sathana-board.png
  picture_alt: Sathana's board.
```

Front desk draws that as its Sathana section. The default theme draws it as a panel on the home page, after the tales. A
theme that shows no spotlight says so (`supports`), and `check` tells the owner in a warning. Every field, with its
limit, is in [journal.md](journal.md).

## A theme describes itself

One file, `theme.yaml`, at the top of the theme's folder:

```yaml
name: front-desk
version: 1.0.0
contract: 1
description: VRA Lab's theme
scripts: [graph.js, index.js, menu.js, theme.js]
supports:
  spotlight: true
  dark: true
  languages: [en]
options:
  style:
    choices: [modern, news, diary]
    default: modern
  robot:
    switch: true
```

| Field | What it is |
|---|---|
| `name`, `version`, `description` | Who the theme is. `check` names it. `name` is one word of lowercase letters, digits and `-`; `version` is three numbers; `description` is optional, up to 300 characters |
| `contract` | The version of this page's contract the theme was written for: `1`. An engine that does not know that version refuses the theme and says which one it knows |
| `scripts` | Every script file the theme ships (`.js` or `.mjs`, whatever its letters: `MENU.JS` is a script too), by its path under `assets/`. A script under `assets/` or `generated/` that is not listed is an error, and so is a listed one that is not there. `check` says how many scripts the theme runs |
| `supports` | Which parts of the journal's vocabulary the theme shows (layer 2): `spotlight`, `greeting`, `about`, `elsewhere` and `dark` (each true or false, false when left out), and `languages` (the language tags it has its own words in). Optional. When a journal sets a word the theme does not show, or its `language` is not one of the theme's `languages` (and the theme names any), `check` and `build` say so in a warning, never an error: a journal can change its theme and lose nothing but the showing |
| `options` | The theme's own choices (layer 3). Optional |

`name`, `version` and `contract` are required. A folder with no `theme.yaml`, or one that breaks a rule, is not
loaded, and each problem is an error naming the file and the key, as the settings file's are. A key the file does
not have is a warning.

## Options: look only, two kinds

| Kind | Holds |
|---|---|
| a choice | One word from a list, with a default |
| a switch | On or off, with a default |

There is no option for a line of text or an address: those are content. An option's value outside its list is an
error that names the allowed words. An option the theme does not declare is a warning, and is ignored, so a journal
can change its theme without first cleaning its settings. An option left out has its default, so a template never
meets an option without a value.

In `theme.yaml`, a choice has exactly `choices` (a list of words: lowercase letters, digits and `-`) and `default`
(one of them); a switch has exactly `switch`, whose value is its default. Anything else is an error. An option's
name is lowercase letters, digits and `_`, so a template can read it as `theme.options.<name>`.

**Files that go with a choice (D44, built in rust-09b; a word with several folders, and a folder several words share,
rust-09d).** A site holds only what its journal uses. A choice may say which of the theme's asset folders go with which
of its words:

```yaml
options:
  style:
    choices: [modern, news, diary]
    default: modern
    assets:
      modern: [style-modern/, thai-anuphan/]
      news: [style-news/, thai-plex/]
      diary: [style-diary/, thai-plex/]
```

- `assets` is optional, and goes with a choice only, never a switch.
- Each key is one of the option's choices; a word may be left out, and then has no folder of its own.
- Each value is a folder inside `assets/`, or a list of them; a single folder is written as it is (`modern:
  style-modern/`). A folder is written with its closing `/`, in the letters a script file's name may have: no `..`, no
  leading `/`, no part starting with a dot. It must hold at least one file. A word names a folder once.
- **A folder may go with more than one word** (`thai-plex/` above): the program holds it once. No named folder may
  hold another.
- **The engine publishes** every asset outside the named folders, as before, and each folder a chosen word names.
  A theme that says nothing about `assets` (Front desk) builds as it always did.
- **`check` and `build` stop** when a page, or a stylesheet the site publishes, points at a file of the theme that was
  not published, with the page or stylesheet and the line. In a page: every attribute that holds an address (`href`,
  `src`, `srcset`, `poster`, `data` …). In a stylesheet: each `url()` and each `@import "…"`, comments left out.

## In a journal's settings

```yaml
title: The Working Draft
language: en
spotlight:
  title: …
theme:
  style: news
```

- **`theme:`** holds the options of whichever theme the journal uses: a word for a choice, `true` or `false` for a
  switch.
- **`extra` is gone** (rust-16). A journal that still has it gets an error that says where its values belong: what
  the journal says to one of the words, a theme's look to `theme:`.
- **Which theme is used**, first match wins: `--theme <folder>` on the command line, then the journal's own theme
  folder, then the theme built into the program (`default`). A folder given with `--theme` that does not exist is an
  error; it never falls back to the built-in theme. A journal does not name a theme: that comes with distributing
  themes, in 0.4.0.

## The contract, version 1

What a theme must provide, and what it can rely on. This list is written from the code
(`crates/agent-tale-render/src/pages.rs`, `pages/graph.rs`, `theme.rs`). A change to it that breaks a theme is a new
contract version.

### What a theme provides

- **`theme.yaml`**, as above.
- **Ten templates**, which the engine asks for by name: `home.html`, `tale.html`, `list.html`, `topics.html`,
  `authors.html`, `author.html`, `series-list.html`, `series.html`, `graph.html`, `not-found.html`. A theme may have
  any others of its own, to extend or include. Templates are minijinja, and everything they print is escaped as HTML
  unless the engine marked it safe (a tale's body, an author's words).
- **Three folders:** `templates/`, `assets/` (published as they are, under `/assets/`, except names starting with
  `.`) and `generated/` (templates written once a build under `/assets/`, from data that holds no text anyone wrote).
- **Each page has a `<head>`**, with nothing before it but the doctype, comments and `<html>`. The engine writes the
  security header there; a page that writes its own is refused.
- **Data and no words.** The engine gives each template its data. What is written around it, and in which language,
  is the theme's own business.

### What every page gets

Every one of the ten templates gets `theme`, `site` and `readout`, and every one but `not-found.html` gets the same
`page`.

| Value | Fields |
|---|---|
| `theme` | `name`, `version`; `options`: every option the theme declares, by name, with the journal's choice or the default (a word, or true or false); `supports`: `spotlight`, `greeting`, `about`, `elsewhere`, `dark`, `languages` |
| `site` | `title`, `url` (empty when the journal has no address), `language`, `menu` (each `label`, `href`, `current`: whether the page is under it), `groups` (the footer: each `label` and `links`, each `label`, `href`), `licence`, `build` (when set), `description` (when set), `calendar` (`gregorian` or `buddhist`), `series` (the journal's series, in the order `/series/` lists them: each `name`, `slug`, `href`, `count`, and `current`, true on that series' page and on a tale in it), `latest` (the five newest published tales, each a tale as a list shows it, newest first, as `/tales/` lists them), and the journal's words: `spotlight`, `greeting`, `about`, `elsewhere` (below) |
| `readout` | `tales` (how many are published), `links`, `authors` (how many authors have a published tale: an author with a file once, one without by their name as written; so it can be more than the authors with a file, in a journal whose build warns of a name with no file), `first_tale` and `last_tale` (dates), `build` |
| `page` | `path`; with the site's address, `canonical` and `share` (`kind` `article` or `website`, `title`, `description`, `url`, `site_name`, `card`, and `image` and `image_alt` with a share picture; for a tale also `published_time`, `modified_time` and `author`); `feed` when there is a feed; for a tale also `description` and `markdown` (the address of its markdown copy) |

A value that does not apply is missing: it prints nothing, and an `if` on it is false. A true or false value prints
as `True` or `False`; test it with `if`. Dates are ISO 8601, written with the `date` filter: `{{ tale.date |
date("day") }}` gives `4 Apr 2026` (patterns `day`, `day_month`, `month`, `month_full`, `year`, `ymd`, `iso`; always
UTC). It follows the journal: the year is in its `calendar` (`4 Apr 2569` in the Buddhist era) and the month names
are in its `language` (`4 เม.ย. 2569` for `th`; English for any language but Thai, for now). `ymd` and `iso` are for
machines (a `datetime` attribute, a comparison) and stay in the common era. The `before` filter gives the text before a separator:
`{{ tale.title | before(":") }}`.

### The journal's words, as a template gets them

Each is missing when the journal does not set it, so `{% if site.spotlight %}` is the test. Every value is plain
text, escaped like any other: a theme never gets markup from these.

| Value | Fields |
|---|---|
| `site.spotlight` | `title`; `link` (`label`, `href`); and when set: `label`, `note`, `lead`, `text`, `more` (`label`, `href`), `picture`, `picture_dark`, `picture_narrow` and `picture_narrow_dark` (addresses in the site; a narrow one only with `picture`, its dark one only with it), `picture_alt` (set whenever a picture is, and for all of them) |
| `site.greeting` | `headline`; `line` when set |
| `site.about` | `title`, `text` (as written), `paragraphs` (a list: a blank line in `text` starts a new one) |
| `site.elsewhere` | a list, maybe empty, of `label`, `href`, and `name` when set |
| `site.description` | the journal's one sentence, when set |
| `site.calendar` | `gregorian` or `buddhist` |

A theme leaves a part out cleanly when its word is not set: no empty box, no heading over nothing.

**Choosing among the spotlight's pictures** (up to four: wide and narrow, day and night) is the theme's, with no script
and no inline style, and a reader's browser should download only the one it shows. What Front desk does, and why:
each picture is its own lazy `<img>`, and its stylesheet displays exactly one, by width (its 640 px) and by its day
and night. A lazy image that is not displayed is not fetched. A `<picture>` with `<source media>` is not used for
the width: Chrome fetches a `<picture>` whose `<source>` matches even when it is not displayed (seen on 20 Dec
2026). The day and night choice cannot be a media query in Front desk, since a reader can choose against their
system. Tried in Chrome: a phone downloads the narrow picture of its colour only, and a desktop the wide one of its
colour only; Firefox and Safari follow the same rule for lazy images, untested here.

### The shapes the pages share

| Shape | Fields |
|---|---|
| **a tale, as a list shows it** | `slug`, `href`, `title`, `description`, `date`, `minutes`, `words`, `author`, `series` (`name`, `href`, `part`, `count`), `draft` (true only in `dev`), `withdrawn` (a revision, when it is withdrawn: then it has no `description`, `minutes`, `words` or `cover`), `cover` (`src`, `alt`) when the tale names one, `lang` (the tale's own language tag, only when it is not the journal's `language`), `linked_from_count` (how many tales link to it: the tales its page lists as `linked_from`) |
| **an author** | with a file: `name`, `kind` (`human` or `agent`), `slug`, `href`, `role`, `model`, `avatar`, `words` (safe HTML), `lead` (the first paragraph, or the summary, as safe HTML). Without one: `name` alone, as the tale wrote it (and `kind` `agent` for a tale's `agent:`) |
| **a revision** | `date`, `kind` (`correct`, `replace` or `withdraw`), `reason`, `by` (`name`, and `kind`, `slug`, `href` when they have a file), `by_other` (made by someone other than the tale's author) |
| **a topic** | `name`, `slug`, `href`, `count` |
| **a series, in full** | `name`, `slug`, `href`, `description`, `parts` (tales, each with its `part` number), `count`, `authors` (of its parts, each once, in reading order), `first` and `last` (dates), `minutes` (added up), `start` (part 1's address) |
| **the topics** | `href`, `all` (by name), `row` (two or more tales, most first), `count`, `groups` (each `letter`, or none for the rest; `id`; `topics`), `letters` (A to Z: `letter`, `id`, `has`), `others` (whether any name starts with something else) |
| **a graph node** | a tale as a list shows it, and `id` (`t0`, `t1`, … most linked first), `links`, `linked`, `x` and `y` (its place on the disc, from -1 to 1; linked tales only), `angle`, and `links_to`, `linked_from`, `neighbours` (ids) |
| **a graph link** | `id` (`e0`, …), `from`, `to`, `both`, `x1`, `y1`, `x2`, `y2` |

### Each template

| Template | Address | What it gets beside the above |
|---|---|---|
| `tale.html` | `/tales/<slug>/` | `tale`: a tale as a list shows it, and `tags` (`label`, `href`), `model`, `series` (`name`, `slug`, `href`, `part`, `count`, `previous` and `next`, each a tale with its `part`, and `parts`: every part in reading order, each the same, with `current` true on the tale itself), `neighbours` (each tale it links to or is linked from, once, with `from` and `to`), `body` (safe HTML), `markdown`, `sections` (the level-2 headings: `id`, `text`), `linked_from`, `links_to`, `related`, `revisions`, `latest_revision`. A withdrawn tale has no `body`, `sections`, `neighbours` or `links_to` |
| `list.html` | `/tales/`, and `/topics/<tag>/` | `list` (`count`, `months` (`key`, `date`, `count`, `tales`), `tales`, and `topic` on a topic's page), `all_tales` (`count`, `href`), `topics` (the topics), `side` (`series`: `name`, `slug`, `href`, `parts`, and `author` when every part has the same one; `authors`: each author with `tales`; `feed`) |
| `topics.html` | `/topics/` | `all_tales`, `topics` |
| `authors.html` | `/authors/` | `authors` (`href`; `all`: each author with `tales`, `latest`, `first`; `count`: `all`, `human`, `agent`) |
| `author.html` | `/authors/<slug>/` | `author`: the author, and `tales`, `count`, `first`, `latest`, `topics` (with two or more of their tales, each with `count`), `series` (each in full), `others` (the other authors, as `authors.html` lists them); `authors` (as `authors.html`); `feed` |
| `series-list.html` | `/series/` | `series` (`href`, `count`, `all`: each in full, latest first), `all_tales`, `topics` (`href`) |
| `series.html` | `/series/<slug>/` | `series`: the series in full, and `topics` (across its parts, each with `count`) and `more` (the newest tales outside it); `all_series` (`href`, `count`), `all_tales` |
| `graph.html` | `/graph/` | `graph` (`href`, `json`, `pick` (the most linked), `count` (`tales`, `links`, `linked`, `unlinked`), `nodes`, `by_id`, `linked`, `tray` (the unlinked), `links`), `all_tales` |
| `home.html` | `/` | `home` (`newest`, `tales` (newest first), `connected` (the linked tales, most linked first, withdrawn ones left out), `graph_part(linked, unlinked)`, `json`), `topics`, `all_tales`, `authors` (`href`), `graph` (`href`) |
| `not-found.html` | `/404.html` | `page` (`path`, `noindex`, `feed`) in place of the usual one, `all_tales`, `home` (`href`), `graph` (`href`). Served for any unknown address, so every address in it starts from the root |

`graph_part(linked, unlinked)` gives a part of the graph for a page with room for only so much: the most linked
tales up to `linked`, laid out again, and the newest unlinked ones up to `unlinked`, as `pick`, `linked`, `tray`,
`by_id` and `links`. Withdrawn tales are left out.

**A generated file** (`generated/<name>`) gets `theme`, `graph` (`nodes`: `id`, `x`, `y`, `angle`, `links`; and
`links`) and `graph_part(linked, unlinked)` (`nodes` and `links`, the same shapes): ids, numbers and the theme's own
words, never a journal's text.

## The theme built into the program

`default` is Agent-Tale's own theme, for a journal with no theme of its own (D35, D39, D43; the design is in
`docs/design/default-theme/`). It is an ordinary theme under this contract, and passes every check `check` makes.

- **Where it lives:** `crates/agent-tale-render/themes/default/`, laid out as any theme is. Every file is compiled
  into the program with `include_bytes!` (`crates/agent-tale-render/src/default_theme.rs`): nothing is read from disk
  for it when the program runs, and nothing is downloaded. A test fails if a file of the folder is missing from that
  list. Its outside files (a font, icons) are listed with their sources, licences and checksums in its `SOURCES.md`.
- **Its version is the program's.**
- **Its one option, `style`:** `modern` (the default), `news` or `diary`. The style's name is on `<html>`
  (`data-style`). One set of templates serves all three. `assets/default.css` holds what they share, and `modern`'s
  values; `news` and `diary` each have their own stylesheet in their folder (`assets/style-news/news.css`,
  `assets/style-diary/diary.css`), loaded after it, with their fonts, their values and the rules where their layout
  differs (rust-09c). Where a template has a part only one style shows, it says so, and the part is a file of its
  own: `news`'s bar, phone menu and section strip (`parts/head-news.html`), its front page, greeting band and "Most
  linked" (`parts/home-news.html`, `greeting-news.html`, `most-linked.html`) and its Latest rail (`parts/rail.html`);
  `diary`'s side column (`parts/head-diary.html`) and front page (`parts/home-diary.html`).
- **`news`:** a dark bar in both modes; on a phone its links sit behind "Menu", a `<details>` that opens with no
  script; the series are its sections, in a strip under the bar. The front page leads with one tale and its cover,
  then a feed with small covers (on desktop the Latest rail beside the lead), then the spotlight, then "Most linked":
  the five tales the most tales link to, left out in a journal of fewer than ten tales. A tale's cover comes after
  its edit mark; a tale without one has no picture and nothing in its place, anywhere. The list pages have a Latest
  rail on desktop (`site.latest`, leaving out the page it is on).
- **`diary`:** a sans for reading and a mono for dates, authors, marks, labels and code; the front page is a dated
  log; on desktop a side column and no top bar, with the counts, or on a tale's page the parts of its series, and the
  dark-mode control at its foot. It shows no covers.
- **Its own words** come from one table for each language (`templates/words/en.html`, `th.html`), chosen by the
  journal's `language`; a language with no table reads English. An entry holds one form, or two where a language has
  a singular and a plural.
- **Light and dark** (rust-09b): a page follows the reader's device with no script. A listed script file,
  `assets/mode.js` (about 2 kB), reads the word a reader chose, sets it on `<html>` (`data-mode`) and answers the
  control in the footer: Auto, Light, Dark. It keeps that one word on the reader's device under the key
  `agent-tale-mode`, sends nothing and loads nothing, and is loaded in `<head>`, before the page is drawn. The
  control is in every page with the `hidden` attribute, and the script shows it: with scripts off there is none.
  The spotlight's dark pictures follow the reader's choice too, and a browser downloads only the picture it shows.
- **Each style's fonts** are in its own asset folder (`assets/style-modern/`, `style-news/`, `style-diary/`, each with
  its licence), published only when the journal chooses that style (D44). Each weight is declared on its own, and
  one font, the running text's, is preloaded.
- **The map** (rust-09d), at `/graph/`, in every style: a picture of the tales and their links, the most linked
  selected, a panel for the selected tale, and the plain list under them. The places are SVG attributes in the page,
  from the engine's layout, scaled so the outermost tale reaches the box's edge. With scripts off the page is
  complete; one listed script, `assets/map.js` (about 6 kB), loaded by that page only with `assets/map.css`, makes it
  answer: a tap, a click or Enter on a tale selects it. It reads the journal's own `/graph.json` and nothing else,
  sends and stores nothing, puts text in as text, and changes nothing if the data does not match the page. The
  picture moves a little by itself, holds still under a finger, the pointer or the focus, and stays still for a
  reader who asked for less motion. With no links, the page shows its counts and the list; with no tales, its
  counts.
- **Thai** (D36, rust-09d): every site carries its style's Thai font (Anuphan for `modern`, IBM Plex Sans Thai for
  `news` and `diary`), declared for Thai's letters only, so a browser fetches it only for a page with Thai text. Thai
  text gets more line height, no negative tracking, and no capitals in a label, through `:lang(th)`: on a Thai
  journal, and on a Thai tale in any journal, which carries `lang` on its article and wherever its title is listed.
- **No inline script and no inline style**, in any page.

## Safety belongs to the engine

A theme's templates cannot touch the machine during a build: the template language has no way to read a file or
reach the network. The risk is in the reader's browser, so:

- **The engine writes the security header** into every HTML page a build makes, itself, with one fixed policy, the
  same for every theme: the pages from the templates, the not-found page among them, and the redirects' pages. It
  goes at the start of `<head>`, just after `<meta charset>` when the head starts with it. So a page must have a
  `<head>`, with nothing before it but the doctype, comments and `<html>`. A page that brings its own
  `Content-Security-Policy` is refused, with the template's name.
- **`check` inspects the built pages** (and `build` with it: they are the same checks). Each of these is an error,
  with the page and the line:
  - a `<script>` with code in it, or an event attribute (`onclick`);
  - a `<style>` block, or a `style` attribute;
  - a script that is not one of the theme's listed files (`.js` or `.mjs`, whatever its letters);
  - anything loaded from another site: a stylesheet, script, frame, object, font, video or sound (`<video>`,
    `<audio>`, `<source>`, `<track>`), a manifest (`<link rel="manifest">`), an SVG `<use>`, or a picture
    (`<img>` with its `src` and `srcset`, `<picture>`'s `<source>`, SVG `<image>`, a video's `poster`,
    `<link rel="icon">` and the like, `<input type="image">`);
  - what the header cannot block, so only the check stops it: a `<meta http-equiv="refresh">` that sends the reader
    to another site, `<link rel="dns-prefetch">` or `rel="preconnect"` to another site (it tells that site a reader
    came), and a `ping` on an `<a>` or `<area>`;
  - a `<base>` element, or a `javascript:` address.

  A `data:` picture is the page's own, and passes. A link to another site (`<a href>`) is not a load, and passes.
  The engine's own redirect pages send the reader where the journal's settings say, which may be another site
  (D30). The theme's own stylesheets are read too: an `@import`, or any `url()`, that leads to another site.
  **A picture from another site in a tale's own text** is reported against the tale, with the address, and what to
  do: put the picture in the journal (in `public/`) and link to it there.
- **A journal's own pages in `public/`** (`.html`, `.htm`) are its owner's: they are copied as they are, without the
  header, and not read. `check` and `build` say how many go out so, and which, in one line. It is not a warning.

The policy, the one line every page carries:

```html
<meta http-equiv="Content-Security-Policy" content="default-src 'self'; img-src 'self' data:; style-src 'self'; script-src 'self'; base-uri 'self'; form-action 'none'">
```

A page loads only from its own site, pictures included: nothing is loaded from another site, so neither a theme nor
a tale can carry a tracking picture (Vashira, 20 Dec, rust-15a). So no theme can embed a video from another site or
load an outside font. **This may be opened up in 0.4.0**, when distributing themes is designed; it is strict on
purpose until then (Vashira, 20 Dec).

## The journal's vocabulary

Found on 20 Dec 2026 by going through every page of Front desk as VRA Lab runs it, and asking the test at the top
of this page. Vashira agreed the result (D42). rust-16 built it.

**New words**, each for something VRA Lab's theme held in its own templates, where another theme would have lost it:

| Word | What the journal says with it | Where it was in Front desk |
|---|---|---|
| `spotlight` | One thing it points its readers to: a title, a few words, an address, a label for the link | The Sathana section on the home page, from `extra.sathana` |
| `greeting` | How it greets a reader: a short line and a headline | The hero on the home page: "Crafted by human, handed by agent", "Hi! We craft software, humans and agents alike." |
| `about` | What the journal is: a title and a paragraph | "About VRA Lab" on the authors page |
| `elsewhere` | Its other places, named once: a label and an address for each | "GitHub" and "X" on the authors page, written again in the footer |

**`calendar`** is the journal's too, beside `language` (D36): it is about how this journal's readers read a date,
whatever the theme.

**Already the journal's**, and unchanged: `title`, `description`, `menu`, `footer`, `licence`, `build`,
`share_image`. One repair: Front desk's home page types its lead sentence into a template, and it is the same
sentence as `description`. It reads the setting instead.

**Front desk's own character**, which stays inside the theme: it calls the authors "the crew" and the map "the
graph". Another theme says what it likes. A journal does not rename pages in its settings.

**Front desk's options**, for look only, both switches: the robot that runs along the home page's footer, and the
"Lab readout" in the footer.

**A theme's own**, in any theme: its general words ("Read more", "Links to"), its explanations, its credit to
Agent-Tale.

Each word's fields and limits are in [journal.md](journal.md); what a template gets is under "The journal's words,
as a template gets them" above. Built in rust-16.

## Not decided yet

1. **Distributing themes**, and whether the fixed policy opens: 0.4.0.
