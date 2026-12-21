#!/usr/bin/env bash
# Gather the builds of a release (rust-08b) into one folder: each system's archive, and one
# SHA256SUMS that lists them all. Run by .github/workflows/release.yml, in the job between the
# builds and publish, and by its tests.
#
#   tools/release/gather.sh <version> <in folder> <out folder> <target>...
#
# <in folder> holds one folder per target, build-<target>, as each build handed it on: the
# archive agent-tale-<version>-<target>.tar.gz, and its SHA256SUMS from pack.sh, which lists that
# archive only. Each is checked against its own SHA256SUMS before it is taken. Anything missing,
# anything more, or a checksum that does not match stops it, and nothing is written.
set -euo pipefail

fail() {
  echo "::error title=Release refused::$*"
  echo "gather.sh: $*" >&2
  exit 1
}

if [ "$#" -lt 4 ]; then
  echo "usage: tools/release/gather.sh <version> <in folder> <out folder> <target>..." >&2
  exit 2
fi
version=$1
in=$2
out=$3
shift 3
[[ "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] ||
  fail "the version must be three numbers with dots, such as 0.1.0, not '$version'"
[ -d "$in" ] || fail "$in is not a folder"
[ ! -e "$out" ] || fail "$out exists already"

if command -v sha256sum > /dev/null; then
  sums() { sha256sum "$@"; }
else
  sums() { shasum -a 256 "$@"; }
fi

# Exactly the folders named, no more.
expected=""
for target in "$@"; do
  [[ "$target" =~ ^[A-Za-z0-9_.-]+$ ]] || fail "'$target' is not a target's name"
  expected="$expected build-$target"
done
found=""
for d in "$in"/*; do
  found="$found $(basename "$d")"
done
[ "$(echo "$found" | tr ' ' '\n' | LC_ALL=C sort | tr '\n' ' ')" = \
  "$(echo "$expected" | tr ' ' '\n' | LC_ALL=C sort | tr '\n' ' ')" ] ||
  fail "$in holds$found, not$expected"

archives=()
for target in "$@"; do
  dir="$in/build-$target"
  archive="agent-tale-$version-$target.tar.gz"
  held=$(cd "$dir" && find . -mindepth 1 | LC_ALL=C sort | tr '\n' ' ')
  [ "$held" = "./SHA256SUMS ./$archive " ] ||
    fail "build-$target holds '$held', not $archive and SHA256SUMS"
  listed=$(sed -n 's/^[0-9a-f]\{64\}  //p' "$dir/SHA256SUMS")
  [ "$listed" = "$archive" ] && [ "$(wc -l < "$dir/SHA256SUMS" | tr -d ' ')" = 1 ] ||
    fail "build-$target/SHA256SUMS does not list $archive alone"
  (cd "$dir" && sums -c SHA256SUMS > /dev/null) ||
    fail "$archive does not match its SHA256SUMS"
  archives+=("$archive")
done

stage=$(mktemp -d)
trap 'rm -rf "$stage"' EXIT
for target in "$@"; do
  cp "$in/build-$target/agent-tale-$version-$target.tar.gz" "$stage/"
done
# One line per archive, by name, in the form `sha256sum -c` and `shasum -a 256 -c` read.
# (No mapfile: macOS's bash is 3.2.)
sorted=()
while IFS= read -r a; do sorted+=("$a"); done < <(printf '%s\n' "${archives[@]}" | LC_ALL=C sort)
(cd "$stage" && sums "${sorted[@]}" > SHA256SUMS && sums -c SHA256SUMS > /dev/null)
chmod 755 "$stage"
mkdir -p "$(dirname "$out")"
mv "$stage" "$out"
trap - EXIT
cat "$out/SHA256SUMS"
