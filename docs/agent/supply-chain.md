# Supply-chain rule

Written by Merlin. First version 2026-12-16 for pnpm; rewritten for Cargo on 2026-12-19, when the Node code was
removed (fresh-02). It applies to everyone who adds or changes a dependency in this repo: Vashira, Tim, Mao, Merlin,
and CI.

Agent-Tale is a public repo that builds programs other people run. The risk is a compromised version of a crate or of
a GitHub Action: it runs code on our machines when we build, or ships inside a release. These rules make that hard,
and keep it visible when it is attempted.

## The rules

1. **Wait 7 days.** No version of a crate younger than 7 days is picked. Most compromised releases are caught and
   pulled within days. "Update to latest" means the newest version that is at least 7 days old.
2. **The lockfile is the truth.** `Cargo.lock` is committed. Every build, test and release uses `--locked`, so
   nothing is built with a version nobody reviewed.
3. **A lockfile change is a code change.** It goes through a pull request, and the description says which crates
   moved and why.
4. **Adding a dependency is a decision.** Ask first; Vashira approves. Say what it is for, who maintains it, how many
   crates it brings with it, and what the alternative is. Prefer the standard library, or a crate already in the
   tree. The approved list is in `docs/architecture-to-be.md` ("Building blocks") and in each crate's `Cargo.toml`.
5. **Know what runs at build time.** Cargo runs a dependency's build script and its procedural macros with our
   permissions, and it cannot be told not to. So a new dependency's report names every crate in it that has a build
   script or is a procedural macro.
6. **No drive-by execution.** Don't run `cargo install`, `cargo binstall`, `curl | sh` or any tool that is not
   already part of this repo, unless Vashira asked for it. Don't run `rustup` inside the repo.
7. **The registry only.** Dependencies come from crates.io: no git or path sources outside this workspace.
8. **CI is pinned.** Every GitHub Action is pinned to a full commit SHA, at a version at least 7 days old when
   pinned, from `actions/` only. The pull-request workflow gets no secrets.
9. **Features are chosen, not inherited.** Turn off a crate's default features when we don't need them, and say why
   in a comment. A feature that brings networking into a program that has none is a decision (rule 4).
10. **No unsafe code of our own.** The workspace forbids it (`unsafe_code = "forbid"`).

## How the rules are enforced

| Rule | By what |
|---|---|
| 1 | `.cargo/config.toml`: `global-min-publish-age = "7 days"` (stable since Rust 1.100). Cargo refuses a younger version when it resolves. A version already in `Cargo.lock` stays usable. |
| 2 | `--locked` in CI, in the release workflow and in every command in the docs. |
| 3, 4, 5 | Review. Merlin checks `Cargo.lock` in every pull request; a task that adds no dependency must leave it unchanged. |
| 8 | Review, and the header comment of each workflow. |
| 10 | The compiler. Clippy warnings are errors in CI. |

**The toolchain is pinned** in `rust-toolchain.toml`, and CI installs exactly that.

**Workflows:**

- `pull-request.yml`: two jobs, `check` (format, lint, test) and `dependencies` (see "Known flaws"), on pull
  requests only. Read-only token, no secrets, no cache.
- `release.yml`: by hand only, from `main` (D31). The job that compiles can only read; the job that can write a
  release compiles nothing. It publishes a checksum and GitHub's signed record of where the files were built.

**A journal that uses the engine** downloads a release and checks it against a SHA-256 pinned in its own repo, and
against GitHub's attestation, before running it. It does not compile the engine. VRA Lab does this.

**Known flaws** are checked two ways (D34):

- **What we already use:** GitHub's Dependabot alerts, on for this repo since December 2026, read `Cargo.lock` and
  warn when a crate in it gets a new advisory. They work outside CI.
- **What a pull request adds:** the `dependencies` job in `pull-request.yml` runs GitHub's dependency review action.
  It fails if the pull request adds or changes a crate with a known flaw of any severity. It installs nothing.
  The ruleset on `main` requires it. Proven on 19 Dec: a pull request adding `smallvec 0.6.13` (GHSA-43w2-9j62-hq99)
  failed this job while `check` passed (#58, closed unmerged).
- **Planned:** `cargo deny` (advisories, licences, banned crates, sources) for the stage "ready for contribution",
  towards 1.0.0 (`ready-01`). It has to be installed in CI, which is a decision under rule 6.

## Exceptions

- **An urgent security fix younger than 7 days.** Allowed for that exact version only, approved by Vashira, with the
  advisory linked in the pull request. Say how the waiting period was set aside, and put it back in the same pull
  request.
- **A git or path source.** Not allowed. If a fix exists only in a fork, stop and report.

## If something looks wrong

A build script that wasn't there before, a crate that suddenly wants the network, a lockfile change nobody asked
for, a new maintainer on a small crate, an action whose tag moved: **stop, don't build, and tell Vashira.**
Being wrong costs a few minutes. Being right matters a lot.
