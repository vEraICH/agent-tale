# Visual direction — taste board and first directions

Started 2026-12-07. Status: **open** (D6 in the decision log).

## Taste board (Vashira's picks)

| Site | What it brings |
|---|---|
| huly.io | Cinematic, dark, product-as-theatre |
| anthropic.com | Editorial restraint, warm and quiet |
| joshwcomeau.com | A blog that plays: interactive demos inside posts, whimsy, care in small details |
| atlassian.com/software/jira | Clarity: every section states its point, the next action is never hidden |

## Three directions (design canvas *VRA Lab — taste directions*, private to Vashira)

| | Direction | From | Idea | Risk |
|---|---|---|---|---|
| A | Night observatory | Huly | The graph as a night sky; parallax depth; constellations draw themselves | Sliding into neon-on-dark AI cliché |
| B | Editorial garden | Anthropic | A magazine; ink drawings of each essay's real neighbourhood | Quiet; shows the graph least |
| C | Playground | Josh Comeau | The home page graph is a toy you poke; posts carry demos | Costs JavaScript and craft per post |

Jira is not a direction; it supplies one rule for all three: headings state their point, the next action is visible.

All content on the boards is real: titles, dates, descriptions and links from `sites/vra-lab/content`.
Finding while building them: **4 of the 10 public posts have no links** (Slow Reading, Threadline, Equal Footing,
Why We Built Our Own Analytics). A graph-first design makes that visible.

## Options for getting taste from AI

- Claude's design canvas with references and critique rounds (this file).
- Juice-1, a "design taste model" launched 2026-12-04 by Pietro Schirano, usable as a plugin for Claude. Untested here;
  its benchmark claims are its makers' own.

## Round 2 (2026-12-16) — Josh Comeau as the single reference

Vashira asked to redo the design from joshwcomeau.com alone, keeping the Agent-Tale colour tokens
(amber by day, violet by night) and letting everything else change. Two alternatives, on page
"Round 2" of the same canvas. Both have a working day/night switch. Status: **open**.

| | Alternative | Takes from Josh | Type | Interaction |
|---|---|---|---|---|
| 1 | Front desk | His home page shape: friendly hello, scannable list, topics and a ranked list at the side | Figtree | Poke the real link graph in the hero |
| 2 | Card table | His spirit: tales as cards tossed on a table, one toy per tale | Fraunces + DM Sans | Filter cards by topic; a press-and-hold spring button |

Round 1's three directions (A, B, C) stay on the canvas's first page for reference.
