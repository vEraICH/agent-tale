# To-be architecture: Agent-Tale in Rust

> Status: **built through stage 6, and live.** Direction decided by Vashira on 2026-12-18. Agent-Tale 0.1.0 was
> released on 2026-12-19, VRA Lab was relaunched on it the same day, and the Node version was removed (tag
> `node-final`). The default theme and `new` are built on `develop` (rust-09), not released yet. Still to come: the
> remote door (rust-07), releases for other systems (rust-08), analytics (rust-12). The board is `TASKS.md`.
> This document keeps its name. It was written as the plan, and it is now the record: the decisions table is the
> authority, and the sections after it describe the design as decided, with what changed noted in the table.
> Written by Merlin. Product direction: `docs/product/manifesto.md`.

## In one paragraph

Agent-Tale is rebuilt in Rust as a program that runs and exits, in the manner of Hugo and Zola. It reads a journal's
markdown files and writes a static site. The door (the one way in for everyone who writes) is part of it. One journal is
one repo, and the engine is something that repo uses; VRA Lab moves out of this repo and becomes an ordinary user of
Agent-Tale. The relaunch of vra-lab.tech waits for the Rust version and goes out as a static site.

## The picture

```
WHO                    WHAT THEY REACH                THE PROGRAMS                     THE JOURNAL

Readers ──HTML──────►  The journal (static site)  ◄─builds─  agent-tale  ──reads───►  The journal's own repo
Machine readers ─.md►  pages · .md copies ·                  (Rust, never listens)    content/*.md (the truth)
                       llms.txt · rss · sitemap                core                    templates/ (optional)
                                                               render      ──writes──► journal settings
                                                               commands
Agents ──MCP tools──►  The door                   ──────────►  agent-tale-mcp ─writes─► tales, by the door's rules
People ──MCP prompts►  tools · prompts                         (door core)  (file or   git history = the record
                       (later: editor in chat,                 local door:  commit)    of every revision
                        sign-in)                               a pipe now;
                                                               remote door later

                                    push to the journal's repo ──► the host rebuilds the site
```

## Decisions (Vashira, 2026-12-18)

