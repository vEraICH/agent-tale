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
| 1 | The default theme: one theme, three styles (`modern`, `news`, `diary`), Thai from the first version, the `calendar` setting. `agent-tale new`. The tests move off Front desk | rust-09 | A new journal builds from nothing on a clean machine |
| 2 | More systems (the table below) | rust-08 | Each download verifies and runs |
| 3 | The remote door: sign-in, a tale arrives as a commit with its author, limits on size and rate | rust-07 | A tale written from a phone reaches VRA Lab |
| 4 | A quick-start page, then the release | rust-14 | Someone who is not us follows it without help |

The order is 1, 2, 3, 4. While part 1 is designed and built, parts 2 and 3 are researched, so their briefs are
ready when it is done.

**Agent-Tale stays a program, not a service** (D38). Each journal's owner runs their own remote door, and we host
nothing for anyone else.

Two questions about the remote door are open, and both come before its brief: **where it runs** (a container is
the leading answer) and **how people sign in** (the safety rules say sign-in cannot be switched off; they do not
yet say with what).

### 0.3.0: universal, and reach readers

- **Universal:** Windows, macOS on Intel, and installing through a package manager (rust-08).
- **The remote door, continued:** answers from readers (principle 4) and the editor (rust-07).
- **Sharing a tale:** a card for each tale and plain share links (rust-11).
- **Announcing new tales** in the journal's own voice, as a separate optional program (rust-13).
- **Exporting a series** as a folder of its tales (rust-10).

### Not placed yet

- Analytics for the Rust engine, planned fresh (rust-12).

### 1.0.0: ready for contribution

The first version other people are invited to build on. `cargo deny` in CI comes with it (ready-01). What else
"ready" means is not decided, and it is a long way off.

## Systems

| System | 0.1.0 | 0.2.0 | 0.3.0 |
|---|---|---|---|
| Linux, x86-64 | yes, needs a recent glibc | a static build that runs on any distribution | |
| Linux, ARM | | a static build | |
| macOS, ARM (every Mac since late 2020) | | yes | |
| macOS, Intel | | | yes |
| Windows | | | yes |
| A container image, x86-64 and ARM | | yes, mainly for the remote door | |

Three notes:

- **"Linux" did not mean every Linux in 0.1.0.** That build leans on the system's own C library (glibc), so it runs
  on recent mainstream systems and not on Alpine, which most small containers use. A static build (the musl target)
  carries its own and runs almost anywhere. It is easy only while the dependencies are pure Rust; the remote door's
  network code must be checked against it.
- **ARM is not optional.** A macOS release is an ARM release first, and a container on such a Mac, or on many cloud
  servers, is ARM Linux.
- **Two things to decide in part 2:** macOS warns about an unsigned program downloaded in a browser, and signing
  needs a paid Apple developer account (installing from a terminal avoids the warning); and a container image is a
  new place we publish to (GitHub's own registry keeps it inside the account that is already protected).

## How this page changes

Only with Vashira's decision, recorded in `docs/architecture-to-be.md`. When a version is released, it moves to
"Released" with its date, and `main` moves with it.
