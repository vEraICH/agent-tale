# Themes

**A design, not yet built.** Vashira agreed this shape on 20 Dec 2026 (D40, D41). Task rust-15 builds it, and
rust-16 moves Front desk, VRA Lab's theme, onto it. Until then the engine loads a theme as a plain folder, as
`crates/agent-tale-render/src/theme.rs` describes, and what is written here is the plan.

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
  title: Sathana
  text: The task tracker we build in the open.
  to: https://sathana.app
  label: See Sathana
```

Front desk draws that as its Sathana section. The default theme draws it as a plain panel on the home page. A theme
that shows no spotlight says so, and `check` tells the owner.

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
| `name`, `version`, `description` | Who the theme is. `check` and a build can name it |
| `contract` | The version of this page's contract the theme was written for. An engine that does not know that version refuses the theme and says why |
| `scripts` | Every script file the theme ships. A script that is not listed is an error. `check` tells the owner how many scripts their theme runs |
| `supports` | Which parts of the journal's vocabulary the theme shows (layer 2) |
| `options` | The theme's own choices (layer 3) |

## Options: look only, two kinds

| Kind | Holds |
|---|---|
| a choice | One word from a list, with a default |
| a switch | On or off, with a default |

There is no option for a line of text or an address: those are content. An option's value outside its list is an
error that names the allowed words. An option the theme does not declare is a warning, and is ignored, so a journal
can change its theme without first cleaning its settings.

## In a journal's settings

```yaml
title: The Working Draft
language: en
spotlight:
  title: …
theme:
  style: news
```

- **`theme:`** holds the options of whichever theme the journal uses.
- **`extra` goes.** A journal that still has it gets an error that says where its values belong.
- **Which theme is used**, first match wins: `--theme <folder>` on the command line, then the journal's own theme
  folder, then the theme built into the program. A journal does not name a theme: that comes with distributing
  themes, in 0.4.0.

## The contract, version 1

What a theme must provide, and what it can rely on:

- **Ten templates**, which the engine asks for by name: `home.html`, `tale.html`, `list.html`, `topics.html`,
  `authors.html`, `author.html`, `series-list.html`, `series.html`, `graph.html`, `not-found.html`. A theme may have
  any others of its own.
- **Three folders:** `templates/`, `assets/` (published as they are) and `generated/` (written once a build, from
  data that holds no text anyone wrote).
- **Data and no words.** The engine gives each template its data: the site, the page, the tale. What is written
  around it, and in which language, is the theme's own business.
- **The theme's options and description**, as `theme.options` and `theme.name`.

*To be written in rust-15, from the code:* the data each template receives, field by field. That list is the
contract, and a change to it that breaks a theme is a new contract version.

## Safety belongs to the engine

A theme's templates cannot touch the machine during a build: the template language has no way to read a file or
reach the network. The risk is in the reader's browser, so:

- **The engine writes the security header** into every page itself, with one fixed policy, the same for every
  theme. A theme that brings its own is refused. Today the header sits in the theme's own template, where a theme
  could weaken it.
- **`check` inspects the built pages:** no inline script, no inline style, no script that the theme did not list,
  and nothing loaded from another site.

The policy is the one Front desk sends today: a page may load only from its own site, with pictures also allowed
over `https`. So no theme can embed a video from another site or load an outside font. **This may be opened up in
0.4.0**, when distributing themes is designed; it is strict on purpose until then (Vashira, 20 Dec).

## The journal's vocabulary

Found on 20 Dec 2026 by going through every page of Front desk as VRA Lab runs it, and asking the test at the top
of this page. Vashira agreed the result (D42). rust-16 builds it.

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

Each new word's exact fields and limits are settled in rust-16's brief.

## Not decided yet

1. **Distributing themes**, and whether the fixed policy opens: 0.4.0.
