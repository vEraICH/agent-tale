#!/usr/bin/env bash
# Whether `latest` moves to this version (rust-08e): only when it is the highest of the published
# releases, by their three numbers, never as text (0.10.0 is higher than 0.9.0). So pushing 0.2.1
# after 0.3.0 leaves `latest` on 0.3.0. Run by .github/workflows/image.yml, and by its tests.
#
#   tools/image/latest.sh <version> < published versions, one a line (v0.2.0 or 0.2.0)
#
# Prints `move`, or `keep <highest>`. A line that is not three numbers is passed over (a tag such
# as v0.2.0-rc.1 is not a release of ours). Refuses a version that is not three numbers.
set -euo pipefail

if [ "$#" -ne 1 ]; then
  echo "usage: tools/image/latest.sh <version> < published versions" >&2
  exit 2
fi
version=$1
[[ "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || {
  echo "latest.sh: the version must be three numbers with dots, not '$version'" >&2
  exit 1
}

highest=$(
  { sed 's/^v//' | grep -E '^[0-9]+\.[0-9]+\.[0-9]+$' || true; echo "$version"; } |
    sort -t . -k 1,1n -k 2,2n -k 3,3n | tail -n 1
)
if [ "$highest" = "$version" ]; then
  echo move
else
  echo "keep $highest"
fi
