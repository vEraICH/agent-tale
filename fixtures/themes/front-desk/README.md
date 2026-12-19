# Front desk — VRA Lab's theme

The theme VRA Lab's pages are built with: the approved "Front desk" design (`docs/design/front-desk/`), day and night,
phone and desktop. **It belongs to VRA Lab, not to Agent-Tale.** It lives here until VRA Lab has its own repo, and
moves there at the relaunch. Agent-Tale itself has no default theme yet (board task rust-09).

The engine (`crates/agent-tale-render`) loads a theme from a folder when it builds a site:

```
themes/front-desk/
  templates/   base.html, header.html, footer.html, flask.html, tale.html, author-row.html, series-nav.html,
               neighbours.html, index-bar.html, list.html, list-lede.html, tale-row.html,
               topics.html, authors.html, author.html, crew-lede.html, series-list.html,
               series.html, series-lede.html, series-facts.html, graph.html, orb-map.html,
               orb-walk.html, orb-places.css, home.html, hero-limits.html, robot.html,
               not-found.html (minijinja)
  assets/      every file here is published at /assets/ (files starting with "." are not)
  generated/   graph.css and hero.css: written at each build to /assets/, from the graph's ids and numbers only
```

The turning graph is one component, `orb-map.html` (the whole map) and `orb-walk.html` (the phone walk), with its
own class names (`orb-`, `vg`), kept apart from the graph page's (`g`). Its tilt is a skin: `orb-k-flat` (0.5) on
the graph page; `orb-home` on the home page (0.62, 1.5 on phones), where `orb_pills` makes the tales pills and the
unlinked ones sit still in the corners. `orb-places.css` writes the places for both generated stylesheets.
`hero-limits.html` says how much of the graph the hero shows (eight linked, four unlinked).

The home page is VRA Lab's: its hero words and the Sathana section live in `home.html`. The Sathana section shows
only when the journal sets `sathana` (its address); `sathana_version` adds the version chip and `sathana_story` the
link "Read how we built it". The robot runs in the footer of the home page only (`footer_robot`).

The robot is drawn once, in `robot.html`: the home page's footer runs it, and the not-found page's scene
(`not-found.html`, written to `/404.html`) stops it at the gap in the line. That page asks for the slim footer
(`footer_variant = "slim"`); it is served for any unknown address, so every address in it starts from the root.

The engine gives each template data and no words: the theme decides what is written and how. A journal's own
template folder can replace any of these templates by name.

## Assets

| File | What it is |
|---|---|
| `assets/style.css` | The whole stylesheet: tokens, type, the shell and the tale page |
| `assets/theme.js` | Day/night: picks the theme before first paint, and runs the button |
| `assets/menu.js` | The phone menu: Escape and a click outside close it. It opens and closes without this |
| `assets/graph.js` | Picking in the turning graph, on the graph page and in the home page's hero: reads `/graph.json`; the map, the beads, the walk and the card follow the picked tale; on the graph page (`data-graph-address`) the address gains `#<slug>`. Holds the graph still while touched. Without it the page shows the most linked tale picked |
| `assets/index.js` | "In this tale": names the section being read in the phone bar and marks it in the side list; closes the phone list after a pick and on Escape |
| `assets/figtree-variable.woff2` | Figtree, roman, variable weight axis 300–900. Upstream name `Figtree[wght].woff2` |
| `assets/OFL.txt` | Figtree's licence, the SIL Open Font License 1.1 |
| `assets/favicon.svg` | The tab icon: the flask alone, amber by day and violet by night |
| `assets/apple-touch-icon.png` | The phone home-screen icon, 180 px |

## Where they come from

The font, its licence and both icons are copied byte for byte from the shell in PR #21 (branch `feat/rl-23-shell`,
commit `a00479b`): `packages/theme-vra-lab/src/fonts/` and `sites/vra-lab/public/`.

### Font and licence (from that branch's `fonts/README.md`)

- **Font:** `fonts/webfonts/Figtree[wght].woff2` in `googlefonts/figtree` at commit
  `032dfa7fe219ef3a02890d6d3add84eacc9aebfe`, the commit that google/fonts names as Figtree's source in
  `ofl/figtree/METADATA.pb`. google/fonts itself ships Figtree only as TTF.
  <https://raw.githubusercontent.com/googlefonts/figtree/032dfa7fe219ef3a02890d6d3add84eacc9aebfe/fonts/webfonts/Figtree%5Bwght%5D.woff2>
  sha256 `6b96ce6d4783658f09e2b92d468da8e542d57aa6e4bc461ab2e7ae71565fdc64`
- **Licence:** `ofl/figtree/OFL.txt` in `google/fonts` at commit `979fa3c1cbe8271f2e435dc57a78d35e46944159`
  (byte for byte the same file as in `googlefonts/figtree`).
  sha256 `140d37233e7f3ce7313798befa9600893bcceaf41a55fa0fa5ad52f7f657a268`

Renamed only to drop the brackets from the URL. The font data is unchanged.
There is no italic file: italics are slanted by the browser. Add `Figtree-Italic[wght].woff2` from the same
commit if real italics are wanted.

### Icons

- `favicon.svg` is byte for byte `docs/design/front-desk/assets/favicon.svg`.
  sha256 `c86f62d3674e2cca2074917b7b80d2becf0a41aa62face2e66801c7110fb41ca`
- `apple-touch-icon.png` was rendered in PR #21 from `sites/vra-lab/assets/brand/home-screen-icon.svg` (on that
  branch): the flask and its spark on `#f2f0ec`, no ring; the phone rounds the corners. The script that made it is
  not ported. sha256 `0ba0437583075ee44a46831f94aa83c67cbdc29b9a02bff227d907a042e1a9f0`
