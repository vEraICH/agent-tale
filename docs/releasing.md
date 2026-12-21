# Making a release

A release holds the two programs, `agent-tale` and `agent-tale-mcp`, built by GitHub for three systems: Linux on x86-64, Linux on 64-bit ARM, and macOS on Apple silicon. Each system has an archive with both programs. The two Linux ones are **static** (built for musl): they need no C library on the machine, so they run on any Linux distribution of their chip, Alpine included. Beside the archives are one checksum file listing all three, and GitHub's signed record of where they were built. A journal's repo downloads the program from a release instead of compiling it (D29, D31).

Releases are made by hand only, by `.github/workflows/release.yml`, from `main`. That workflow runs on nothing else: it is the one exception to "pull requests only". It can also run a **rehearsal**, which builds and tries everything and releases nothing.

**On release day, follow [release-checklist.md](release-checklist.md):** every step in order, with what "good" looks like, and the three that cannot be taken back.

## Make one

1. **Merge `develop` into `main`**, with a pull request, as usual. The release is built from `main` as it is when you start it.
2. **Start the workflow.** On GitHub: Actions → Release → Run workflow. Leave the branch on `main`, type the version (such as `0.2.0`), leave "Rehearsal" unticked, and press Run workflow.
3. **Wait for it to finish.** Both systems run every test, so it takes longer than the pull-request checks. It first refuses, and builds nothing, when:
   - it was started from another branch;
   - the version is not three numbers with dots;
   - the version is not the one in the crates' `Cargo.toml`;
   - the version has a tag or a release already, drafts included.

   Then, on three machines at once (Linux on x86-64, Linux on ARM, a Mac), it runs every test, builds the two programs, packs them, and tries the archive as a person would. On Linux the tests run on the static programs that ship. Trying unpacks the archive in a fresh folder, runs `agent-tale --version`, `agent-tale new try` and `agent-tale build try`, and starts `agent-tale-mcp try --as assistant` far enough to answer. On Linux it also checks that each program is static, and runs the same four steps again in an **empty root**: a folder holding only the two programs and an empty working folder, made the root with `chroot`, with no shell, no C library and no `/etc`. On the Mac it also checks both programs' signature (`codesign -v`) and that they are built for Apple silicon (`lipo -archs` says `arm64`), and prints the oldest macOS they run on (11.0). Only if all three pass does it make a **draft** release.
4. **Read the draft.** Releases → the draft named "Agent-Tale 0.2.0". It should hold four files:
   - `agent-tale-0.2.0-x86_64-unknown-linux-musl.tar.gz`
   - `agent-tale-0.2.0-aarch64-unknown-linux-musl.tar.gz`
   - `agent-tale-0.2.0-aarch64-apple-darwin.tar.gz`
   - `SHA256SUMS`, with one line for each archive: three lines.

   Its notes name the commit it was built from, and that should be the commit on `main` you meant.
5. **Publish it.** Edit → Publish release. Only then does the tag `v0.2.0` appear, on that commit.

If the draft is wrong, delete it. A draft has made no tag, so you can fix what is wrong and run the workflow again with the same version.

## Rehearse one

`main` moves only at a milestone, so a change to the release, such as a new system, would otherwise run for the first time in a real release. A rehearsal runs it first and releases nothing.

1. On GitHub: Actions → Release → Run workflow. Choose the branch **`develop`** (or `main`), type the version the crates have now, **tick "Rehearsal"**, and press Run workflow.
2. It does everything a release does, up to and including trying the archives on all three systems. Two checks are relaxed: it may run from `develop`, and the version may be tagged already. The version must still be the crates' own. The `publish` job is skipped (it shows as skipped in the run), so it makes no tag, no release and no attestation.
3. **Download what it made.** At the foot of the run's page, under Artifacts, `release` holds the three archives and `SHA256SUMS`; each system's build is there too, as `build-<target>`. GitHub keeps them for **one day**. A download comes as a zip, `release.zip`: unzip it, then check and try the Mac archive as below, in "Installing on a Mac", from the folder you unzipped instead of with `curl`. A file downloaded in a browser is quarantined, so the last paragraph there applies.

