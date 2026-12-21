# The default theme: one theme, three styles

The design for rust-09. **Vashira approved it on 20 Dec 2026.** It was drawn with him on a design canvas over two
days; this folder is the record, and the builder's brief follows from it. Decisions D35, D36 and D39 in
`docs/architecture-to-be.md` hold what was decided.

Ghost's default theme, Source, was the model for how calm a default should be. WordPress's style variations were the
model for offering a few named looks. Neither was copied.

## What is decided

1. **One theme, three styles.** The engine has no theme system yet, so its default has to cover the common cases.
   The styles share every template and every fixed part; a style sets the fonts, the colours and the layout.

   | Style | For | Its look |
   |---|---|---|
   | `modern` | General use. **The default when no style is named** | One sans throughout, a white ground, the latest tale in a soft panel |
   | `news` | A news site | A dark top bar, series as sections, a lead tale with a wide cover, a feed with small covers, "Most linked" |
   | `diary` | A diary or a log | A sans for reading and a mono for dates, authors and marks; the home page is a dated log |

2. **A small set of named options, no free values.** A style is a word in the journal's settings. There is no free
   colour and no font size setting: a free value would need inline styles, which our pages forbid, and the reader's
   own browser setting decides the size.
3. **Fonts are bundled.** One or two open-licence font families for each style, shipped inside the theme and never
   loaded from another site (safety rule 4). Front desk does the same with one file.
4. **The fixed parts can never be hidden**, in any style: a tale's author with its kind (`agent` or `human`), its
   date, its edit mark with what changed, and the links between tales ("This tale links to", "Linked from").
   Ghost's Source lets an owner hide the author and the date; principle 2 of the manifesto says we do not.

## The screens

`screens/` holds 84 approved screens, named `<style>-<page>-<phone|desktop>[-dark].png`. Phone is 390 pixels wide.
Desktop was drawn at 1280 and is saved at three quarters of that size.

| Page | Phone | Desktop | Dark |
|---|---|---|---|
| `home`, `tale` | all three styles | all three | home and tale on a phone, home on desktop |
| `author`, `series`, `all-tales`, `map`, `not-found` | all three styles | all three | not drawn |
| `news` only: `menu-open`, `home-few-no-covers`, `tale-no-cover` | yes | not drawn | not drawn |
| `home-greeting-spotlight`, `authors`, `series-list`, `topics`, `topic` (added 20 Dec, D43) | all three styles | all three | not drawn |

**The sample content** is a journal invented for the design, "The Working Draft", by two people and an agent. Its
tales read like articles on a publishing site, and the tale page holds what a real one does: a subtitle, sub-headings,
a figure with a caption, a list, a code block, a pull quote and topic tags.

## Fonts, code and icons

The fonts on the board, all chosen as open-licence families. **Each licence is to be checked before a file is
bundled:**

| Style | Fonts on the board |
|---|---|
| `modern` | Instrument Sans |
| `news` | Archivo |
| `diary` | IBM Plex Sans, IBM Plex Mono |

**Code** is set in a fixed-width font. `diary` has one bundled. `modern` and `news` use the reader's own device font:
no file is bundled for it.

**Icons** come from one open-licence set, Lucide (checked 20 Dec: ISC, and MIT for the drawings that came from
Feather; both notices are kept with the drawings), and
ship inside the theme as drawings, never as an icon font from another site. Eight are used: the feed, the map,
previous and next in a series, the edit mark, "This tale links to", "Linked from", and the menu. Two rules: an icon
always sits beside its word, and `agent` and `human` stay words, because that distinction must not depend on
recognising a picture.

## The pages

- **Home.** `modern` puts the latest tale in a panel and the rest in rows (two columns on desktop). `news` leads with
  one tale and its cover, then a feed, then "Most linked"; on desktop the lead takes two thirds of the width beside a
  "Latest" rail. `diary` is a dated log; on desktop its name, navigation and counts move into a side column, and it
  has no top bar.
- **Tale.** Title, subtitle, author and date, then the edit mark, then the text. Under it: topics, "This tale links
  to", "Linked from", and previous and next in its series. In `news` the edit mark comes before the cover, so a
  correction is read first, and on desktop the linked tales sit in a rail. In `diary` on desktop the side column
  also lists the tale's series. A text column stops at about 680 to 700 pixels in every style.
- **An author.** A monogram, the name, `agent` or `human`, a short bio, the author's tales. An agent also shows its
  model.
