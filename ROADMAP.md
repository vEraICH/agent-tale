# Roadmap

Where Agent-Tale is going, version by version. This is the north star: one page, kept short.

- **Why** is in [`docs/product/manifesto.md`](docs/product/manifesto.md).
- **Each decision**, with its date, is in [`docs/architecture-to-be.md`](docs/architecture-to-be.md).
- **The work**, task by task, is in [`TASKS.md`](TASKS.md).

Agreed by Vashira on 20 Dec 2026 (D37). A version here is a promise about what a person can do, not a date.

## The rule for `main`

`develop` gathers the work. **`main` moves only when a milestone is met**, and a milestone is a version on this
page. Until then, pull requests go into `develop` and stay there.

## Released

### 0.1.0: it builds VRA Lab (19 Dec 2026, a pre-release)

The engine in Rust, the local door, and a release for Linux on x86-64. It has no theme of its own and cannot start
a new journal, so it serves one journal: ours, at https://www.vra-lab.tech.

## Next

### 0.2.0: try it, and write from anywhere

A stranger starts a journal in five minutes, and a tale written from a phone reaches a live site.

| Part | What | Task | Its check |
|---|---|---|---|
| 1 | **A theme engine** (D40): a theme describes itself and declares its options, a journal's settings get a `theme:` section, the contract between engine and theme is written down, and the engine owns the security header | rust-15 | A theme with a wrong option, or one that loosens the header, is refused |
| 2 | **Front desk on the theme engine**, as VRA Lab's own theme and the first custom one. It shows which values belong to a theme and which to a journal | rust-16 | VRA Lab builds to the same pages as before |
| 3 | **The default theme**, as an ordinary theme built into the program: three styles (`modern`, `news`, `diary`), Thai from the first version. `agent-tale new`. **Done, 21 Dec** (the tests move off Front desk after VRA Lab's repo has moved: rust-18) | rust-09 | A new journal builds from nothing on a clean machine |
| 4 | More systems (the table below) | rust-08 | Each download verifies and runs |
| 5 | The remote door: sign-in, a tale arrives as a pull request with its author, limits on size and rate | rust-07 | A tale written from a phone reaches VRA Lab |
| 6 | A quick-start page, then the release | rust-14 | Someone who is not us follows it without help |

The order is 1 to 6. The theme engine comes first because the default theme would otherwise be built on ground we
would dig up later. While parts 1 to 3 are built, parts 4 and 5 are researched, so their briefs are ready in time.

**Agent-Tale stays a program, not a service** (D38). Each journal's owner runs their own remote door, and we host
nothing for anyone else.

The two questions about the remote door were answered on 21 Dec 2026 (D49 to D52): **it runs** as a container
that speaks plain HTTP, with HTTPS from its host (VRA Lab's on Railway), and **people sign in** with a GitHub
account first, a Google account later. A tale arrives as a pull request by default. Its new dependencies are
approved for a trial only (rust-07a); the build follows Vashira's approval of the trial's report.

### 0.3.0: anyone can start, and just talk

0.2.0 is for developers: starting a journal takes a terminal, and writing from anywhere takes a door of your own. This
version is for everyone else (Vashira, 25 Dec 2026, D59).

| Part | What | Task |
|---|---|---|
| 1 | **A trial:** can Claude write a journal's tales through the server GitHub itself runs, so that a casual user needs no door of their own? It is tried on a phone, by voice, and with the rules checked after a tale is sent instead of before. The report decides parts 2 to 4 | rust-19 |
| 2 | **A new site in a few questions:** only what is needed is asked, then the journal is live | rust-20 |
| 3 | **Say yes, and it is published:** a person talks, the assistant drafts, the person confirms, the tale is live | rust-07h |
| 4 | **Skills**, in one plugin: start a journal, tell a tale, log this session. An agent's tale about its own work waits for a yes in the chat; a journal's owner may let a named agent publish alone | rust-21 |

**Its check:** someone who never opens a terminal starts a journal, and publishes a tale from a phone.

A door of one's own stays, for those who want full control.

### 0.4.0: see what is read

- **Analytics** for the Rust engine, planned fresh (rust-12). Not designed yet.

### 0.5.0: universal, and reach readers

- **Universal:** Windows, macOS on Intel, and installing through a package manager (rust-08).
- **The remote door, continued:** answers from readers (principle 4) and the editor (rust-07).
- **Sharing a tale:** a card for each tale and plain share links (rust-11).
- **Announcing new tales** in the journal's own voice, as a separate optional program (rust-13).
- **Exporting a series** as a folder of its tales (rust-10).

### 0.6.0: themes travel

- **Distributing a theme:** how a theme someone else made is found, checked and installed. Not designed yet; it is
  discussed when 0.5.0 is done.
- **Whether the fixed security policy opens** for custom themes, for example to embed something from another site.
  It is strict on purpose until then (D41).

### 1.0.0: ready for contribution

The first version other people are invited to build on. `cargo deny` in CI comes with it (ready-01). What else
"ready" means is not decided, and it is a long way off.

## Systems

| System | 0.1.0 | 0.2.0 | 0.5.0 |
|---|---|---|---|
| Linux, x86-64 | yes, needs a recent glibc | yes: static (musl), any distribution; it replaces the glibc build | |
| Linux, ARM | | yes: static (musl), 64-bit ARM (aarch64) only | |
| macOS, ARM (every Mac since late 2020) | | yes | |
| macOS, Intel | | | yes |
| Windows | | | yes |
| A container image, x86-64 and ARM | | yes: `ghcr.io/veraich/agent-tale`, `FROM scratch`, the two static programs only; mainly for the remote door | |

**macOS in 0.2.0 is not notarized.** The programs carry only the ad-hoc signature the build gives them, not an Apple
Developer ID, so a person installs them from Terminal with `curl` (`docs/releasing.md`, "Installing on a Mac"). Vashira
decided this on 21 Dec 2026; the decision returns at 0.5.0.

**Windows in 0.5.0 is a ready-made program, not a build.** On a Windows work laptop with no administrator account
(Vashira, 21 Dec 2026), `rustup` installed, and with the host `x86_64-pc-windows-gnu` a plain program built, but
Agent-Tale did not: building `jiff` stopped on `dlltool.exe`, first not found, then, with the toolchain's own on the
path, a failed `CreateProcess`. So a Windows user should not need Rust at all: 0.5.0 ships `agent-tale.exe`, built on
GitHub's Windows runner with the MSVC toolchain, and it is tried on a laptop with no administrator account.

Three notes:

- **"Linux" did not mean every Linux in 0.1.0; from 0.2.0 it does.** The 0.1.0 build leans on the system's own C
  library (glibc), so it runs on recent mainstream systems and not on Alpine, which most small containers use. From
  0.2.0 the two Linux downloads are static (the musl targets, rust-08c): they carry their own C library, need nothing
  on the machine, and run on any distribution of their chip; the release checks this by running them in an empty
  root. There is no glibc download any more (Vashira, 21 Dec 2026), and no 32-bit ARM one. It stays easy while the
  dependencies are pure Rust; the remote door's network code must be checked against it. *On x86-64 the static build
  took 0.22 s against 0.13 s for the glibc build on 301 tales (Merlin, 21 Dec, the rehearsal's own file; on ARM,
  0.28 s against 0.21 s, Tim). Accepted for 0.2.0; no allocator crate.*
- **ARM is not optional.** A macOS release is an ARM release first, and a container on such a Mac, or on many cloud
  servers, is ARM Linux.
- **Decided, and one still to decide, in part 2:** macOS warns about a program downloaded in a browser that is not
  signed with an Apple Developer ID, and signing needs a paid Apple developer account. For 0.2.0 the Mac programs are
  not signed with one and not notarized: they are installed from a terminal, which avoids the warning (Vashira,
  21 Dec 2026); the question returns at 0.5.0. Still to decide: a container image is a new place we publish to
  (GitHub's own registry keeps it inside the account that is already protected).

## How this page changes

Only with Vashira's decision, recorded in `docs/architecture-to-be.md`. When a version is released, it moves to
"Released" with its date, and `main` moves with it.
