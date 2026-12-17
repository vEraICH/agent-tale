# "Front desk" — the approved design for VRA Lab

Approved by Vashira on 2026-12-16 for the **home page**, desktop and phone, day and night.
Put here by Merlin so the builder can see it without the design canvas (board task rl-20).

The manifesto's sixth principle is why this exists: *the cover is part of the tale.*

## What is in this folder

| File | What it is |
|---|---|
| `front-desk.html` | The design as one page you can open in a browser. Day/night, the phone menu and the graph all work. Add `#night` to the address to open in night mode |
| `screens/` | Screenshots: desktop and phone, day and night, and the phone menu open |
| `front-desk-scroll.mp4` | A recording of the page being scrolled, to show the motion |
| `source/FrontDesk.dc.html` | The original design-canvas source. It needs the canvas to run; read it for the exact values |

`front-desk.html` is a **design preview, not production code.** Its inline styles and its script exist to show the result. Build it properly in `theme-vra-lab` from the theme's own components.

## What is approved, and what is not

- **Approved:** the home page layout, the type, the header, the phone layout, the motion, the Sathana section.
- **Kept from before:** the colour tokens. Everything else was free to change.
- **Not designed yet:** the post page (rl-21) and the author page (jn-02). Do not invent them from this page; wait for their designs.
- **Placeholder content:** the "Most connected" link counts and the Sathana card mock are made up. The real list is ranked by link count at build time.
- **Placeholder link:** "See Sathana" points to `#sathana`. Its public address is not decided (rl-22).

## Tokens

Day is amber, night is violet. Both are first-class; night is not an inversion of day.

| Token | Day | Night |
|---|---|---|
| `--bg` | `#f8f6f4` | `#07070b` |
| `--surface` | `#f2f0ec` | `#0e0f14` |
| `--text` | `#190f09` | `#eae7e4` |
| `--text2` | `#59514b` | `#84868b` |
| `--border` | `#e3e1dd` | `#17181d` |
| `--accent` | `#b66200` | `#9982f8` |
| `--ink` (accent used for text and links) | `#9c4900` | `#ad9cff` |
| `--btn` / `--btnfg` (main button) | `#9c4900` / `#f8f6f4` | `#9982f8` / `#07070b` |

The hero band is `color-mix(in oklab, var(--accent) 13%, var(--bg))`.

## Type

One family: **Figtree**, weights 400 to 800. The preview loads it from Google Fonts; the site should host the font itself, which is a new dependency to ask about first (supply-chain rule 5).

| | Desktop | Phone (640 px and below) |
|---|---|---|
| Body | 18 / 1.6 | 16 / 1.5 |
| Lede | 21 / 1.55 | 17 / 1.5 |
| Hero title | 60 / 1.04, weight 800, −0.03em | 32 / 1.12, −0.02em |
| Tale title | 30 / 1.15, weight 800, −0.02em | 22 / 1.25, −0.01em |
| Section label | 15, weight 700, `--ink` | 14 |
| Sathana headline | 44 / 1.06, weight 800 | 26 / 1.12 |

## Layout, top to bottom

Content width is 1180 px with 32 px side padding; on phones, 20 px.

1. **Header.** The VRA Lab mark in a subtle globe (48 px) and the name, left. Right: Tales, Series, The graph, Crew, and a Night/Day button.
2. **Hero.** Left: a small label, the title, a lede, a main button and a text link. Right: the link graph in a bordered stage (540 × 400), with a dark card under it naming the selected tale. A large faint constellation and four dots sit behind.
3. **Body, two columns.** Main: "Recently published", four tales (title, one-line description, "Read more →"), then "Show more tales". Side: "Browse by topic" as pills, then "Most connected" as a numbered list.
4. **Sathana.** A rounded surface card: label, mark and name with a version chip, headline, one paragraph, a main button and a text link; three tilted mock cards on the right.
5. **Footer.** Two lines: "The amber sleeps. The violet wakes." and "Every tale is also served as plain markdown, for the agents."

## The hero graph

- 10 tales and 7 links, taken from the live site on 2026-12-16. Four tales link to nothing: Slow Reading, Threadline, Equal Footing and Own Analytics. They are drawn with a dashed border. Board task rl-28 gives them real links.
- One tale is selected. Its links are drawn thick in the accent; the others thin in the border colour. Its neighbours get an accent border.
- Each tale is a real button, at least 44 px tall, with `aria-pressed`.
- Desktop and phone use **different node positions**, not a scaled copy: 540 × 400 on desktop, a taller 326 × 480 on phones. Both sets are in the source file.
- Build notes (rl-25): lay the graph out at build time and ship it as static SVG. Load JavaScript only when the reader touches it or it scrolls into view. It is the home page's only island.

## Phone layout

Measured against joshwcomeau.com at 390 px, after the first phone design was rejected.

- **Header:** mark and name on the left. On the right, two 44 px icon buttons: day/night (sun or moon), then the menu, which is last. The header sticks to the top.
- **Menu:** opens a panel under the header with four rows, each 52 px tall with a top border.
- **Buttons:** the main button is full width and 48 px tall.
- **Order:** topics come *before* the tales, as one row that scrolls sideways. "Most connected" comes after the tales.
- **Graph:** full width and 440 px tall, with the phone node positions.
- **No horizontal scrolling** of the page at 390 px.

## Motion

Motion orients or delights; it never decorates. All of it is CSS, with no scroll listeners.

- **Parallax:** hero layers drift at different speeds on scroll, using `animation-timeline: view()`. The graph stage drifts slightly against the text.
- **Rise:** tales, the side blocks and the Sathana card fade and rise as they enter the view.
- **Small touches:** the "Read more" arrow slides on hover; topic pills lift and tilt; the selected graph node grows slightly; the constellation turns slowly.
- **Day/night:** colours cross-fade over 0.35 s.
- **Reduced motion:** everything above is switched off under `prefers-reduced-motion: reduce`.
- **Browsers without scroll-driven animations** get the page with no parallax and no rise. Nothing is hidden waiting for an animation.

## Accessibility

- WCAG AA contrast in both themes (to be checked on the real build, rl-29).
- Every tap target is at least 44 px.
- Focus is visible: a 3 px accent outline with a 3 px offset.
- The decorative layers and the Sathana mock are hidden from assistive technology.

## Board tasks that build this

rl-23 (tokens and shell), rl-24 (home page), rl-25 (hero graph), rl-26 (scroll motion), rl-28 (links for the four unlinked tales), rl-29 (checks at 390 and 1440 px, day and night).
