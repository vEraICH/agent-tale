# The sign-in pages of the remote door

The design for the pages a person sees while signing in to the remote door (rust-07c2). Merlin drew it and
**Vashira approved it on 22 Dec 2026.** It is the default theme's `modern` style, light and dark. The screenshots are
of the built pages in Chrome.

- **The words** are in `crates/agent-tale-mcp/src/remote/pages.rs`.
- **The look** is in one place: `crates/agent-tale-mcp/src/remote/look.rs` and `look/sign-in.css`. Every value a look
  may change is in the stylesheet's `:root`. The font and its licence are the default theme's own files.
- **A theme changes the look, never the page's HTML.** What a consent page says is a safety matter and stays the engine's. A stylesheet can still hide, move, cover or add words, so a look is trusted as far as the door itself ([Your own look](../../door.md#your-own-look)).
- **Nothing comes from another site**, nothing is inline and there is no script. The door serves the files itself,
  from a folder named by a hash of them, and a browser may keep them for a year.

An owner can give the door a look of their own, in a folder ([Your own look](../../door.md#your-own-look), D56). The
pictures here are of the built-in one.

| Page | Phone, light | Phone, dark | Desktop, light |
|---|---|---|---|
| Allow, the Claude app | [picture](allow-claude-phone-light.png) | [picture](allow-claude-phone-dark.png) | [picture](allow-claude-desktop-light.png) |
| Allow, Claude Code | [picture](allow-claude-code-phone-light.png) | [picture](allow-claude-code-phone-dark.png) | [picture](allow-claude-code-desktop-light.png) |
| Not on the list | [picture](not-listed-phone-light.png) | [picture](not-listed-phone-dark.png) | [picture](not-listed-desktop-light.png) |
| Expired | [picture](expired-phone-light.png) | [picture](expired-phone-dark.png) | [picture](expired-desktop-light.png) |

The focus ring, which shows where the keyboard is: [desktop, dark](focus-desktop-dark.png).

Every other message page has the layout of "Not on the list".
