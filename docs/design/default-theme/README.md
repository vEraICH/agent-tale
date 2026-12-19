# The default theme: one theme, three styles

The design for rust-09. **Not finished:** Vashira approved the direction on 20 Dec 2026, on a taste board, at phone
width only. Nothing here is a brief for the builder yet. Decision D35 in `docs/architecture-to-be.md` is the record.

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

1. Desktop width, for all three styles.
2. The other pages: an author, a series, the map, the list of all tales, "not found".
3. Dark mode for each style.
4. A tale without a cover, above all in `news`.
5. The exact words in the settings file and on the command line (`agent-tale new my-journal --style news` was the
   example).

The design canvas is Vashira's and is not linked from this public repo.
