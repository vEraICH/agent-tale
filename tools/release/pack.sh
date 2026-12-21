#!/usr/bin/env bash
# Pack a release of Agent-Tale (rust-08a, D31): the two programs, LICENSE and a README naming the
# commit, in one archive, and SHA256SUMS beside it, in the form `sha256sum -c` reads.
#
#   tools/release/pack.sh <version> <folder of built programs> [target] [out folder]
#
#   version   three numbers with dots, such as 0.1.0; each program must print it for --version
#   target    the platform's name in the archive's; the host's (from `rustc -vV`) if left out
#   out       where the archive and SHA256SUMS go; dist/ if left out
#
# The commit named in the README is $RELEASE_COMMIT, or this repo's HEAD. The archive is the same
# bytes for the same files and commit: with GNU tar (the Linux runner) by its own options; with
# macOS's tar (bsdtar, the Mac runner) by a ustar archive of the five names in a fixed order, their
# times set to the commit's, owner root, and no extended attributes. Nothing is installed for it.
# Run by .github/workflows/release.yml, and by hand to try it.
set -euo pipefail

fail() {
  echo "pack.sh: $*" >&2
  exit 1
}

if [ "$#" -lt 2 ] || [ "$#" -gt 4 ]; then
  echo "usage: tools/release/pack.sh <version> <folder of built programs> [target] [out folder]" >&2
  exit 2
fi
version=$1
programs=$2
target=${3:-}
out=${4:-dist}
root=$(cd "$(dirname "$0")/../.." && pwd)

[[ "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] ||
  fail "the version must be three numbers with dots, such as 0.1.0, not '$version'"
[ -d "$programs" ] || fail "$programs is not a folder"
for program in agent-tale agent-tale-mcp; do
  [ -f "$programs/$program" ] && [ -x "$programs/$program" ] ||
    fail "$programs/$program is missing (or cannot be run): build both programs first"
  # agent-tale-mcp prints its version to standard error: its standard output is the protocol's.
  said=$("$programs/$program" --version 2>&1) || fail "$programs/$program --version failed"
  [ "$said" = "$program $version" ] ||
    fail "$programs/$program says '$said', not '$program $version'"
done
if [ -z "$target" ]; then
  target=$(rustc -vV | sed -n 's/^host: //p')
  [ -n "$target" ] || fail "could not tell the host's target; give it after the folder"
fi
[[ "$target" =~ ^[A-Za-z0-9_.-]+$ ]] || fail "'$target' is not a target's name"
commit=${RELEASE_COMMIT:-$(git -C "$root" rev-parse HEAD)}
[[ "$commit" =~ ^[0-9a-f]{40}$ ]] || fail "'$commit' is not a full commit id"

# Only a run on GitHub says GitHub built it.
if [ "${GITHUB_ACTIONS-}" = "true" ]; then
  built_by="Built by GitHub Actions"
else
  built_by="Packed by hand, not by the release workflow,"
fi

# How a person checks the archive, on the system it is for. The release's SHA256SUMS lists every
# system's archive, so the check ignores the ones not downloaded.
case "$target" in
  *-apple-darwin) check_sums="shasum -a 256 -c --ignore-missing SHA256SUMS" ;;
  *) check_sums="sha256sum -c --ignore-missing SHA256SUMS" ;;
esac

name="agent-tale-$version-$target"
stage=$(mktemp -d)
trap 'rm -rf "$stage"' EXIT
mkdir "$stage/$name"
chmod 755 "$stage/$name"
cp "$programs/agent-tale" "$programs/agent-tale-mcp" "$root/LICENSE" "$stage/$name/"
chmod 755 "$stage/$name/agent-tale" "$stage/$name/agent-tale-mcp"
chmod 644 "$stage/$name/LICENSE"
cat > "$stage/$name/README" <<EOF
Agent-Tale $version, for $target.

  agent-tale       builds a journal into a website, or checks it
  agent-tale-mcp   the door to a journal, for an assistant on this machine

$built_by from commit $commit of
https://github.com/vEraICH/agent-tale

Check the archive this came in against SHA256SUMS, and where it was built:
  $check_sums
  gh attestation verify $name.tar.gz --repo vEraICH/agent-tale

Each program says what it does with --help. MIT licence: see LICENSE.
EOF
chmod 644 "$stage/$name/README"

mkdir -p "$out"
archive="$out/$name.tar.gz"
# Every file's time is the commit's (0 if this repo does not have the commit); no time in the
# gzip header either.
epoch=$(git -C "$root" show -s --format=%ct "$commit" 2>/dev/null || echo 0)
if tar --version 2>/dev/null | grep -q 'GNU tar'; then
  tar --sort=name --owner=0 --group=0 --numeric-owner --mtime="@$epoch" \
    -C "$stage" -cf - "$name" | gzip -n -9 > "$archive"
elif tar --version 2>/dev/null | grep -q 'bsdtar'; then
  # bsdtar has no --mtime and no --sort: set the times, and name the entries in order, with no
  # recursion (-n). ustar holds no extended header, so nothing but these fields goes in.
  # COPYFILE_DISABLE and the --no-* options keep macOS's own metadata out.
  stamp=$(date -u -r "$epoch" +%Y-%m-%dT%H:%M:%SZ)
  (cd "$stage" && find "$name" -exec touch -h -d "$stamp" {} +)
  entries=("$name" "$name/LICENSE" "$name/README" "$name/agent-tale" "$name/agent-tale-mcp")
  (cd "$stage" && COPYFILE_DISABLE=1 tar --format ustar --no-xattrs --no-acls --no-fflags \
    --no-mac-metadata --uid 0 --gid 0 --uname root --gname root -n -cf - "${entries[@]}") |
    gzip -n -9 > "$archive"
else
  echo "pack.sh: this tar is neither GNU tar nor bsdtar: the archive is not the same bytes every time" >&2
  tar -C "$stage" -cf - "$name" | gzip -n -9 > "$archive"
fi

if command -v sha256sum > /dev/null; then
  (cd "$out" && sha256sum "$name.tar.gz" > SHA256SUMS && sha256sum -c SHA256SUMS > /dev/null)
else
  (cd "$out" && shasum -a 256 "$name.tar.gz" > SHA256SUMS && shasum -a 256 -c SHA256SUMS > /dev/null)
fi
echo "$archive"
echo "$out/SHA256SUMS"
