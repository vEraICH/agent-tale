# Where the default theme's outside files came from

Every file in this theme that Agent-Tale did not write, where it came from, under which licence, and its SHA-256.
Each was downloaded with Vashira's permission (rust-09a and rust-09c, 20 Dec 2026; rust-09d, 21 Dec 2026), pinned by full commit ID, and
checked against the checksums Merlin read from those commits. A file is changed only with a new permission and a new line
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

## The fonts of `news`: Archivo

- **Source:** `github.com/Omnibus-Type/Archivo`, commit `211127690e8ff106c36c935f7e5e697114cff103` (2 Sep 2026).
- **Licence:** SIL Open Font License 1.1. Its text is `assets/style-news/OFL.txt`, unchanged, published beside the
  fonts.
- **As published:** each file is the upstream file, byte for byte, under its upstream name. One file for each weight,
  each declared on its own in `assets/style-news/news.css`, so a browser fetches only the weights a page uses; the
  running text's, Regular, is preloaded.

| In this theme | Upstream file | Bytes | SHA-256 |
|---|---|---|---|
| `assets/style-news/Archivo-Regular.woff2` | `fonts/webfonts/Archivo-Regular.woff2` | 52,348 | `b315af549bc79d980abe0bca0a648ecfa0106be1bf205bf9ed809e6381f24d0a` |
| `assets/style-news/Archivo-Medium.woff2` | `fonts/webfonts/Archivo-Medium.woff2` | 52,204 | `15a9502c5af2e23747c2e32bd739b1c86ed4b88d6b9f5a5dd9c57cb6625eb51b` |
| `assets/style-news/Archivo-SemiBold.woff2` | `fonts/webfonts/Archivo-SemiBold.woff2` | 51,104 | `5eb4dd14550d2c8771c20a8907fb17f0e9bcf57aa017fbc2cf571897b23a4135` |
| `assets/style-news/Archivo-Bold.woff2` | `fonts/webfonts/Archivo-Bold.woff2` | 53,360 | `e289950dd907735e2d22f91b3af387fb5bf235f26dc45fb1b9133875d4b4b23d` |
| `assets/style-news/Archivo-ExtraBold.woff2` | `fonts/webfonts/Archivo-ExtraBold.woff2` | 52,836 | `8cc0e60eef220aac8cbd4835928eb7bb89514f2e1458d130004a9f0283ad1c79` |
| `assets/style-news/Archivo-Italic.woff2` | `fonts/webfonts/Archivo-Italic.woff2` | 54,516 | `84377d8fd063525351f583e315bf665c8af931ffe47bae7dc53c920b1adb2625` |
| `assets/style-news/OFL.txt` | `OFL.txt` | 4,388 | `108b4e57c9c796d3d38d0428ca7ee39de47ad93187302718d9b2d8864b9b716b` |

## The fonts of `diary`: IBM Plex Sans and IBM Plex Mono

- **Source:** `github.com/IBM/plex`, commit `ba3013d72a8419a22c758cc51c44e04ac7ea565b` (24 Nov 2026), the "complete"
  files (not the "split" ones, which leave out letters other languages need).
- **Licence:** SIL Open Font License 1.1, **with the Reserved Font Name "Plex"**. So every file is used exactly as IBM
  publishes it: no subsetting, no converting, no merging; a changed file could not carry the name. Its text is
  `assets/style-diary/LICENSE.txt`, unchanged, published beside the fonts. plex-sans and plex-mono ship the same
  licence, byte for byte (checked: the same SHA-256), so one copy is kept.
- **As published:** each file under its upstream name, one for each weight, each declared on its own in
  `assets/style-diary/diary.css`; Sans Regular, the running text's, is preloaded.

| In this theme | Upstream file | Bytes | SHA-256 |
|---|---|---|---|
| `assets/style-diary/IBMPlexSans-Regular.woff2` | `packages/plex-sans/fonts/complete/woff2/IBMPlexSans-Regular.woff2` | 65,080 | `78efbe80177406a1b80d5925e706e3366290bf0d5309d7b0bd2d7f0d607f3c4c` |
| `assets/style-diary/IBMPlexSans-Medium.woff2` | `…/IBMPlexSans-Medium.woff2` | 69,148 | `0497fab52b9c10f9efbec00be509b16d449a1e277098f03af929ef1e7cbddb54` |
| `assets/style-diary/IBMPlexSans-SemiBold.woff2` | `…/IBMPlexSans-SemiBold.woff2` | 69,388 | `0fe2655c3c88b0b4c578b0046333fde7fb60d18419b9d07b4a1e115ac893e7f6` |
| `assets/style-diary/IBMPlexSans-Italic.woff2` | `…/IBMPlexSans-Italic.woff2` | 69,544 | `5eeffbe5e6de923ce1ae2d1fa4d3986cfeb2433770b3cb44ad31fdbaf6443c62` |
| `assets/style-diary/IBMPlexMono-Regular.woff2` | `packages/plex-mono/fonts/complete/woff2/IBMPlexMono-Regular.woff2` | 49,248 | `ba204497f16b6d334cee9d1e963a831b73e3a56e1d6300a8489d18df7214b350` |
| `assets/style-diary/IBMPlexMono-Medium.woff2` | `…/IBMPlexMono-Medium.woff2` | 50,400 | `33faf307fa6031fb4062276d7320a6d632de890cbb347576fd80cfa01077bc25` |
| `assets/style-diary/LICENSE.txt` | `packages/plex-sans/LICENSE.txt` | 4,456 | `7e6b2818edbd8f6a01ae80641cc8f16a51080d08fb4e532be3a0b6f74adb07da` |

