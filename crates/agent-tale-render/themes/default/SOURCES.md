# Where the default theme's outside files came from

Every file in this theme that Agent-Tale did not write, where it came from, under which licence, and its SHA-256.
Each was downloaded with Vashira's permission (rust-09a, 20 Dec 2026), pinned by full commit ID, and checked
against the checksums Merlin read from those commits. A file is changed only with a new permission and a new line
here.

This file and `sources/` are not part of the theme: they are not compiled into the program and not published.

## The font: Instrument Sans

- **Source:** `github.com/Instrument/instrument-sans`, commit `7fa22308a3d0c94ee2b3cd537a1196b65db34a3e`
  (14 Jun 2023).
- **Licence:** SIL Open Font License 1.1, no Reserved Font Name. Its text is `assets/style-modern/OFL.txt`, unchanged; it
  is published beside the font files, as the licence asks.
- **Renamed, not changed:** the upstream names hold `[` and `]`, awkward in an address.

| In this theme | Upstream file | Bytes | SHA-256 |
|---|---|---|---|
| `assets/style-modern/instrument-sans.woff2` | `fonts/webfonts/InstrumentSans[wdth,wght].woff2` | 88,784 | `aa72922aafcc0dc18f36ec1d805b0212057dabe8b9d5b8b57f67035aea1b826d` |
| `assets/style-modern/instrument-sans-italic.woff2` | `fonts/webfonts/InstrumentSans-Italic[wdth,wght].woff2` | 94,888 | `e958f71ffb2d576dd6a9499bd9bb336ad060ab48e1920b2444d68919dee29ba5` |
| `assets/style-modern/OFL.txt` | `OFL.txt` | 4,403 | `9e27a72ed30eb49a08678f6a5d6ed98ec7ba5368f541637ee0683ec9134ef966` |

Each font file is a variable font: one file holds every weight from 400 to 700. The italic is fetched by a browser
only for a page that has italic text.

## The icons: Lucide

- **Source:** `github.com/lucide-icons/lucide`, tag `1.91.0`, commit `bc3f40176b3c9a1a1a926652a1c4de414d8d6356`
  (11 Dec 2026). Not 1.94.0, which was newer than the seven days our rule asks (`docs/agent/supply-chain.md`).
- **Licences, two in one file:** Lucide is ISC. The icons derived from Feather are MIT, and the file lists them; of
  these seven, `rss`, `arrow-left`, `arrow-right`, `arrow-up-right` and `corner-down-left` are among them. The
  whole file is kept unchanged, as `sources/lucide/LICENSE` with the drawings and as `assets/icons/LICENSE.txt`,
  published with the site whose pages carry the drawings.
- **How they are used:** each drawing is copied into a template (`templates/icons/<name>.html`), with its paths
  exactly as drawn; only the outer `<svg>` changes, to 16 pixels and hidden from screen readers, since an icon
  always sits beside its word.

| Icon | For | Bytes | SHA-256 of `sources/lucide/<name>.svg` |
|---|---|---|---|
| `rss` | the feed | 315 | `68297d9ec163f3d07bb4efac82c54bc62679a5e3ba37cf2dabb27d4c8de8bfe4` |
| `waypoints` | the map | 453 | `97f4eefc2548f3886749778befcdfb0620c8d9619799cbe3f1d2bb566b67dea9` |
| `arrow-left` | previous in a series | 262 | `c5f4b88076108eb1a0d95336e1aa7e7bb1419a3a92af96f6247d88cd3456f933` |
| `arrow-right` | next, and "read on" links | 261 | `288397fdb73bb4f783cf9eabb726ff47357df1d4e3f1201dd748090579f108b9` |
| `rotate-ccw-clock` | the edit mark (the design's notes say `history`, the name it had before) | 324 | `a98ff758157910b9fc9d42d5d5dc80c2f4e037afa5f8ea4dee5f5649f03d438d` |
| `arrow-up-right` | "This tale links to", and a link that leaves the site | 260 | `50b2503b9d11881142255466b7e3461d022b919735841c321d72003ac9959fe1` |
| `corner-down-left` | "Linked from" | 276 | `1e6eef07c5f63c794acbacd48067681e2ef81fc74a84cec619d6c567dd799679` |
| `LICENSE` | | 3,208 | `b495047bd93a9b06913511076f504daba17d5bbeb3e0650f3bb53a4220329c57` |
