#!/usr/bin/env bash
# Refuse a release that should not be made (rust-08a, D31), before anything is built. Run by
# .github/workflows/release.yml, and by its tests.
#
#   VERSION=<version> GITHUB_REF=<ref> [REHEARSAL=true] tools/release/check.sh <repository whose tags to look at>
#
# Refused: a run from any ref but main; a version that is not three numbers with dots; a version
# the crates' Cargo.toml does not have; a version whose tag (v<version>) exists already.
#
# A rehearsal (REHEARSAL=true, rust-08b) releases nothing, so two of these are relaxed: it may run
# from develop as well as main, and its version may be tagged already. The version must still be
# the crates' own. REHEARSAL is "true", or "false" or unset for a release; anything else is refused.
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
rehearsal=${REHEARSAL-false}
root=$(cd "$(dirname "$0")/../.." && pwd)

case "$rehearsal" in
  true | false) ;;
  *) refuse "REHEARSAL must be true or false, not '$rehearsal'" ;;
esac
if [ "$rehearsal" = true ]; then
  [ "$ref" = "refs/heads/main" ] || [ "$ref" = "refs/heads/develop" ] ||
    refuse "a rehearsal runs from main or develop only; this run is from '$ref'"
else
  [ "$ref" = "refs/heads/main" ] ||
    refuse "a release is made from main only; this run is from '$ref'"
fi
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
if [ "$rehearsal" = true ]; then
  if [ -n "$tags" ]; then
    echo "check.sh: a rehearsal of v$version from $ref, as the crates say; v$version is tagged already, which a rehearsal allows: it releases nothing."
  else
    echo "check.sh: a rehearsal of v$version from $ref, as the crates say; it releases nothing."
  fi
  exit 0
fi
[ -z "$tags" ] || refuse "the tag v$version exists already: each version is released once"
echo "check.sh: v$version from $ref, as the crates say; no such tag yet."