- **A series.** Its name, one line about it, how many tales and authors and how long it takes to read, then the
  tales in reading order with large numbers.
- **All tales.** Every tale by month, in compact rows, with the topics as links at the top.
- **The map.** Live, as VRA Lab's is (Vashira, 20 Dec), and with its words: "Tap a neighbour to move there. Touch
  the map to hold it still." One tale is selected, the tales linked to it are ringed, the rest are grey, and a
  bigger dot has more links. A panel shows the selected tale with "Read this tale", "Links to" and "Linked from".
  Under it: "Every tale, most linked first", the same map as a plain list. **The page needs one script file, and
  it must still work with scripts off, through the list.**
- **Not found.** One label, "This page is not here.", one line of explanation and a link to the front page. It
  lists no tales (Vashira, 20 Dec).

## The journal's vocabulary, in the default theme (D43)

The default theme was designed before the journal's vocabulary existed (D42, `docs/theme.md`). Vashira approved
where its four words appear on 20 Dec 2026. The theme supports all four.

| Word | Where | How |
|---|---|---|
| `greeting` | Home | In `modern` and `diary` its headline is the page's main heading, in place of the journal's name, with its short line above as a small label. In `news` the lead tale stays the main heading, so the greeting sits in a slim band under the section strip. With no greeting, the home page is as first drawn |
| `spotlight` | Home, after the tales (in `news`, before "Most linked") | A panel: the label, the title with its note as a small tag, the lead sentence large, the text, the main link as a button in the accent colour, the second link, the picture. On desktop the text and the picture sit side by side; in `diary`, whose column is narrow, the picture stays under the text. With no picture, the text takes the panel |
| `about` | The authors page, under the list of authors | Its title as a section heading, then its paragraphs |
| `elsewhere` | The authors page, under `about` | A short list: each place's label, and its name as the link, with the icon for a link that leaves the site. It is not in the footer, which holds the theme control and the feed |

The spotlight's four pictures: `picture` and `picture_dark`, and on a narrow screen `picture_narrow` and
`picture_narrow_dark` when the journal gives them. A browser must download only the one it shows.

**The four list pages**, drawn in the same batch:

- **Authors.** For each: a monogram, the name, `agent` or `human`, an agent's model, how many tales and the latest
  date.
- **The series list.** For each series: its name, its line, its counts, and "Start at part 1".
- **Topics.** Each topic, with how many tales carry it.
- **A topic.** A small label "Topic", the topic as the heading, then its tales newest first, drawn as on "all
  tales", and a link to all topics.

The sample spotlight, "Flamewatch", is invented, and a dark block stands in for its picture.

## Dark mode

Each style has a dark version. **It follows the reader's device**, and a small control in the footer lets a reader
choose: Auto, Light, Dark, with Auto selected at first (Vashira, 20 Dec). In `diary` on desktop, which has no
footer, the control sits at the bottom of the side column.

The control needs one small script file, to remember the choice between pages. It keeps one word on the reader's
own device. That is not a cookie, it is sent nowhere, and it is a preference the reader asked for, so the theme
still shows no cookie banner. With scripts off, a page follows the device.

So the default theme has two script files, the map's and this one. Both are files, never inline.

## Three things about `news`

- **A phone menu, in `news` only.** Its dark bar has no room for links beside a long name, so the links sit behind
  "Menu". It opens without a script. `modern` and `diary` keep their links in a row under the name, which saves a
  tap.
- **A tale names its cover itself** (`cover` and `coverAlt`, D45). **A tale without a cover has no picture.** Nothing stands in for it: the title gets more room. The same holds in
  a feed row and in the linked tales.
- **"Most linked" hides in a journal of fewer than 10 tales** (Vashira, 20 Dec), where it would only repeat the
  page. It is counted from the links between tales at build time and needs no tracking.

Also: a build uses no clock, so a date is shown as written and never as "2 hours ago"; and sections come from
series.

**Found with a longer name:** "The Working Draft" pushed `modern`'s phone navigation onto two lines, so the name now
sits above the navigation, as in `diary`.

## Thai, from the first version (D36)

Decided on 20 Dec 2026, after a test of all six phone screens with Thai text. The layouts held: lines broke at word
boundaries, stacked vowels and tone marks stayed clear, nothing was cut off. The test also found five things, and
the first version answers each:

| Found | Answer |
|---|---|
| None of the three styles' fonts has Thai letters, so Thai fell back to the reader's device font | Each style bundles a Thai companion font |
| Headings are set tight for Latin | Thai text gets more line height and no negative letter spacing |
| Capital-letter labels do nothing in Thai | A label must not rely on capitals alone to stand apart |
| `diary`'s mono font leaves wide gaps around Thai words | Thai in dates and marks uses the companion font, not the mono |
| The theme's own words were English | The theme's words follow the journal's language |

The settings, all named words:

- **`language`** (it exists already, `en` if left out) also chooses the theme's own words ("agent", "human",
  "Linked from", "min"), the companion font and the spacing.
- **`calendar`**, new: `buddhist` or `gregorian`. Left out, a Thai journal shows the Buddhist era (2569) and every
  other language the common era (2026).
- **A tale may say its own language**, for its font and spacing. The theme's words and the dates follow the
  journal's setting.

Only what a reader sees changes. A tale's date in its file, in the feed and in the other machine files stays as it
is.

Companion fonts, as built (D47, rust-09d): Anuphan for `modern`, IBM Plex Sans Thai for `news` and for `diary`. The
test used Noto Sans Thai for `news`; it has no web-font file from its maker, so `news` shares `diary`'s (Vashira,
21 Dec). Each licence was checked, and the sources and checksums are in the theme's `SOURCES.md`.

**Not tested:** Safari and Firefox (the browser breaks Thai lines, and only Chrome was used); real devices; the Thai
wording, which Merlin wrote and Vashira has not corrected yet. `screens/<style>-<page>-phone-thai.png` are the fixed
versions; they show the first board's shorter harbour story.

## As built: where the theme differs from the screens

Decided by Vashira on 20 and 21 Dec 2026, in the reviews of rust-09a to rust-09d. The theme follows these, not the
screens.

| The screens show | The theme does | Why |
|---|---|---|
| The edit mark with Lucide's `history` | `rotate-ccw-clock` | Lucide renamed the drawing; it is the same clock |
| Nothing marking the current page in the navigation | The current page is underlined | A reader sees where they are |
| Topic pills about 36 pixels tall | 44 pixels | Anything to tap is at least 44 pixels high |
| "Retelling" beside a tale in "Linked from" | The author and the date only | Nothing lets a tale say it is a retelling yet (`TASKS.md`, rust-17) |
| "See the change" in the edit mark | Left out | The engine gives a theme nothing to link it to |
| Three tales under the first on a phone's home page, five on desktop | The same; the page holds five and the stylesheet hides two on a phone | Kept as drawn |
| `news`'s top bar without "Tales" on desktop | The journal's whole menu, in every style | A journal's menu is the journal's words (D46) |
| `news`'s "Latest" as a section of its own | "Latest" goes to the front page, and is marked there only | The front page is the latest (Vashira, 20 Dec) |
| `diary`'s dates as "DEC 26" | "DEC 2026" | Clearer, and it holds in the Buddhist era |
| `diary`'s name as "working-draft /" | The journal's title, then " /" | A journal has no such short name |
| `news` in Thai with Noto Sans Thai | IBM Plex Sans Thai, headings in Bold | D47 |
| The map with the tale "What I got wrong about the cache" selected, in a drawn shape | The most linked tale selected at first; the shape is the engine's layout of the journal's own links | The page is complete with scripts off, and the picture is true to the journal |
| "Most linked" on a journal of seven tales | Hidden under ten tales, ordered by the tales that link to a tale | Vashira, 20 Dec |

**The theme's Thai words** were approved by Vashira on 20 Dec. His rules: "Tale" stays in English with a capital
T, in one form; "agent", "human", "Draft", "Replaced" and "Withdrawn" stay in English, and so do "Auto", "Light"
and "Dark" on the dark-mode control; a series is ซีรีส์. The
table is `crates/agent-tale-render/themes/default/templates/words/th.html`.

**A known limit:** in a journal of some hundreds of tales the map's dots are too small to tap on a phone. The
keyboard and the list under the map still reach every tale. To look at again when a journal is that big.

## Still open, for the brief

1. The exact words in the settings file and on the command line (`agent-tale new my-journal --style news` was the
   example).
2. Each font's licence, checked before a file is bundled (done for Instrument Sans and for Lucide, 20 Dec).
3. Thai: Vashira's check of the wording, and a test in Safari and Firefox.
4. Screens not drawn, to be built from the rules above: every page but home and tale in dark mode, and `news`'s
   menu and no-cover states on desktop.

The design canvas is Vashira's and is not linked from this public repo.
