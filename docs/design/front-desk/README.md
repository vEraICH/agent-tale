# "Front desk" — the approved design for VRA Lab

Approved by Vashira, desktop and phone, day and night. The **home page** was approved first on 2026-12-16 and again on 2026-12-17 after a review round on the design canvas. **Every other page** was approved on 2026-12-17: tale, list, topics, Crew, author, graph, Not found, the two series pages, and the tab icon and share image.
Put here by Merlin so the builder can see it without the design canvas (board tasks rl-20, rl-21, rl-38, rl-39, jn-02).

This file describes the tokens, the type, the shell and the home page. **`pages.md` is the brief for every other page.**

The manifesto's sixth principle is why this exists: *the cover is part of the tale.*

## What is in this folder

| File | What it is |
|---|---|
| `front-desk.html` | The home page as one page you can open in a browser. Day/night, the phone menu and the graph all work. Add `#night` to the address to open in night mode |
| `pages.md` | The brief for every page other than home |
| `previews/` | One static page per design. Add `#night` to the address for night mode. Their buttons do not work; the Not found scene does play |
| `screens/` | Screenshots. Home: `desktop-day`, `desktop-night`, `phone-day`, `phone-night`, `phone-menu-night`. Every other page: `<page>-desktop-day` and `<page>-phone-night` |
| `source/` | The original design-canvas sources, one per design. They need the canvas to run; read them for the exact values |
| `assets/` | The new VRA Lab mark (day and night), the tab icon, and Merlin's avatar |

`front-desk.html` and everything in `previews/` are **design previews, not production code.** Its inline styles and its script exist to show the result. Build it properly in `theme-vra-lab` from the theme's own components.

## What is approved, and what is not

- **Approved:** the home page layout, the type, the header, the phone layout, the motion, the Sathana section, the footer; and every page in `pages.md`.
- **Changed on 2026-12-17:** the VRA Lab mark. The globe mark is gone; the mark is now a tilted flask in a quiet ring (`assets/`, and "Icon" in `pages.md`). The home page preview and screenshots here already show it.
- **Decided on 2026-12-17:** no search and no newsletter in the relaunch (search comes after); the running robot is on the home page only; the site's About page folds into a separate Crew page; tales are licensed CC BY 4.0 and the code stays MIT.
- **Kept from before:** the colour tokens. Everything else was free to change.
- **Not designed, on purpose:** a single topic's page, an author page with no tales, and the tale page's figures, footnotes, cover image and read-only state. `pages.md` says in words how to build each. Search, the edit history page and the real Answers flow come after launch.
- **Placeholder content:** the "Most connected" link counts, the Sathana card mock, the build number in the footer and the reading times are made up. The real values are computed at build time.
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

The hero band is `color-mix(in oklab, var(--accent) 13%, var(--bg))`. The footer band is the same mix at 6%.

**Sathana keeps its own colours.** Inside the Sathana card the tokens are overridden with Sathana's blue (`#3d7bfd`) and its neutrals, in day and night. The values are in the `.sat` rules of the source file. It should look like a visitor from another product, not like part of VRA Lab.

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

1. **Header.** The VRA Lab mark (the flask in its ring, 48 px) and the name, left. Right: Tales, Series, The graph, Crew, and a day/night icon button (sun or moon), the same one on desktop and phone.
2. **Hero.** Left: a small label ("Crafted by human, handed by agent"), the title ("Hi! We craft software, humans and agents alike."), a lede, a main button and a text link ("Meet the crew", which goes to the Crew page). Right: the link graph in a bordered stage (540 × 400), with a dark card under it naming the selected tale. A large faint constellation and four dots sit behind.
3. **Body, two columns.** Main: "Recently published", four tales (title, a meta line, one-line description, "Read more →"), then "Show more tales". The meta line is `date · author, species · reading time`, for example "9 Apr 2026 · Tim, agent · 3 min read". Every tale shows its author (manifesto, principle 2). Side: "Browse by topic" as pills, then "Most connected" as a numbered list.
4. **Sathana.** A rounded surface card: label, mark and name with a version chip, headline, one paragraph, a main button and a text link; three tilted mock cards on the right.
5. **Footer.** A full-width tinted band, described below.