A rehearsal cannot write: only `publish` is given a token that can write, and the workflow skips that job in a rehearsal and on any branch but `main`. GitHub decides that before the job starts. The workflow's header says where this is done.

## Check a download

Put the archive you downloaded and `SHA256SUMS` in one folder, and in that folder:

```sh
# Linux on x86-64
sha256sum -c --ignore-missing SHA256SUMS
gh attestation verify agent-tale-0.2.0-x86_64-unknown-linux-musl.tar.gz --repo vEraICH/agent-tale

# Linux on ARM
sha256sum -c --ignore-missing SHA256SUMS
gh attestation verify agent-tale-0.2.0-aarch64-unknown-linux-musl.tar.gz --repo vEraICH/agent-tale

# macOS
shasum -a 256 -c --ignore-missing SHA256SUMS
gh attestation verify agent-tale-0.2.0-aarch64-apple-darwin.tar.gz --repo vEraICH/agent-tale
```

The first line says the file is the one the release lists: it must print `OK` for your archive. `--ignore-missing` passes over the other systems' archives, which you did not download. A file the list does not hold at all fails ("no file was verified"). The second line says GitHub built it, from this repo, with the release workflow. The `README` inside the archive names the commit.

## Installing on Linux

First, which chip: `uname -m` says `x86_64` or `aarch64`. Then paste this in a terminal, with the release's version in the first line and that word in the second. It downloads the archive and `SHA256SUMS` into a new folder in your home folder, checks the archive, unpacks it, and puts the two programs in `~/.local/bin`. It needs no administrator password (no `sudo`), and it runs nothing it downloads except, at the end, `agent-tale --version`.

```sh
v=0.2.0
chip=$(uname -m)
a=agent-tale-$v-$chip-unknown-linux-musl
u=https://github.com/vEraICH/agent-tale/releases/download/v$v
mkdir -p ~/agent-tale-$v && cd ~/agent-tale-$v &&
  curl -fsSL -O "$u/$a.tar.gz" -O "$u/SHA256SUMS" &&
  sha256sum -c --ignore-missing SHA256SUMS &&
  tar -xzf "$a.tar.gz" &&
  mkdir -p ~/.local/bin &&
  cp "$a/agent-tale" "$a/agent-tale-mcp" ~/.local/bin/ &&
  ~/.local/bin/agent-tale --version
```

Many distributions already have `~/.local/bin` on the path; if `agent-tale` is not found, add `export PATH="$HOME/.local/bin:$PATH"` to `~/.profile`. The programs are static, so the same archive runs on Debian, Ubuntu, Fedora, Alpine or an old release of any of them, on that chip. **32-bit ARM is not covered:** an old Raspberry Pi system says `armv7l` or `armv6l`, and there is no archive for it.

## Installing on a Mac

On a Mac with Apple silicon (every Mac since late 2020), with macOS 11 or later, open Terminal and paste this, with the release's version in the first line. It downloads the archive and `SHA256SUMS` into a new folder in your home folder, checks the archive, unpacks it, and puts the two programs in `~/.local/bin`, a folder of your own. It needs no administrator password, and it runs nothing it downloads except, at the end, `agent-tale --version`.

```sh
v=0.2.0
a=agent-tale-$v-aarch64-apple-darwin
u=https://github.com/vEraICH/agent-tale/releases/download/v$v
mkdir -p ~/agent-tale-$v && cd ~/agent-tale-$v &&
  curl -fsSL -O "$u/$a.tar.gz" -O "$u/SHA256SUMS" &&
  shasum -a 256 -c --ignore-missing SHA256SUMS &&
  tar -xzf "$a.tar.gz" &&
  mkdir -p ~/.local/bin &&
  cp "$a/agent-tale" "$a/agent-tale-mcp" ~/.local/bin/ &&
  ~/.local/bin/agent-tale --version
```

