#!/usr/bin/env bash
# Try a packed release as a person would (rust-08b), before it is handed on: a release that cannot
# make a journal must not reach the draft. Run by .github/workflows/release.yml on each system,
# after pack.sh, and by its tests.
#
#   tools/release/try.sh <archive> <version> <target>
#
# In a fresh folder: unpack the archive, check what it holds, check the programs are built for
# <target> (on a Mac: their signature, their architecture, and the oldest macOS they run on), then
# run them as a person would:
# `agent-tale --version`, `agent-tale new try`, `agent-tale build try`, and `agent-tale-mcp try
# --as assistant` far enough to answer `initialize`. It must run on the system it was built for.
set -euo pipefail

fail() {
  echo "::error title=Release refused::the archive did not work: $*"
  echo "try.sh: $*" >&2
  exit 1
}

if [ "$#" -ne 3 ]; then
  echo "usage: tools/release/try.sh <archive> <version> <target>" >&2
  exit 2
fi
archive=$1
version=$2
target=$3
[ -f "$archive" ] || fail "$archive is not a file"
name="agent-tale-$version-$target"
[ "$(basename "$archive")" = "$name.tar.gz" ] ||
  fail "$archive is not named $name.tar.gz"

# The system this runs on must be the one the archive is for.
case "$target" in
  aarch64-apple-darwin) want="Darwin arm64" ;;
  x86_64-apple-darwin) want="Darwin x86_64" ;;
  x86_64-unknown-linux-gnu | x86_64-unknown-linux-musl) want="Linux x86_64" ;;
  aarch64-unknown-linux-gnu | aarch64-unknown-linux-musl) want="Linux aarch64" ;;
  *) fail "try.sh does not know the target '$target'" ;;
esac
here="$(uname -s) $(uname -m)"
[ "$here" = "$want" ] || fail "an archive for $target is tried on $want, not on $here"

fresh=$(mktemp -d)
trap 'rm -rf "$fresh"' EXIT
cp "$archive" "$fresh/"
cd "$fresh"
tar -xzf "$name.tar.gz"
listed=$(cd "$name" && find . -mindepth 1 | LC_ALL=C sort | tr '\n' ' ')
[ "$listed" = "./LICENSE ./README ./agent-tale ./agent-tale-mcp " ] ||
  fail "the archive holds '$listed', not the two programs, LICENSE and README"
bin="$fresh/$name"

for program in agent-tale agent-tale-mcp; do
  case "$target" in
    *-apple-darwin)
      # Signed (ad hoc, by the linker: the only signature in this version) and whole.
      codesign -v "$bin/$program" 2>&1 || fail "codesign -v refuses $program"
      archs=$(lipo -archs "$bin/$program")
      [ "$archs" = "$(uname -m)" ] || fail "$program is built for '$archs', not '$(uname -m)'"
      # The oldest macOS it runs on: the minos of its LC_BUILD_VERSION.
      minos=$(otool -l "$bin/$program" | awk '/cmd LC_BUILD_VERSION/ { b = 1 } b && $1 == "minos" { print $2; exit }')
      [ -n "$minos" ] || fail "$program names no oldest macOS (no LC_BUILD_VERSION)"
      echo "try.sh: $program: codesign -v passes; lipo -archs says $archs; it needs macOS $minos or later"
      ;;
    *-linux-*)
      kind=$(file -b "$bin/$program")
      case "$(uname -m):$kind" in
        x86_64:"ELF 64-bit"*x86-64* | aarch64:"ELF 64-bit"*aarch64*) ;;
        *) fail "$program is '$kind'" ;;
      esac
      echo "try.sh: $program: $kind"
      ;;
  esac
done

said=$("$bin/agent-tale" --version) || fail "agent-tale --version failed"
[ "$said" = "agent-tale $version" ] || fail "agent-tale --version says '$said'"
echo "try.sh: $said"

"$bin/agent-tale" new try 2> new.log || {
  cat new.log >&2
  fail "agent-tale new try failed"
}
[ -f try/agent-tale.yaml ] && [ -f try/tales/welcome.md ] ||
  fail "agent-tale new try did not make a journal"
echo "try.sh: agent-tale new try made a journal"

"$bin/agent-tale" build try 2> build.log || {
  cat build.log >&2
  fail "agent-tale build try failed"
}
[ -f try/_site/index.html ] && [ -f try/_site/tales/welcome/index.html ] ||
  fail "agent-tale build try made no site"
echo "try.sh: agent-tale build try: $(tail -n 1 build.log)"

# The door: one initialize, then its standard input closes and it ends.
initialize='{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-11-25","capabilities":{},"clientInfo":{"name":"try.sh","version":"1"}}}'
answer=$(printf '%s\n' "$initialize" | "$bin/agent-tale-mcp" try --as assistant 2> door.log | head -n 1) || {
  cat door.log >&2
  fail "agent-tale-mcp try --as assistant failed"
}
case "$answer" in
  *'"id":1'*'"result"'*'"serverInfo"'*'"name":"agent-tale"'*) ;;
  *)
    cat door.log >&2
    fail "agent-tale-mcp did not answer initialize: '$answer'"
    ;;
esac
echo "try.sh: agent-tale-mcp try --as assistant answered initialize"
echo "try.sh: $name.tar.gz works on $here."