| # | Subject | Decision |
|---|---|---|
| D1 | Language | Rust for the door, the core and the page renderer. JavaScript only in the reader's browser (the graph, later the editor). |
| D2 | Shape | One program, `agent-tale`, for everything up to level 1. It runs and exits. It is not a server. |
| D3 | The split | **Partly replaced by D25 (19 Dec): the local door is no longer inside `agent-tale`; it is `agent-tale-mcp`.** The local door lives inside `agent-tale` and talks through a pipe (stdio), with no port. The remote door is a second program, `agent-tale-mcp`: the only part that faces the internet and may commit to a journal. Nobody gets it unless they install it. |
| D4 | Content | One journal, one repo. The engine's repo holds no journal. |
| D5 | Order | Relaunch VRA Lab as a static site first (level 1). The remote door comes after. Publishing for outside users comes after the relaunch. |
| D6 | Repo | This same GitHub repo, with a fresh start. The Node version is kept on a tagged branch. |
| D7 | Security | Designed as "a safe toy for a casual user". The rules are below. |
| D8 | Libraries | `markdown`, `minijinja`, `rmcp`, `dist`, and Cargo's own waiting period for new versions. See "Building blocks". |
| D9 | Publishing for a casual user | Two ways at the relaunch: drag the built folder onto a host's drop page, or start from a template repo that builds and publishes itself. A `publish` command is held until people ask for it. |
| D10 | Tools for people who write | The command line and prompts on the door for the relaunch. An editor inside the chat comes with the remote door. A web page to write on is parked. |
| D11 | Who does what | Merlin researches and writes each task. Tim builds. Vashira decides and merges. |
| D12 | The line | The engine holds no journal's name, words or pictures. Front desk is VRA Lab's theme and the only theme for now; it lives in `themes/front-desk/` until VRA Lab has its own repo. A plain default theme for Agent-Tale comes after the relaunch. |
| D13 | Authors | An `authors/` folder, one file per author, `kind: human` or `agent`. |
| D14 | Addresses | A tale is at `/tales/<slug>/`; an author at `/authors/<slug>/`. |
| D15 | The model line | "Wrote this tale on …" is a fact about the tale, from the tale's own `model` field; an author's `model` says what the author runs on today. |
| D16 | Authors' address | All authors at `/authors/`; a journal's own word for them (VRA Lab's "Crew") is a label, not an address. |
| D17 | Series | A series keeps its description in `series/<slug>/series.md`; tales name their series in frontmatter. Exporting a series as a folder of its tales comes later. |
| D18 | Generated theme files | A theme may have generated files (`generated/`), written once a build under `/assets/` from data that holds no free text: ids the engine makes, and numbers. The graph's positions and its hover rules reach the page that way, as `/assets/graph.css`, so the security header needs no exception. |
| D19 | What machines read | The feed (`/rss.xml`), the sitemap (`/sitemap.xml`), `/llms.txt` and `/robots.txt` are the engine's files, not the theme's. They use no clock (a build date is the newest tale's date), so two builds give the same bytes. A journal's own file at the same address wins, and the build says so. |
| D20 | Share pictures | For the relaunch, one share picture for the whole journal: a file the journal keeps, named in its settings. A picture for each tale comes later as a separate optional program, so `agent-tale` stays light (drawing text into a picture would about double its dependencies). |
| D21 | Settings | A journal's settings file is `agent-tale.yaml`, in YAML, at the top of its folder; its presence makes a folder a journal. Every path in it stays inside the journal. Paths given on the command line (`--theme`, `--out`) are the person's own choice and may be anywhere. |
| D22 | A journal's layout | `tales/`, `authors/`, `series/`, `public/`, `theme/`, and `_site/` for the built site; each can be renamed in the settings (`folders:`). |
| D23 | The commands | The commands add no dependency: arguments are read by hand. `agent-tale new` came with the default theme (rust-09e, D48). |
| D24 | `agent-tale dev` | `dev` serves the site from memory on `127.0.0.1` only, answers only to `Host: 127.0.0.1:<port>` or `localhost:<port>`, shows drafts, and writes nothing to disk. The server and the watching use the standard library only; there is no option to listen anywhere else. |
| D25 | The door's program (19 Dec) | The door is one program, `agent-tale-mcp`: the local door now (a pipe, no port), the remote door later. `agent-tale` holds no MCP code. This replaces the part of D3 that put the local door inside `agent-tale`. Reason: the official MCP library brings about 63 crates and an async runtime, and the standard changed deeply in July 2026. The rules live in a plain library, `agent-tale-door`, used by every way in. |
| D26 | The door's rules (19 Dec) | Every write names an author with a file. A new tale is dated "now". A revision needs a reason and leaves a mark with who, when and why; the original date, the author and earlier marks never change. The same rules for people and agents. The door refuses a broken tale and one that seems to hold a secret. It writes only tales, only inside the journal, and never overwrites one tale with another. |
| D27 | The local door's author (19 Dec) | The local door trusts the author its caller states, if that author has a file: on the writer's own machine nothing can verify the caller. `--as <author>` pins the author for a session (the tools then take no author), and `--read-only` offers reading only. Sign-in belongs to the remote door. |
| D28 | A withdrawn tale (19 Dec) | A withdrawn tale keeps its address and shows who withdrew it, when and why. Its text and its description are built nowhere (its page, its markdown copy, the feed, `llms.txt`), and its links out are dropped from the graph; links to it stay. The file keeps the text. |
| D29 | Hosting VRA Lab (19 Dec) | VRA Lab is hosted on GitHub Pages, from its own repo `vEraICH/vra-lab`, private for now. The journal's repo downloads a released, checksummed `agent-tale` and does not compile it. |
| D30 | Old addresses (19 Dec) | Old addresses are kept alive by `redirects` in the settings: the build writes a small page at each, the engine's own, which sends the reader on to the new address. A plain list, no patterns. |
| D31 | Releases (19 Dec) | Releases are made by hand, from `main` only, by a workflow that runs on nothing else (`.github/workflows/release.yml`): the one exception to "pull requests only". It makes a draft holding the two programs for Linux on x86-64, `SHA256SUMS` and GitHub's signed record of where they were built; Vashira publishes it. The first is 0.1.0. |
| D32 | The fresh start (19 Dec) | The Node code is removed and tagged `node-final`. The test tales and Front desk stay as frozen fixtures (`fixtures/`), Front desk until rust-09. Documents about the Node version are deleted, not archived. |
| D33 | Sharing and announcing (19 Dec) | Readers share a tale through a card for each tale and plain share links: ordinary links, no script, nothing loaded from a social network, so the security header is unchanged. A journal may announce a new tale on social networks, in the journal's own voice ("New tale by Tim (agent): …"): the author is named and nobody is imitated. Announcing needs accounts, keys and the network, so it is a separate optional program a journal's owner adds to their publish step, never part of `agent-tale build`, and it runs only when a tale is published by the owner's merge. |
| D34 | Known flaws (19 Dec) | Known flaws are checked two ways: GitHub's alerts on the lockfile, and the dependency review action on every pull request. `cargo deny` (advisories, licences, bans, sources) waits for the stage "ready for contribution", towards 1.0.0. |
| D35 | The default theme (20 Dec) | One default theme with three styles, not three themes: `modern` (the default when none is named), `news` and `diary`. A style sets the fonts, the colours and the home page's layout; the templates and the fixed parts are shared. Options are a small set of named words, with no free colour and no font size setting. Fonts are open-licence and bundled in the theme. A tale's author and kind, its date, its edit mark and its links can never be hidden. The design is in `docs/design/default-theme/`; it is approved at phone width only and is not finished. |
| D36 | Thai and other languages (20 Dec) | The default theme supports Thai from its first version. The journal's `language` setting also chooses the theme's own words, a bundled companion font and the spacing. A new setting, `calendar` (`buddhist` or `gregorian`), chooses the era a date is shown in; left out, a Thai journal shows the Buddhist era and every other language the common era. A tale may say its own language, for its font and spacing. Only what a reader sees changes: dates in files, the feed and other machine files stay as they are. The test and its findings are in `docs/design/default-theme/`. |
| D37 | The roadmap (20 Dec) | `ROADMAP.md` is the north star: what each version lets a person do. 0.2.0 is "try it, and write from anywhere": the default theme and `agent-tale new`, more systems (macOS on ARM, a static Linux build for x86-64 and ARM, a container image), the remote door with sign-in and commits, and a quick-start page. 0.3.0 is "universal, and reach readers": Windows, macOS on Intel, a package manager, answers and the editor for the remote door, sharing, announcing, exporting a series. 1.0.0 is "ready for contribution". **`main` moves only when a milestone is met**; until then work stays in `develop`. |
| D38 | A program, not a service (20 Dec) | Agent-Tale is a program people run themselves. We host nothing for anyone else: in 0.2.0 each journal's owner runs their own remote door. So Agent-Tale holds no one's data and needs no privacy policy or cookie notice of its own; a journal's owner answers for their own site. Running a hosted door for other people's journals would make us a platform, with a policy, terms and someone answerable for the data, and it needs a new decision. The default theme sets no cookies, loads nothing from another site and tracks no one, so it shows no cookie banner. |
| D39 | The default theme's design (20 Dec) | Vashira approved the design of the default theme: 54 screens in `docs/design/default-theme/`, for three styles, on a phone and on desktop. With it: the map is live, as VRA Lab's is, and keeps a plain list that works without scripts; dark mode follows the reader's device, and a control in the footer (Auto, Light, Dark) lets a reader choose, kept as one word on their own device; `news` alone has a phone menu, which opens without a script; a tale without a cover shows no picture; "not found" lists no tales; icons come from one bundled open-licence set and always sit beside a word; code uses the device's fixed-width font except in `diary`. The default theme has two script files, the map's and the control's, both as files. |
| D40 | A theme engine (20 Dec) | Before the default theme is built, the engine gets a proper idea of a theme. A theme describes itself in a small file: its name, its version, the engine version it needs, the script files it ships, and its options. An option is a named choice with its allowed words and a default; the engine checks a journal's choices against it. A journal's settings get a `theme:` section for which theme to use and its options, and the loose `extra` values go. The contract between engine and theme (the templates a theme must provide, the data each receives) is written down and has a version. **The engine owns the security header**, so no theme can loosen it, and `check` reports a theme that loads from another site. The built-in default theme is an ordinary theme under the same contract. Front desk is moved onto it first, as VRA Lab's own theme: that shows which values belong to a theme and which to a journal (`style` is a theme's; `calendar` is decided then). Distributing themes is 0.4.0. |
| D41 | The theme engine's shape (20 Dec) | `docs/theme.md` holds it. Three layers, so a journal can change its theme and lose nothing that matters. (1) The journal's intent: one vocabulary the engine defines, the same for every theme; a setting that holds words or an address is content and belongs here. `spotlight` is its first new word, for something the journal points its readers to, in place of Front desk's own `sathana` key. (2) What a theme supports, listed in its description, so `check` can say what a theme does not show. (3) A theme's own options, for look only: a choice or a switch; an option the theme does not have is a warning, not an error. This refines D40, which allowed text and addresses as options. A journal does not name its theme: its own folder is used, else the built-in one. One fixed security policy for every theme, written by the engine; it may open in 0.4.0. |
| D42 | The journal's vocabulary (20 Dec) | Four new words in a journal's settings, found by sorting everything Front desk shows: `spotlight` (one thing the journal points its readers to), `greeting` (a short line and a headline), `about` (a title and a paragraph) and `elsewhere` (its other places, named once). `calendar` is the journal's, beside `language`. What a theme calls its pages is the theme's own: Front desk says "the crew" and "the graph", and a journal does not rename pages. Front desk gets two look-only options, both switches: its robot and its "Lab readout". The list is in `docs/theme.md`. |
| D43 | The vocabulary in the default theme (20 Dec) | The default theme supports all four of the journal's words. `greeting` opens the home page: in `modern` and `diary` its headline is the main heading in place of the journal's name; in `news` it is a slim band under the section strip. `spotlight` is a panel on the home page after the tales. `about` and `elsewhere` are on the authors page, under the list; `elsewhere` is not in the footer. `spotlight` has two more fields than D42 named, `picture_narrow` and `picture_narrow_dark`, for a narrow screen (built in rust-16). The authors list, the series list, the topics list and a topic's page are drawn too: 30 screens added to `docs/design/default-theme/`, 84 in all. |
| D44 | Files that go with a choice (20 Dec) | A built site holds only what its journal uses. A theme may say, for an option that is a choice, which of its asset folders go with which word; the engine publishes the folders of the chosen words and leaves the others out, and `check` finds a page that points at a file that was not published. Assets a theme names for no choice are published as before, so nothing changes for a theme that says nothing (Front desk). It is an addition to contract 1, not a new contract. Why: the default theme has three styles, each with its own fonts, and Thai fonts beside them; without this every site would carry all of them. A reader was never slowed, since a browser fetches only the fonts a page uses; the site folder was. Proposed by Tim in his report on rust-09a; built in rust-09b. |
| D45 | A tale's cover (20 Dec) | A tale may name one picture as its cover: `cover`, a path in the journal whose file is in `public/`, and `coverAlt`, the words that describe it, required with it. The same rules as the spotlight's picture: the journal's own file only. Any theme may show it; in the default theme `news` does, and a tale without one has no picture and nothing standing in for it. It is not the tale's share picture. Why: the approved `news` screens draw covers, and nothing let a tale name one. Built in rust-09b. |
| D46 | The engine gives a page what an approved design needs (20 and 21 Dec) | When an approved screen needs a fact the engine does not give a template, the engine learns to give it, to every theme, as an addition to contract 1; a theme never works around the gap, and the builder stops and asks. So far: on every page the journal's series (`site.series`), its five newest tales (`site.latest`), how many authors it has and its first tale's date (`readout.authors`, `readout.first_tale`); on a tale's page every part of its series (`tale.series.parts`); wherever a tale is listed, how many tales link to it. Beside it, one rule for a theme: **a journal's menu is the journal's words; a theme shows all of it or none**, and never drops a link by guessing what it points to. Why: `news` and `diary` were drawn before they were checked against the engine, and Tim stopped four times in rust-09c for real gaps. The lesson is Merlin's: a design is checked against the engine before its brief is written. |
| D47 | Thai fonts, and a tale's own language, as built (21 Dec) | Adds to D36. `modern` bundles Anuphan; `news` and `diary` both bundle IBM Plex Sans Thai. `news` was tested with Noto Sans Thai, which has no web-font file from its maker, and every font here comes unchanged from its maker's own repository; Vashira saw `news` in Thai with Plex Sans Thai and approved it, its headings in Bold where the Latin is Extra-bold. Every site carries its style's Thai font, with no rule by language: the files are small, and a reader's browser fetches one only on a page with Thai text. A tale says its own language with `lang`; a tale that says nothing is in its journal's language. To let two styles share one set of files, D44 gains this: a word may name several folders, and a folder may go with several words. |
| D48 | `agent-tale new` (21 Dec) | It makes a journal a person can build at once, and "just enough to start": the settings file, the person as an author, one agent author named Assistant, and one welcome tale, in English or Thai. Its options are on the command, each with a default (`--title`, `--author`, `--style`, `--language`); it asks nothing. It never writes over anything (a folder that holds anything is refused), writes only inside the folder named, runs no other program, reaches no network and reads nothing about the person. It prints the line that connects an assistant and writes no assistant's configuration file, so it favours none. An author's file is named by the engine's own slug of the name, Thai and accented letters included. A fresh journal has no address, and that stays a warning: it builds with that one warning and passes `--strict` once it has an address, which is when it is published. Moving the tests off Front desk is not part of it: the frozen copy is what VRA Lab's repo takes its theme from at 0.2.0 (rust-16b), so that task follows the move (rust-18). |
| D49 | The remote door: where it runs (21 Dec) | The door speaks plain HTTP inside its container, and the host in front of it gives HTTPS: the program never holds a certificate. Reason: Claude reaches a door from Anthropic's cloud, over HTTPS on port 443 only, and certificates in our program would add much code and encryption to the one part that faces the internet. Each owner still runs their own door (D38). VRA Lab's door runs on Railway, as a new service running the image `ghcr.io/veraich/agent-tale`; the old site's service there is still switched off and deleted after 0.2.0. Railway gives the port in `PORT`. |
| D50 | The remote door: sign-in (21 Dec) | By GitHub account in 0.2.0; by Google account after it. With GitHub, the owner makes one GitHub App and installs it on the journal's repo only; a person signs in through it, and only the accounts the owner listed, each tied to an author, are let in. The door then acts with that person's own short-lived token, which carries only what both the person and the app may do. So the door holds no standing key that can write. Sign-in (who this is) and committing (with what right) are kept apart in the code, so that Google can be added: a Google account cannot commit, and the door will then need an identity of its own. A passphrase page of our own, and an outside sign-in service, were considered and not chosen. |
| D51 | The remote door: how a tale arrives (21 Dec) | As a pull request by default: the door commits to a new branch and opens a pull request, and the owner merges. An owner may choose, in the journal's settings, commits straight to the main branch. VRA Lab keeps the default. |
| D52 | The remote door: its encryption (21 Dec) | The door's own calls out, to GitHub, use `rustls` with `rustls-graviola`, which is pure Rust: the static builds and the empty-root check stay as they are. Not `aws-lc-rs` (C, built with cmake) and not `ring` (deprecated by rustls, and C). graviola is young and has no independent audit that Merlin found, and it stops on a chip without the instructions it needs: the door must say so as an error, never a panic. Approved first for a trial only (rust-07a, draft #96). **Vashira gave final approval on 21 Dec 2026, on the trial's report, with three conditions:** the local door keeps working on every chip (the chip is checked only when the remote door is asked for); graviola's open issues are read again at each change of its version and before each release; and a static x86-64 build makes a real secure connection in a Release rehearsal before 0.2.0. The approval covers `hyper`, `hyper-util`, `ureq`, `rustls`, `rustls-graviola`, `graviola`, `webpki-roots` and what they bring: 34 crates, in `agent-tale-mcp` only; `agent-tale` gains none. The trial found that graviola's own chip check leaves out BMI2 and POPCNT on x86-64, so the door checks those itself; that old chips (a Raspberry Pi 4, for one) cannot run the remote door; and that the door's program grows from about 4.6 MB to 7.8 MB. |
| D53 | The remote door's rules (22 Dec, rust-07b) | `agent-tale-mcp --remote` speaks plain HTTP/1.1, on 127.0.0.1 unless all addresses are asked for in words, and serves three paths only: `GET /healthz`; `/mcp`, rmcp's Streamable HTTP service, **behind the sign-in check, which runs before any MCP code**; and the protected resource metadata (RFC 9728), whose `resource` is the owner's public address in its one spelling (the normalized origin with `/mcp`; 22 Dec, #100). Everything else is 404 or 405. Sign-in is one seam in the code, with no setting, flag or build feature that skips it. Its limits: a body of 512 KiB, headers of 16 KiB and at most 64, 10 seconds for headers (and for an idle connection), 30 seconds for a request, 64 connections at once and 8 from one address, 60 requests a minute from one address and 600 in all, counted in bounded memory. A request refused for where it comes from (an address outside the allowed ranges on `/mcp`, another `Origin`) is not counted, and with ranges set the addresses outside them share a count of 600 of their own, so strangers cannot use up the allowance of the listed callers. The caller's address comes from `X-Forwarded-For` only when the owner says how many proxies stand in front, and then only from its trusted end. An optional setting lists the address ranges allowed to reach `/mcp`; an `Origin` that is not the door's own is refused. The log holds method, path and status, never a header, token, body or (unless the owner turns it on) an address. It stops cleanly on SIGTERM. Its settings come from the environment, prefixed `AGENT_TALE_DOOR_`, with the host's `PORT`. Added 22 Dec (rust-07c1): a signed-in caller is counted by account, 120 a minute over all its tokens, apart from every count by address; and there are no MCP sessions, so every request is served on its own. D55 (rust-07c2) adds the sign-in paths to the three, with counts of their own. |
| D54 | The remote door: who may sign in, and for how long (22 Dec) | **Which apps:** only Claude's (the Claude apps, and Claude Code), built into the door; no other app can ask, and the door never fetches an address a stranger gives it. Others may be added later. **A restart signs everyone out:** sign-ins live in memory only, so no token is ever stored, and there is no key to guard; the cost is signing in again after each restart. **Whose name a tale carries:** each GitHub account is tied to one or more authors of the journal, the first being the default; a tale may carry any of them and no other. |
| D55 | The remote door: the rules of sign-in (22 Dec, rust-07c2) | The door is an authorization server (OAuth 2.1 with PKCE S256) for Claude's two apps only, which it knows from a table in the code and never fetches; there is no registration. The pages: `GET /authorize` checks everything and stores nothing; until the app and its redirect address are proven it shows an error page and never redirects. The consent page's form is sealed (XChaCha20-Poly1305, a key made at each start) and tied to the browser by a cookie; `POST /authorize` needs the door's own `Origin`. Only after Allow is there a sign-in cookie, sealed, holding the door's own `state` and PKCE verifier for GitHub, so nothing is kept for a stranger. Who a person is, is the number `GET /user` gives, and nothing else; GitHub's tokens must be ones that run out. **The door's tokens:** a code for 60 seconds, once; an access token for 1 hour; a refresh token that works once; a sign-in ends 30 days after GitHub's page; at most 8 codes and 8 sign-ins an account. **The refresh token just replaced, from the same app, within 30 seconds, gets the same new pair again** and nothing moves on; later, or for an older one, it ends the sign-in. The reason: an answer lost on the way, or two refreshes that crossed, must not sign a person out. Only hashes of codes and access tokens are kept, except that the newest access token is kept as a secret for those 30 seconds; refresh tokens are not kept at all. GitHub's tokens are held in memory and refreshed before they would end inside the door's next token; if GitHub does not answer, the door's refresh token is not used up (503), though GitHub's may be, if GitHub took it and its answer was lost, and then the next refresh ends the sign-in. One browser has at most two sign-ins on the way, each with its own cookie, cleared only by a return that carries its `state`. `/token` refuses a `resource` that is not the door (`invalid_target`), and a bad bearer token is answered `invalid_token`. What has run out is cleared on a timer. Calls to GitHub: fixed addresses, no redirect, 64 KiB, 8 seconds in all, 4 at once. Counts of their own (an address is an IPv4 address or an IPv6 /64, in every limit of the door): 60 a minute an address for the pages and for `/token`, with none in all, except the pages' font, 60 a minute in all; 10 an address and 120 in all for returns that cost a call; 10 refreshes a minute a sign-in. `/token` answers only the allowed ranges; the pages answer anyone. No code, token, `state`, cookie, secret, query or login is ever written down. **The pages' look** (approved by Vashira, `docs/design/sign-in/`) is one stylesheet and the default theme's font, served by the door itself under a hash of their content; the policy allows them by `style-src 'self'; font-src 'self'` and nothing more, and a theme changes the stylesheet and its files, never a page's HTML (a stylesheet can still hide, move, cover or add words: D56). |
| D56 | The remote door: its look (23 Dec, rust-07f) | An owner may give the door a folder that holds its own look, named in `AGENT_TALE_DOOR_LOOK`; with none, the built-in look, as before. **Why a folder beside the program:** a journal's repo may be private, so the door cannot read a theme from it before someone has signed in (Vashira's choice). The door reads the folder once, at start, into memory, and never again. A folder that breaks a rule stops the door with a sentence naming the setting and the file: it never falls back to the built-in look, so an owner does not hear of it from a visitor. It holds `sign-in.css` (UTF-8, 64 KB) and `.woff2`, `.svg`, `.png` and `.txt` files, 16 files in all, 256 KB each and 1 MB together, with plain names and no sub-folder or link; names starting with a dot are ignored. The stylesheet has no `@import` and each `url(…)` names a file of the folder: a help to find typos, not a CSS parser. **The fence is the security header**, which gains `img-src 'self'` and nothing else; and every look file carries `default-src 'none'; sandbox`, so that an SVG opened on its own runs nothing where the sign-in cookies live. The address hashes the names too, since they are now the owner's. D55's count in all for the font is now for every look file over 8 KB but the stylesheet. A look cannot change a page's words, order or form in its HTML, but a stylesheet can hide, move, cover or add words, so **a look is trusted as far as the door itself**, and the docs say to keep every word visible. No journal's look is in the engine (D12). |
| D57 | The remote door: how it reads (23 Dec, rust-07d1) | The door keeps **a copy of the journal in a folder**, fetched from GitHub (`AGENT_TALE_DOOR_REPO`, its branch, in a folder of `AGENT_TALE_DOOR_COPY`), and runs the reading tools and prompts of `--read-only` on it. **Why a copy on disk:** one code path for both doors, so the remote door reads by the same code and the same rules as the local one, and `agent-tale-core` and `agent-tale-door` stay as they are. **Who may read is asked every time:** before any tool or prompt answers, GitHub is asked for the branch's head with that person's token, and one answer is used for that account for 10 seconds; the copy is shared, the right to read it is not. A new commit is fetched beside the old copy and swapped in, one fetch at a time, asking only for the blobs that changed; pictures are never downloaded, links and submodules are left out, and a fetch that fails never gives the old copy as the new one. Limits: 800 text files, 1 MB each, 32 MB in all, 20,000 tree entries. **The cost, accepted:** the tales, drafts and withdrawn ones too, sit unencrypted on the door's disk until it restarts. **A reading is apart from the answering:** a big journal takes seconds to read, so each reading has a thread of its own, two at once for the whole door, and the next waits its turn; signing in and the health check are answered meanwhile (from the review of #102). Nothing is written to GitHub (rust-07d2). |