It ends by printing `agent-tale 0.2.0`. If any step fails, the steps after it do not run: a download that does not match `SHA256SUMS` is never unpacked. To type `agent-tale` without its folder, add the folder to your path once: `echo 'export PATH="$HOME/.local/bin:$PATH"' >> ~/.zprofile`, then open a new Terminal window. For the door, use the full path, `/Users/<you>/.local/bin/agent-tale-mcp` (see [door.md](door.md)).

**The programs are not signed with an Apple Developer ID in this version, and Apple has not notarized them.** Each carries only the signature the build itself gives every program for Apple silicon (an "ad hoc" signature), which says the file is whole but not who made it. Signing with a Developer ID needs a paid Apple account, and the decision is taken again for 0.3.0. The command above runs anyway because macOS checks a program's maker only for a file that arrived **quarantined**. Browsers and Mail mark what they download as quarantined; `curl` in Terminal does not. What vouches for the programs here is the checksum and GitHub's attestation (above), not Apple.

**If you downloaded the archive with a browser,** macOS refuses to run the programs the first time. Check the archive against `SHA256SUMS` first, as above. Then, for `agent-tale`:

1. Run it. macOS says: "“agent-tale” Not Opened. Apple could not verify “agent-tale” is free of malware that may harm your Mac or compromise your privacy." It offers **Move to Trash**, the blue, highlighted button, and **Done**. **Press Done.** The highlighted button deletes the program.
2. Open System Settings and search for "Privacy & Security". From the list, pick **Security settings**. It names `agent-tale` as blocked, with **Open Anyway**: press it.
3. Run it again. macOS asks: "Open “agent-tale”? Apple is not able to verify that it is free from malware … Don't open this unless you are certain it is from a trustworthy source." It offers **Move to Trash** (highlighted again), **Open Anyway** and **Done**. **Press Open Anyway**, then give your password or Touch ID.
4. It runs: `agent-tale --version` prints `agent-tale 0.2.0`.

Do the same once more for `agent-tale-mcp`. Or remove the quarantine yourself, for files you have checked: `xattr -d com.apple.quarantine ~/.local/bin/agent-tale ~/.local/bin/agent-tale-mcp`. The `curl` way avoids all of this.

## The image

A container image of the two programs, `ghcr.io/veraich/agent-tale`, for x86-64 and for 64-bit ARM. It holds the release's two static Linux programs and `LICENSE`, and nothing else: no shell, no C library. It runs as user 65532, not root. With no command it prints `agent-tale`'s help and stops; it opens no port. A journal is mounted at `/journal`. It is made by `.github/workflows/image.yml`, by hand, **after** the release is published, from that release's own files. That one file is on `main` ahead of 0.2.0, alone, by Vashira's decision of 21 Dec 2026, so that it can be rehearsed: GitHub offers Run workflow only for a workflow that is on the default branch. Since then `main`'s copy may differ from `develop`'s until 0.2.0 brings them together: the button comes from `main`, and the workflow that runs is the one on the branch you choose.

**Make it.**
1. Publish the release first (above). The image workflow refuses a release that is still a draft.
2. On GitHub: Actions → Image → Run workflow. Leave the branch on `main`, type the version (such as `0.2.0`), leave "Rehearsal" unticked and "run" empty, and press Run workflow.
3. It refuses a version the registry has already. It takes the two Linux archives and `SHA256SUMS` from the release, and checks them against `SHA256SUMS` and against GitHub's attestation before anything is unpacked. Then it builds one image per chip, each on its own chip's runner, `FROM scratch`, pulling nothing. It tries each one: help, `--version`, `new` and `build` in a mounted folder, and the door answering `initialize`, all with no network and a read-only root. Then it pushes them, joins them, and attests the joined image.
4. **The registry then holds four tags:** `0.2.0` and `latest`, which name the joined image, a person pulls either and gets their own chip's; and `0.2.0-amd64` and `0.2.0-arm64`, one per chip. `latest` moves only when this version is the highest published release, by its three numbers: pushing 0.2.1 after 0.3.0 leaves `latest` on 0.3.0, and the run's summary says so. Docker's command line can only join images that are in the registry under a tag of their own, so the two per-chip tags stay. If a run fails after pushing those, run it again: only `0.2.0` counts as pushed.
5. **The first push makes a private package. Vashira makes it public once, by hand**, in the package's settings on GitHub. Later pushes keep it public. The run's summary page says whether the package is public, asked as a stranger.

