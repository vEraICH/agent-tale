# Making a release

A release holds the two programs, `agent-tale` and `agent-tale-mcp`, built by GitHub for Linux on x86-64. It also holds a checksum file and GitHub's signed record of where they were built. A journal's repo downloads the program from a release instead of compiling it (D29, D31).

Releases are made by hand only, from `main`, by `.github/workflows/release.yml`. That workflow runs on nothing else: it is the one exception to "pull requests only".

## Make one

1. **Merge `develop` into `main`**, with a pull request, as usual. The release is built from `main` as it is when you start it.
2. **Start the workflow.** On GitHub: Actions → Release → Run workflow. Leave the branch on `main`, type the version (such as `0.1.0`), and press Run workflow.
3. **Wait for it to finish**, a few minutes. It first refuses, and builds nothing, when:
   - it was started from another branch;
   - the version is not three numbers with dots;
   - the version is not the one in the crates' `Cargo.toml`;
   - the version has a tag or a release already, drafts included.

   Then it runs every test, builds the two programs, packs them and makes a **draft** release.
4. **Read the draft.** Releases → the draft named "Agent-Tale 0.1.0". It should hold two files, `agent-tale-0.1.0-x86_64-unknown-linux-gnu.tar.gz` and `SHA256SUMS`. Its notes name the commit it was built from, and that should be the commit on `main` you meant.
5. **Publish it.** Edit → Publish release. Only then does the tag `v0.1.0` appear, on that commit.

If the draft is wrong, delete it. A draft has made no tag, so you can fix what is wrong and run the workflow again with the same version.

## Check a download

Put the archive and `SHA256SUMS` in one folder, and in that folder:

```sh
sha256sum -c SHA256SUMS            # on macOS: shasum -a 256 -c SHA256SUMS
gh attestation verify agent-tale-0.1.0-x86_64-unknown-linux-gnu.tar.gz --repo vEraICH/agent-tale
```

The first says the file is the one the release lists. The second says GitHub built it, from this repo, with the release workflow. The `README` inside the archive names the commit.

## Raise the version for the next one

1. In each crate's `Cargo.toml` (`crates/*/Cargo.toml`), change `version = "0.1.0"` to the new version. Keep all five the same.
2. Run `cargo build` once, so `Cargo.lock` records the new version.
3. Open a pull request into `develop` with those two changes. After it is merged, and `develop` into `main`, make the release as above.

Use the next patch (`0.1.1`) for fixes only, the next minor (`0.2.0`) for anything new, and `1.0.0` when the first public version is decided (rust-08).

## Try it without GitHub

The workflow's checks and its packing are two scripts, so they can be run on your own machine:

```sh
VERSION=0.1.0 GITHUB_REF=refs/heads/main tools/release/check.sh https://github.com/vEraICH/agent-tale
cargo build --release --locked -p agent-tale -p agent-tale-mcp
tools/release/pack.sh 0.1.0 target/release            # writes dist/
```

On a Mac the archive is named for macOS (`aarch64-apple-darwin`). Only the workflow makes the Linux one.
