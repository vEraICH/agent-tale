# The default theme: one theme, three styles

The design for rust-09. **Not finished:** Vashira approved the direction on 20 Dec 2026, on a taste board, at phone
width. Nothing here is a brief for the builder yet. Decisions D35 and D36 in `docs/architecture-to-be.md` are the
record.

Ghost's default theme, Source, was the model for how calm a default should be. WordPress's style variations were the
model for offering a few named looks. Neither was copied.

## What is decided

1. **One theme, three styles.** The engine has no theme system yet, so its default has to cover the common cases.
   The styles share every template and every fixed part; a style sets the fonts, the colours and the home page's
   layout.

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

Companion fonts used in the test, each small (about 7 to 12 KB a weight) and chosen as open-licence; **each licence
is to be checked before a file is bundled:** Anuphan for `modern`, Noto Sans Thai for `news`, IBM Plex Sans Thai for
`diary`.

**Not tested:** Safari and Firefox (the browser breaks Thai lines, and only Chrome was used); real devices; the Thai
wording, which Merlin wrote and Vashira has not corrected yet. `screens/<style>-<page>-phone-thai.png` are the fixed
versions.

## Desktop width

`screens/<style>-home-desktop.png`, at 1280 pixels, shown to Vashira on 20 Dec 2026. **Not approved yet.** `modern`
puts the latest tale in a wide panel and the rest in two columns. `news` gives the lead tale two thirds of the width
beside a "Latest" rail, then a row of three and "Most linked" as a band. `diary` moves the name, the navigation and
the counts into a side column and has no top bar.

## What the board showed

`screens/` holds the six screens as approved: `<style>-home-phone.png` and `<style>-tale-phone.png`. The journal in
them, "Harbour Log", and its two authors are invented for the design.

The fonts on the board, all chosen as open-licence families. **Each licence is to be checked before a file is
bundled:**

| Style | Fonts on the board |
|---|---|
| `modern` | Instrument Sans |
| `news` | Archivo |
| `diary` | IBM Plex Sans, IBM Plex Mono |

Three things about `news`:

- **It leans on covers.** The coloured blocks stand in for cover pictures. A tale with no cover needs a designed
  fallback.
- **No "2 hours ago".** A build uses no clock, so a date is shown as written.
- **Sections come from series.** "Most linked" is counted from the links between tales at build time. It needs no
  tracking.

## What is still to design, before a brief

1. Desktop width: the home pages are drawn and wait for approval; the tale page is not drawn.
2. The other pages: an author, a series, the map, the list of all tales, "not found".
3. Dark mode for each style.
4. A tale without a cover, and a journal with only a few tales, above all in `news`.
5. The exact words in the settings file and on the command line (`agent-tale new my-journal --style news` was the
   example).

The design canvas is Vashira's and is not linked from this public repo.
