#!/usr/bin/env bash
# Refuse a release that should not be made (rust-08a, D31), before anything is built. Run by
# .github/workflows/release.yml, and by its tests.
#
#   VERSION=<version> GITHUB_REF=<ref> tools/release/check.sh <repository whose tags to look at>
#
# Refused: a run from any ref but main; a version that is not three numbers with dots; a version
# the crates' Cargo.toml does not have; a version whose tag (v<version>) exists already.
set -euo pipefail

refuse() {
  echo "::error title=Release refused::$*"
  echo "check.sh: $*" >&2
  exit 1
}

if [ "$#" -ne 1 ]; then
  echo "usage: VERSION=<version> GITHUB_REF=<ref> tools/release/check.sh <repository>" >&2
  exit 2
fi
remote=$1
version=${VERSION-}
ref=${GITHUB_REF-}
root=$(cd "$(dirname "$0")/../.." && pwd)

[ "$ref" = "refs/heads/main" ] ||
  refuse "a release is made from main only; this run is from '$ref'"
[[ "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] ||
  refuse "the version must be three numbers with dots, such as 0.1.0, not '$version'"
for crate in agent-tale agent-tale-mcp; do
  manifest="$root/crates/$crate/Cargo.toml"
  in_crate=$(sed -n 's/^version = "\([^"]*\)"$/\1/p' "$manifest" | head -n 1)
  [ "$in_crate" = "$version" ] ||
    refuse "crates/$crate/Cargo.toml is at '$in_crate', not '$version': raise the version there first (docs/releasing.md)"
done
# An error reaching the repository stops the run (set -e): it is never read as "no such tag".
tags=$(git ls-remote --tags "$remote" "refs/tags/v$version")
[ -z "$tags" ] || refuse "the tag v$version exists already: each version is released once"
echo "check.sh: v$version from $ref, as the crates say; no such tag yet."
