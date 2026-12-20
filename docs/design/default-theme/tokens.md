# The default theme: its measures

The values the approved screens were drawn with (`README.md`, `screens/`). They are the builder's starting point:
where a screen and this page disagree, the screen wins, and the difference is worth a note in the pull request.

Every colour pair here was chosen to pass 4.5:1 for text. Check each one again in the built theme.

## Colours

| Token | `modern` light | `modern` dark | `news` light | `news` dark | `diary` light | `diary` dark |
|---|---|---|---|---|---|---|
| ground | `#FFFFFF` | `#0F1114` | `#FFFFFF` | `#121212` | `#F7F8F6` | `#121613` |
| text | `#111418` | `#F2F4F7` | `#0E0E0E` | `#F4F4F4` | `#16201B` | `#EEF2EE` |
| quiet text | `#59616B` | `#A3ABB5` | `#575757` | `#B4B4B4` | `#55615A` | `#A4AFA7` |
| line | `#E3E6EA` | `#2A2F36` | `#E2E2E2` | `#2E2E2E` | `#D5DAD5` | `#2B332D` |
| accent | `#1F4FD8` | `#8FB0FF` | `#C4161C` | `#FF6B6B` | `#0F6B4F` | `#6FD3A8` |
| soft ground (panels, code) | `#F3F5F8` | `#1A1D22` | `#F2F2F2` | `#1E1E1E` | `#EAEEEA` | `#1A211C` |
| text on accent | `#FFFFFF` | the ground | `#FFFFFF` | the ground | `#FFFFFF` | the ground |

`news` also has a bar colour, `#0E0E0E`, with white text, in both modes: the top bar, the phone menu and the "Most
linked" band. Its numerals there are `#FF6B6B`, its quiet text `#C9C9C9` and its lines `#3A3A3A`.

A link in running text is the accent colour, underlined.

## Type

Sizes are in CSS pixels as drawn; build them in `rem`, so a reader's own setting scales them. Phone is 390 wide,
desktop 1280.

| | `modern` | `news` | `diary` |
|---|---|---|---|
| Family | Instrument Sans | Archivo | IBM Plex Sans; IBM Plex Mono for dates, authors, marks and labels |
| Weights used | 400, 500, 600, 700 | 400, 500, 600, 700, 800 | Sans 400, 500, 600; Mono 400, 500 |
| Tale title, phone / desktop | 32 / 54, weight 700, tracking -0.03em | 31 / 52, weight 800, -0.025em | 27 / 42, weight 600, -0.02em |
| Page title (other pages) | 31 / 46 | 31 / 46 | 27 / 38 |
| Lead tale on home | 24 / 40 | 29 / 46 | (none: every tale is a row) |
| A row's title | 20 / 22 | 18 / 21 | 19 / 24 |
| Sub-heading in a tale | 22 / 28 | 22 / 28 | 22 / 26 |
| Subtitle under a title | 19, quiet text | 19 to 21, quiet text | 19, quiet text |
| Running text, phone | 17, line height 1.6 | 17, 1.6 | 17, 1.62 |
| Running text, desktop | 19, 1.7 | 18, 1.65 | 18, 1.7 |
| Author and date line | 13 | 12 | 12 to 13, mono |
| Small label | 12, capitals, tracking 0.08em, quiet | 12 to 13, weight 700, capitals, 0.06em, accent | 12, mono, capitals, 0.08em, quiet |
| `agent` / `human` tag | 11, weight 500, capitals, 0.04em, 1px border, 3px corners; `agent` in the accent colour, `human` in quiet text | the same | the same, in mono |
| Code | the device's fixed-width font, 14, line height 1.6 | the same | IBM Plex Mono, 14, 1.6 |

A title's line height is 1.03 to 1.15. Thai text needs more: about 1.35 for titles and 1.8 for running text, with no
negative tracking and no capitals (D36).

## Layout

| | `modern` | `news` | `diary` |
|---|---|---|---|
| Phone side padding | 20 | 16 | 20 |
| Desktop container | 1080, side padding 40 | 1200, side padding 40, 12 columns with a 32 gap | 1120: a 240 side column, a 72 gap, then the main column |
| Text column in a tale | about 680 | about 680, in the left 8 columns | about 700 |
| Corners | panels 12 to 16, code 10, topic links fully round | square; topic links 3 | square; topic links 3 |
| Edit mark | a soft panel | a soft panel with a 4px accent edge on the left | a 1px dashed border, in mono |
| Pull quote | a 3px accent edge, quiet text | a 4px accent edge, weight 700, 21 to 26 | a 3px accent edge, quiet text |
| Section heading (lists) | a small label | a small label under a 4px rule in the text colour | a small label in mono |

In every style: rows are parted by a 1px line; anything to tap is at least 44 pixels high; an icon is 16 pixels and
sits beside its word.