**`latest` moves whenever a higher version is pushed.** A journal that must not change when a new version comes names the version (`:0.2.0`), never `latest`.

**Rehearse it.** First rehearse the release (above) and note that run's id (the number in its address). Then Actions → Image → Run workflow, from `develop` (or `main`). Type the same version, tick "Rehearsal", and give the run's id in "run". It builds and tries both images from that rehearsal's `release` artifact, which lives one day. It checks only their checksums, as a rehearsal's files have no attestation, and pushes nothing: the `push` job is skipped. Each image is kept as an artifact for one day, `image-amd64` and `image-arm64`. To try one, unzip it and run `docker load --input image-arm64.tar`, then `docker run --rm agent-tale:0.2.0-arm64`.

**Every run ends by saying what comes next**, on its summary page: what was built, tried or pushed, and the one next step; if it stopped, in which job, with the reason in the run's annotations.

**Check the whole release, as a stranger.** `tools/release/verify-published.sh 0.2.0` asks GitHub and the registry without signing in, as anyone would. It checks:
- the release is published, and its tag is on `main`;
- the three archives and `SHA256SUMS` download and match;
- this machine's archive unpacks and says its version;
- the image answers at `0.2.0`, for both chips, and `latest` is the same image when it should be (and runs it, where Docker is);
- GitHub's attestations, when `gh` is signed in.

Each line says `ok`, `MISSING` (and what), or `not checked` (and why), and it exits 1 if anything is missing. If the image line says *denied*, the package is most likely still private, or the image was never pushed: without sign-in GHCR says the same for both.

**The same archive, the same image (rust-08f).** Before rust-08f, two rehearsals of the same archive gave two amd64 image ids on GitHub's runner (`f3c8c51b…` in run 50802409014, `92f0f370…` in run 50804060225), while two builds on a Mac gave one. The second image (the first run left no artifact: its job stopped before the upload) showed why. Its time, its history and its whole `COPY rootfs/ /` layer carried the commit's time. One entry did not: the `/journal` folder that `WORKDIR` made, in a layer of its own, carried the build's time (12:48:40Z against the commit's 11:51:51Z). The runner's Docker (28.0.4, its classic image store) does not set a folder `WORKDIR` makes to `SOURCE_DATE_EPOCH`; the newer BuildKit on the Mac (colima, v0.30) does.

Now `build.sh` makes `/journal` itself, in a second copied tree, `journal/`, at the archive's time, and the Dockerfile copies it in as the image's user's (`COPY --chown=65532:65532 journal/ /`). It is the same folder as before: owner 65532, group 65532, mode 755. With it already there, `WORKDIR /journal` has nothing to make; its layer is the empty one. Every entry in every layer is then at the archive's time, and `try.sh` checks that on every build. It reads the saved image's layers and refuses one whose entries are not all at the image's own time, naming the entry and both times. So this cannot come back unseen.

**The proof is two GitHub rehearsals** of the Image workflow on the same Release run, which gave one image id per chip: runs 50840509623 and 50840948621 (21 Dec 2026, on Release run 50794678052), both `8755785c…` for amd64 and `8672480f…` for arm64. A Mac cannot show it: its BuildKit already gave the same id twice before the fix, and it reuses a layer of files it has built before, even with `--no-cache`.