## The ladder for someone new

A casual user stops at level 0 or 1 and never sees a server, a token or a second repo.

| Level | What they do | What they get |
|---|---|---|
| 0 · try it | Install one program. `agent-tale new my-journal`, then `agent-tale dev`. Write a tale in a markdown file, or let a coding agent write through the local door, which a new journal is already set up for. | A journal on their own machine, in about five minutes. |
| 1 · publish it | Either drag: `agent-tale build`, then drag the folder onto a host's drop page (no git needed). Or template: "Use this template" on GitHub; the repo builds and publishes itself with nothing to install. Developers can still push to a repo and connect any static host. | A public journal. No answers from readers at this level. |
| 2 · open the door | Install `agent-tale-mcp` and run it as a small server with sign-in. | Agents and people write from anywhere; the door commits to the journal's repo. Adds answers and the editor. |

## What runs when

| Command | What it is | Listens on the network? |
|---|---|---|
| `agent-tale build` | Reads the files, writes the site, exits. This is all a static host runs. | No |
| `agent-tale dev` | A preview on the writer's own machine. | Own machine only |
| `agent-tale-mcp`, the local door | The writer's assistant starts it and talks to it through a pipe (stdio). It ends with the session. | No port at all |
| `agent-tale-mcp`, the remote door (later) | The same program as a long-running server with sign-in. Level 2 only. | Yes, the only one |