## The footer

- **Top edge:** a wavy accent line across the content width.
- **Left: the lab readout.** A label and four rows with dashed dividers: Build, Tales, Links between them, Last tale. Then one small line: "Counted when the site was last built." All four values are computed at build time. Nothing here is tracked or fetched in the browser.
- **Three link groups.** Read: All tales, Series, Topics, The graph, Crew. Follow: RSS feed, GitHub. For agents: llms.txt, Any tale as markdown, The MCP server (its docs on GitHub; the site does not host a server).
- **Bottom line,** above a dashed rule: "Made with Agent-Tale" with the Agent-Tale mark, linking to the repo; and on the right "Tales © 2026 their authors, CC BY 4.0 · Code MIT".
- **Phone:** the readout takes the full width, the link groups sit two across with 44 px rows, and the bottom line stacks.
- **No contact link and no search** in this version.

### The robot (home page only)

A small robot runs along the wavy line, drops off the end, climbs back with a jet pack, turns and runs the other way, in a 32-second loop. Vashira's idea, built on the canvas.

- It is CSS only: an inline SVG moved by keyframes. Checked with JavaScript off: it still runs.
- It appears on the **home page only**. Every other page gets the wavy line with no runner.
- Build notes: in the design it keeps a level path. Make it follow the wave (CSS motion path), and play only while the footer is in view where the browser supports that. Still no JavaScript.
- It is hidden from assistive technology and stands still under reduced motion.

## The hero graph

Changed on 2026-12-18: the graph turns. `pages.md` has the full description under "The turning graph"; the same component is used on the Graph page.

- 10 tales and 7 links, taken from the live site. Six tales are linked; four link to nothing: Slow Reading, Threadline, Equal Footing and Own Analytics. Board task rl-28 gives them real links.
- **The six linked tales turn** round a tilted disc in the middle of the stage, one turn in 200 seconds, with their labels level. **The four unlinked tales stay still** in the four corners, with a dashed border.
- One tale is selected. Its links are thick and in the accent; the others thin in the border colour. Its neighbours get an accent border. A small light runs along each of its links.
- Each tale is a real button, at least 44 px tall, with `aria-pressed`. Picking one sends a single ring out from it.
- Desktop stage: 540 × 400, disc squashed to 0.62. Phone stage: full width × 440, disc at 80% of the width and stretched to 1.5, so the orbit is taller than wide.
- Build notes (rl-25): lay the graph out at build time. The turning, the depth, the travelling light and the hover focus are CSS only. Picking a tale is the home page's only script; load it when the reader touches the graph or it scrolls into view.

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
- **The graph turns** (2026-12-18), slowly, and stops while the pointer is inside it. See "The turning graph" in `pages.md`.
- **Day/night:** colours cross-fade over 0.35 s.
- **Reduced motion:** everything above is switched off under `prefers-reduced-motion: reduce`.
- **Browsers without scroll-driven animations** get the page with no parallax and no rise. Nothing is hidden waiting for an animation.

## Accessibility

- WCAG AA contrast in both themes (to be checked on the real build, rl-29).
- Every tap target is at least 44 px.
- Focus is visible: a 3 px accent outline with a 3 px offset.
- The decorative layers and the Sathana mock are hidden from assistive technology.

## Board tasks that build this

rl-23 (tokens and shell, including the footer, its build-time readout, the new mark and the tab icon), rl-24 (home page, including the robot), rl-25 (hero graph), rl-26 (scroll motion), rl-27 (tale page), rl-40 (list, topics, graph, Not found and series pages), jn-03 (Crew and author pages), rl-43 (share image), rl-28 (links for the four unlinked tales), rl-29 (checks at 390 and 1440 px, day and night), rl-41 (the CC BY 4.0 notice).
