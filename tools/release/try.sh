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
#
# For a static Linux target (*-linux-musl, rust-08c), two more checks:
# - each program is static: readelf shows no INTERP program header (no dynamic loader to name)
#   and no NEEDED entry (no shared library to load). This is the exact test; `file`'s words
#   ("statically linked", "static-pie linked") differ between its versions, so they are printed
#   but not relied on.
# - they run in an empty root: a folder holding only the two programs and an empty working
#   folder, made the root with chroot, and the same four steps run there, as this user. No shell,
#   no libc, no /etc, no /tmp, no /usr/share/zoneinfo. Then nothing may have appeared in that
#   root but the journal. chroot needs root: as root it runs; otherwise through `sudo -n`. Where
#   neither is possible, the check is skipped and says so loudly, unless TRY_REQUIRE_EMPTY_ROOT
#   is "true" (the release workflow), when that is a failure.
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
  case "$target" in
    *-linux-musl)
      command -v readelf > /dev/null || fail "readelf is needed, to check that $program is static"
      headers=$(readelf -lW "$bin/$program") || fail "readelf cannot read $program"
      dynamic=$(readelf -dW "$bin/$program") || fail "readelf cannot read $program"
      if printf '%s\n' "$headers" | grep -Eq '^[[:space:]]+INTERP[[:space:]]'; then
        fail "$program is not static: it names a program interpreter ($(printf '%s\n' "$headers" | sed -n 's/.*Requesting program interpreter: \(.*\)]/\1/p'))"
      fi
      if printf '%s\n' "$dynamic" | grep -q '(NEEDED)'; then
        fail "$program is not static: it needs $(printf '%s\n' "$dynamic" | sed -n 's/.*(NEEDED).*\[\(.*\)\]/\1/p' | tr '\n' ' ')"
      fi
      echo "try.sh: $program: static (readelf: no INTERP header, no NEEDED library)"
      ;;
  esac
done

# Run a program: from the unpacked folder, or, in the empty root, inside it.
jail=""
as_root=""
run() {
  local program=$1
  shift
  if [ -n "$jail" ]; then
    $as_root chroot --userspec="$(id -u):$(id -g)" "$jail" "/$program" "$@"
  else
    "$bin/$program" "$@"
  fi
}

# The four steps a person takes. <journal> is the journal's name as the programs see it, <seen>
# where this script finds it, and <where> says which run this is.
as_a_person() {
  local journal=$1 seen=$2 where=$3
  said=$(run agent-tale --version) || fail "$where: agent-tale --version failed"
  [ "$said" = "agent-tale $version" ] || fail "$where: agent-tale --version says '$said'"
  echo "try.sh: $where: $said"

  run agent-tale new "$journal" 2> "$fresh/new.log" || {
    cat "$fresh/new.log" >&2
    fail "$where: agent-tale new $journal failed"
  }
  [ -f "$seen/agent-tale.yaml" ] && [ -f "$seen/tales/welcome.md" ] ||
    fail "$where: agent-tale new $journal did not make a journal"
  echo "try.sh: $where: agent-tale new $journal made a journal"

  run agent-tale build "$journal" 2> "$fresh/build.log" || {
    cat "$fresh/build.log" >&2
    fail "$where: agent-tale build $journal failed"
  }
  [ -f "$seen/_site/index.html" ] && [ -f "$seen/_site/tales/welcome/index.html" ] ||
    fail "$where: agent-tale build $journal made no site"
  echo "try.sh: $where: agent-tale build $journal: $(tail -n 1 "$fresh/build.log")"

  # The door: one initialize, then its standard input closes and it ends.
  initialize='{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-11-25","capabilities":{},"clientInfo":{"name":"try.sh","version":"1"}}}'
  answer=$(printf '%s\n' "$initialize" | run agent-tale-mcp "$journal" --as assistant 2> "$fresh/door.log" | head -n 1) || {
    cat "$fresh/door.log" >&2
    fail "$where: agent-tale-mcp $journal --as assistant failed"
  }
  case "$answer" in
    *'"id":1'*'"result"'*'"serverInfo"'*'"name":"agent-tale"'*) ;;
    *)
      cat "$fresh/door.log" >&2
      fail "$where: agent-tale-mcp did not answer initialize: '$answer'"
      ;;
  esac
  echo "try.sh: $where: agent-tale-mcp $journal --as assistant answered initialize"
}

as_a_person try "$fresh/try" "in a fresh folder"

case "$target" in
  *-linux-musl)
    if [ "$(id -u)" = 0 ]; then
      as_root=""
    elif command -v sudo > /dev/null && sudo -n true 2> /dev/null; then
      as_root="sudo -n"
    else
      as_root="none"
    fi
    if [ "$as_root" = none ]; then
      why="the empty-root check needs root, for chroot, and this is not root and cannot use sudo without a password"
      if [ "${TRY_REQUIRE_EMPTY_ROOT-}" = true ]; then
        fail "$why; TRY_REQUIRE_EMPTY_ROOT is true, so it may not be skipped"
      fi
      [ "${GITHUB_ACTIONS-}" != true ] || echo "::warning title=Empty-root check skipped::$why"
      echo "try.sh: SKIPPED: $why."
    else
      # Only the two programs and an empty working folder.
      jail="$fresh/empty-root"
      mkdir "$jail" "$jail/work"
      cp "$bin/agent-tale" "$bin/agent-tale-mcp" "$jail/"
      cd "$jail/work"
      as_a_person /work/try "$jail/work/try" "in an empty root"
      cd "$fresh"
      # Nothing else appeared: no /tmp, no file the programs made for themselves.
      held=$(cd "$jail" && find . -path ./work/try -prune -print -o -print | LC_ALL=C sort | tr '\n' ' ')
      [ "$held" = ". ./agent-tale ./agent-tale-mcp ./work ./work/try " ] ||
        fail "in the empty root, something besides the journal appeared: '$held'"
      echo "try.sh: in an empty root (only the two programs and /work, through chroot): nothing else was needed, and nothing else appeared."
    fi
    ;;
esac
echo "try.sh: $name.tar.gz works on $here."
