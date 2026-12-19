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
# The commit named in the README is $RELEASE_COMMIT, or this repo's HEAD. On a system with GNU tar
# the archive is the same bytes for the same files and commit. Run by
# .github/workflows/release.yml, and by hand to try it.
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

name="agent-tale-$version-$target"
stage=$(mktemp -d)
trap 'rm -rf "$stage"' EXIT
mkdir "$stage/$name"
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
  sha256sum -c SHA256SUMS
  gh attestation verify $name.tar.gz --repo vEraICH/agent-tale

Each program says what it does with --help. MIT licence: see LICENSE.
EOF
chmod 644 "$stage/$name/README"

mkdir -p "$out"
archive="$out/$name.tar.gz"
if tar --version 2>/dev/null | grep -q 'GNU tar'; then
  # The same bytes every time: names sorted, owner and times fixed, no time in the gzip header.
  epoch=$(git -C "$root" show -s --format=%ct "$commit" 2>/dev/null || echo 0)
  tar --sort=name --owner=0 --group=0 --numeric-owner --mtime="@$epoch" \
    -C "$stage" -cf - "$name" | gzip -n -9 > "$archive"
else
  # macOS's tar: no extended attributes or resource forks in the archive.
  COPYFILE_DISABLE=1 tar --no-xattrs --uid 0 --gid 0 --uname root --gname root -C "$stage" -cf - "$name" | gzip -n -9 > "$archive"
fi

if command -v sha256sum > /dev/null; then
  (cd "$out" && sha256sum "$name.tar.gz" > SHA256SUMS && sha256sum -c SHA256SUMS > /dev/null)
else
  (cd "$out" && shasum -a 256 "$name.tar.gz" > SHA256SUMS && shasum -a 256 -c SHA256SUMS > /dev/null)
fi
echo "$archive"
echo "$out/SHA256SUMS"
