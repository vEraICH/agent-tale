# Fonts

The site hosts its one typeface itself. No npm package, no font CDN.

| File | What it is |
|---|---|
| `figtree-variable.woff2` | Figtree, roman, variable weight axis 300–900. Upstream name `Figtree[wght].woff2` |
| `OFL.txt` | Its licence, the SIL Open Font License 1.1 |

## Where they come from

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