## The Thai fonts (rust-09d)

Every site carries its style's Thai font (Vashira, 21 Dec). Each face is declared with Thai's `unicode-range`
(`U+0E01-0E5B, U+200C-200D, U+25CC`), under the name of the style's own font, so a browser fetches it only for a page
with Thai text.

### Anuphan, for `modern`

- **Source:** `github.com/cadsondemak/Anuphan`, commit `a8ee8448324cc13fb69d585c4f6da4994f7652b0` (12 Jul 2024).
- **Licence:** SIL Open Font License 1.1, no Reserved Font Name. Its text is `assets/thai-anuphan/OFL.txt`, unchanged.
- **Renamed, not changed:** the upstream name holds `[` and `]`. One variable file for every weight.

| In this theme | Upstream file | Bytes | SHA-256 |
|---|---|---|---|
| `assets/thai-anuphan/anuphan.woff2` | `Fonts/webfonts/Anuphan[wght].woff2` | 91,256 | `e1584d4d74a58a5618d73f535742b8941d517636960201f0d7fca6863c6c3c9f` |
| `assets/thai-anuphan/OFL.txt` | `OFL.txt` | 4,388 | `cbc57ac0dddda1b70f246a16358fc3c2a32628a23a6d10ef64f746141d3fb159` |

### IBM Plex Sans Thai, for `news` and `diary`

- **Source:** `github.com/IBM/plex`, commit `ba3013d72a8419a22c758cc51c44e04ac7ea565b` (24 Nov 2026), the "complete"
  files.
- **Licence:** SIL Open Font License 1.1, with the Reserved Font Name "Plex": every file exactly as IBM publishes it.
  Its `LICENSE.txt` is the same bytes as plex-sans's (checked), and a copy is kept beside these fonts as
  `assets/thai-plex/LICENSE.txt`, since a `news` site has no `style-diary/`.
- **One folder for two styles** (D44): `news` and `diary` both name `assets/thai-plex/`; the program holds it once.
- `news`'s headings that ask for 800 get Bold, declared twice, at exactly 700 and at exactly 800, so a browser
  takes it and never thickens it (Vashira, 21
  Dec). In `diary`, Thai in the mono's places (dates, marks, labels) takes these faces too, declared under Plex
  Mono's name.

| In this theme | Upstream file, under `packages/plex-sans-thai/fonts/complete/woff2/` | Bytes | SHA-256 |
|---|---|---|---|
| `assets/thai-plex/IBMPlexSansThai-Regular.woff2` | `IBMPlexSansThai-Regular.woff2` | 39,824 | `0350508969dad82ffd2b7608d8299454bf19ec54e464a16a66e5a9733e83654d` |
| `assets/thai-plex/IBMPlexSansThai-Medium.woff2` | `IBMPlexSansThai-Medium.woff2` | 41,132 | `8249537de3768f46ce7b04e9e832c47f3ffa84900bdac2b18968d431d8814c61` |
| `assets/thai-plex/IBMPlexSansThai-SemiBold.woff2` | `IBMPlexSansThai-SemiBold.woff2` | 41,528 | `83f9d86c099e0006077854cac1cf6f9d3177fb0c4f356254a7d56d047c097e52` |
| `assets/thai-plex/IBMPlexSansThai-Bold.woff2` | `IBMPlexSansThai-Bold.woff2` | 40,232 | `c65640f017e19c668aa927ec7e539d4306a8c77fec717ea979b12a1bb1c40121` |
| `assets/thai-plex/LICENSE.txt` | `packages/plex-sans-thai/LICENSE.txt` | 4,456 | `7e6b2818edbd8f6a01ae80641cc8f16a51080d08fb4e532be3a0b6f74adb07da` |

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

### One icon drawn here: "menu"

`news`'s phone menu needs the eighth icon of the design, "the menu". Lucide's `menu` was not among the files
approved, and no other outside file may be fetched without asking, so `templates/icons/menu.html` is three lines
drawn for this theme in the manner of the others (24 by 24, a 2 pixel stroke, round ends). It is not a Lucide file.
If Lucide's `menu` is approved, it can take its place.