**Check it.** `gh attestation verify oci://ghcr.io/veraich/agent-tale:0.2.0 --repo vEraICH/agent-tale --signer-workflow vEraICH/agent-tale/.github/workflows/image.yml --source-ref refs/heads/main --deny-self-hosted-runners` says GitHub built and pushed it, from this repo, with the image workflow.

**Use it.** In a journal's folder:

```sh
# Its help.
docker run --rm ghcr.io/veraich/agent-tale:0.2.0
# Build the journal in this folder into _site/, as you, with no network.
docker run --rm --network none --user "$(id -u):$(id -g)" -v "$PWD:/journal" ghcr.io/veraich/agent-tale:0.2.0 agent-tale build /journal
# The door to it, for an assistant, which speaks to it through the pipe (-i).
docker run --rm -i --network none --user "$(id -u):$(id -g)" -v "$PWD:/journal" ghcr.io/veraich/agent-tale:0.2.0 agent-tale-mcp /journal --as assistant
```

`--user` makes the files the programs write yours. Without it, they are written as user 65532, and the folder must let that user write.

## Raise the version for the next one

1. In each crate's `Cargo.toml` (`crates/*/Cargo.toml`), change `version = "0.1.0"` to the new version. Keep all five the same.
2. Run `cargo build` once, so `Cargo.lock` records the new version.
3. Open a pull request into `develop` with those two changes. After it is merged, and `develop` into `main`, make the release as above.

Use the next patch (`0.1.1`) for fixes only, the next minor (`0.2.0`) for anything new, and `1.0.0` when the first public version is decided (rust-08).

## Try it without GitHub

The workflow's checks, its packing, its trying and its gathering are four scripts in `tools/release/`, so they can be run on your own machine, on a Mac or on Linux:

```sh
VERSION=0.1.0 GITHUB_REF=refs/heads/main tools/release/check.sh https://github.com/vEraICH/agent-tale
VERSION=0.1.0 GITHUB_REF=refs/heads/develop REHEARSAL=true tools/release/check.sh https://github.com/vEraICH/agent-tale
cargo build --release --locked -p agent-tale -p agent-tale-mcp
tools/release/pack.sh 0.1.0 target/release            # writes dist/, for this machine's system
tools/release/try.sh dist/agent-tale-0.1.0-aarch64-apple-darwin.tar.gz 0.1.0 aarch64-apple-darwin
```

`pack.sh` names the archive for the machine it runs on unless you give the target (`aarch64-apple-darwin` on a Mac), and `try.sh` runs an archive only on the system it is for. To make a Linux release archive, build for musl: `rustup target add --toolchain 1.100.1 x86_64-unknown-linux-musl`, for the toolchain `rust-toolchain.toml` names (the target is never listed there, so that nobody else downloads it), then `cargo build --release --locked --target x86_64-unknown-linux-musl -p agent-tale -p agent-tale-mcp` and `tools/release/pack.sh 0.1.0 target/x86_64-unknown-linux-musl/release x86_64-unknown-linux-musl`. `try.sh` then also runs the empty-root check, which needs root for `chroot`; without root or `sudo`, it says it skipped it. On each system the archive is the same bytes for the same programs and commit: with GNU tar on Linux, and with macOS's own tar (bsdtar) on a Mac. `gather.sh` puts several systems' archives under one `SHA256SUMS`, as the workflow does; `crates/agent-tale/tests/release.rs` tests all four.

The image's two scripts are in `tools/image/`. From a folder holding a Linux archive and `SHA256SUMS`, `tools/image/build.sh <folder> <version> <arm64|amd64> <tag> <out.tar>` builds the image, and `tools/image/try.sh <tag> <version> <arch>` tries it. The two must run on Docker's own chip. Docker on a Mac shares only some folders with its VM (colima: the home folder), so there set `IMAGE_TRY_TMP` to a folder under your home. `crates/agent-tale/tests/image.rs` tests both. A test that needs Docker says `SKIPPED` where there is none.