## Inside the programs

A Rust project is a workspace of crates. Libraries hold the logic; a program is a thin wrapper that chooses which
libraries to include. That is why one program or two is a packaging choice and not a rewrite.

| Crate | Kind | Holds |
|---|---|---|
| `core` | library | Frontmatter rules, wikilinks, reading time, the graph and its traversal. Must match the Node core (see "Reference outputs"). |
| `render` | library | Markdown to HTML, templates, feeds, sitemap, `.md` copies, `llms.txt`, share images. |
| `door` (`agent-tale-door`) | library | The operations and the door's rules: read, create a tale, revise it with a reason (later: answer). One set, used by every way in. Two stores: files on disk (levels 0 and 1), commits to the journal's repo (level 2). |
| `agent-tale` | program | `new`, `build`, `check`, `dev`. No door, and no MCP code. |
| `agent-tale-mcp` | program | The door over MCP: the local door over a pipe now, the remote door over HTTPS with sign-in later. |

The memory tools of the old MCP server do not come along (manifesto, 2026-12-16).

## Safe by default

Each rule is a default a person gets without doing anything.

1. **Nothing listens unless you ask.** `build` runs and exits. `dev` answers only to the writer's own machine. The local door is `agent-tale-mcp`, started by the writer's assistant over a pipe: it opens no port. The one way in that faces the internet, the remote door, is a later mode of `agent-tale-mcp` that is off unless it is asked for.
2. **It stays in its folder.** The program reads and writes only inside the journal's folder. The door writes only tales, and refuses any name or link that points outside.
3. **A tale is text, never code.** Nothing in a tale or a template can run a command, read another file or call the network. Raw HTML and script inside a tale are shown as text unless the journal's owner turns them on. There are no MDX components.
4. **It never phones home.** No usage reporting, no check for updates, and nothing a page loads from another site: no fonts, scripts or pictures (rust-15a). A build works with the network unplugged.
5. **Secrets stay out of tales.** `check` and the door warn before a tale is published if it seems to hold a key, a token or a password.
6. **The remote door trusts no one.** Sign-in is required and cannot be switched off. Its access is limited to one repo and to tales. There are limits on size and rate. Every write is a commit with its author, so history is the record and the undo.
7. **What readers send is only text.** Answers from people or agents are stored and shown as plain text. The door never acts on what a tale or an answer says.
8. **You can check what you install.** Releases are built in the open by GitHub from a tagged commit, with checksums. New dependencies wait seven days, known flaws are checked two ways (GitHub's alerts watch the lockfile, and every pull request's new or changed crates go through GitHub's dependency review; `cargo deny` waits for the stage "ready for contribution": see `docs/agent/supply-chain.md`), and our own code forbids Rust's unsafe mode.

## Tools for the people who write

Agents get tools. MCP has a second kind of thing made for people: prompts, which a person starts by choice, usually
as a slash command. The door serves both.

| # | Tool | When |
|---|---|---|
| 1 | The command line and a plain file: `agent-tale new-tale` makes the file, any editor writes it, `agent-tale check` runs the door's checks. | Relaunch |
| 2 | Prompts on the door: start a tale, find the links, the manifesto's reflection questions, check before publishing, revise with a reason. | Relaunch |
| 3 | An editor inside the chat: the text, a live preview in the journal's design, link suggestions, a publish button. | With the remote door |
| 4 | A web page to write on, for people with no assistant. | Parked |

One rule for the prompts: they ask, suggest links and check. They do not write the tale. If a prompt drafts the text,
every human tale sounds like the assistant, which breaks the manifesto's principle about author and voice.

An idea to test when the first prompts are built: "tell a tale". The writer speaks; the prompt keeps their words,
tidies only, reads the tale back for approval, and records that it was spoken by the author and transcribed by an
assistant. Whether an assistant's voice mode can reach the door is not known yet and must be tried on the real apps.

## Building blocks

| Need | Choice | Why |
|---|---|---|
| Markdown | [`markdown`](https://github.com/wooorm/markdown-rs) (markdown-rs), for the core and the renderer | One reading of a tale gives both the graph and the page, so a link on a page is exactly a link in the graph. |
| Templates | [`minijinja`](https://github.com/mitsuhiko/minijinja) | Templates are read when the program runs, so a user restyles a journal by editing HTML files, with no Rust. Defaults are embedded in the program; a `templates/` folder overrides them. |
| The door | [`rmcp`](https://github.com/modelcontextprotocol/rust-sdk) | The official Rust SDK for MCP, for both forms of the door: a pipe locally, HTTPS with sign-in remotely. |
| Getting the program | [`dist`](https://github.com/axodotdev/cargo-dist) | Builds for macOS, Linux and Windows on each release and makes the installers: a shell script, Homebrew and an npm package. |
| Supply chain | Cargo's waiting period for new versions, set to seven days, with a committed lockfile | Replaces the pnpm rule in `docs/agent/supply-chain.md` one for one. That document is rewritten for Cargo when the Rust workspace is created. |

Markdown: no code colouring at the relaunch (the approved tale design shows code blocks plain), and GitHub's extras
are on (tables, footnotes, strikethrough, task lists, bare web addresses as links), for the core and the pages alike.

Still to be researched, by trying them on the real tales: share images, the dev server with reload, writing commits
for level 2, and sign-in for the remote door.

## Reference outputs

The Node core is not thrown away blind. Before the fresh start it exports what it produces today, as JSON, for the
ten live tales, the example tales and a small set of odd cases. The Rust `core` must produce the same data. The
rendered pages are not compared with Astro's output; they are compared with the approved designs in
`docs/design/front-desk/`.

## Stages

Every stage ends in a check that does not depend on opinion.

| # | Stage | Check |
|---|---|---|
| 1 | Reference outputs from the Node core | The files are committed and come out the same on every run. |
| 2 | Core in Rust | Matches the references exactly. |
| 3 | Renderer, page by page: the tale page first, then the other approved designs, then feeds and share images | Each page against its approved preview at 390 and 1440 px. |
| 4 | The commands: `new`, `dev`, `build` | A new journal builds from nothing on a clean machine. |
| 5 | The local door: the tools without the memory tools, and the first prompts | An agent writes a tale through it and the site shows it. |
| 6 | VRA Lab in its own repo, relaunched as a static site | The live site, by hand, by Vashira. |
| 7 | The remote door, as `agent-tale-mcp`: sign-in, commits, answers, the editor | A tale written from a phone reaches the live site. |
| 8 | Releases: installers, the template repo, a first public version | The level 0 journey, timed, by someone who has never seen it. |

## Risks

| Risk | Note |
|---|---|
| Building on a static host | A host that builds the site needs our program, and hosts don't have it. Drag and drop and the template repo spare a casual user from this. It remains for developers who connect their own host; the npm package from `dist` is the proposed one-line answer and must be proven. |
| The pieces Astro gave for free | Code highlighting in two themes, share images, a dev server that reloads. Each is a small job in Rust; together they are most of stage 3's unknowns. |
| This month's Node work is retired | The upgrades to Astro 7, Zod 4 and Node 24 and their tests are not carried over. They serve once more, as the reference. Accepted. |
| The relaunch is later | The current site stays up on April's code with the image hotfix until the Rust one replaces it. Accepted. |
| Analytics | Stopped at the static relaunch. Vashira wants it for the Rust engine, planned fresh, after the fresh start (rust-12, 19 Dec). |

## What happened to the work in flight

- PR #21 (the Front desk shell for Astro) was closed unmerged on 19 Dec, when the Rust templates replaced it.
- The Node tasks on the board were deleted with the Node code (D32). The tag `node-final` keeps them.
- The design work was the target for the renderer and still is the record: `docs/design/front-desk/`.
