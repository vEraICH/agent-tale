#!/usr/bin/env bash
# Try a built image as a person would (rust-08d), on the chip it is for, before it is handed on.
# Run by .github/workflows/image.yml on each chip's runner, after build.sh, and by its tests.
#
#   tools/image/try.sh <image> <version> <arch>
#
# First what the image is: for linux/<arch>; exactly three files (agent-tale and agent-tale-mcp in
# /usr/local/bin, and /LICENSE), so no shell; a user that is not root, by number; no port, no
# volume, no ENTRYPOINT, and agent-tale's help as its command; every entry in every layer at the
# image's own time (its `created`, which build.sh sets to the archive's), so that the same archive
# makes the same image; and /journal a folder owned by 65532:65532, mode 755 (rust-08f). Then
# what it does, each run with
# no network and a read-only root:
# - no command: prints the help, exits 0;
# - `agent-tale --version` says the version;
# - with an empty folder mounted at /journal: `agent-tale new`, then `agent-tale build`, and the
#   site is there, owned by a user that is not root; once as the image's own user (65532), and
#   once as the docs tell a person to run it, `--user "$(id -u):$(id -g)"`, when the site is
#   owned by that user;
# - `agent-tale-mcp ... --as assistant` answers `initialize`.
#
# Where Docker is missing, it says so in one line and stops, passing; with IMAGE_REQUIRE_DOCKER
# set to "true" (the image workflow), that is a failure.
#
# Its scratch folder, which is mounted into the container, is made in IMAGE_TRY_TMP if set, else
# in TMPDIR or /tmp. Docker on a Mac shares only some folders with its VM (colima: the home
# folder), so there give IMAGE_TRY_TMP a folder under your home.
#
# The scratch folder is removed at the end, as whoever can: on Linux the container's files belong
# to user 65532, in folders only it may write, so where a plain `rm` cannot, `sudo -n rm` does.
# Where neither can, it says in one line what was left behind. The clean-up never changes the
# result: the exit status is the checks' own.
set -euo pipefail

fail() {
  echo "::error title=Image refused::the image did not work: $*"
  echo "try.sh: $*" >&2
  exit 1
}

if [ "$#" -ne 3 ]; then
  echo "usage: tools/image/try.sh <image> <version> <arch>" >&2
  exit 2
fi
image=$1
version=$2
arch=$3
case "$arch" in
  amd64) chip=x86_64 ;;
  arm64) chip=aarch64 ;;
  *) fail "the arch must be amd64 or arm64, not '$arch'" ;;
esac

if ! command -v docker > /dev/null || ! docker info > /dev/null 2>&1; then
  why="Docker is not here (or not running), so the image cannot be tried"
  if [ "${IMAGE_REQUIRE_DOCKER-}" = true ]; then
    fail "$why; IMAGE_REQUIRE_DOCKER is true, so it may not be skipped"
  fi
  [ "${GITHUB_ACTIONS-}" != true ] || echo "::warning title=Image not tried::$why"
  echo "try.sh: SKIPPED: $why."
  exit 0
fi

# ─── What it is ───

inspect() { docker image inspect --format "$1" "$image"; }
platform=$(inspect '{{.Os}}/{{.Architecture}}') || fail "there is no image $image"
[ "$platform" = "linux/$arch" ] || fail "$image is for $platform, not linux/$arch"
user=$(inspect '{{.Config.User}}')
[[ "$user" =~ ^[0-9]+(:[0-9]+)?$ ]] || fail "$image runs as '$user', not a user by number"
[ "${user%%:*}" != 0 ] || fail "$image runs as root"
[ "$(inspect '{{json .Config.ExposedPorts}}')" = null ] ||
  fail "$image exposes a port: $(inspect '{{json .Config.ExposedPorts}}')"
[ "$(inspect '{{json .Config.Volumes}}')" = null ] ||
  fail "$image names a volume: $(inspect '{{json .Config.Volumes}}')"
[ "$(inspect '{{json .Config.Entrypoint}}')" = null ] ||
  fail "$image has an ENTRYPOINT: $(inspect '{{json .Config.Entrypoint}}')"
[ "$(inspect '{{json .Config.Cmd}}')" = '["agent-tale","--help"]' ] ||
  fail "$image's command is $(inspect '{{json .Config.Cmd}}'), not agent-tale --help"
echo "try.sh: $image is for linux/$arch, runs as $user, has no port, no volume, no ENTRYPOINT"

# The files in its layers, from `docker save`: exactly three, and nothing else but folders.
base=${IMAGE_TRY_TMP:-${TMPDIR:-/tmp}}
fresh=$(mktemp -d "${base%/}/agent-tale-image.XXXXXX")
cleanup() {
  local status=$?
  set +e
  rm -rf "$fresh" 2> /dev/null
  if [ -e "$fresh" ] && command -v sudo > /dev/null && sudo -n true 2> /dev/null; then
    sudo -n rm -rf "$fresh" 2> /dev/null
  fi
  if [ -e "$fresh" ]; then
    echo "try.sh: left behind: $fresh (files the container wrote as another user; neither rm nor sudo -n rm could remove them)." >&2
  fi
  exit "$status"
}
trap cleanup EXIT
mkdir "$fresh/saved"
docker save "$image" | tar -xf - -C "$fresh/saved"
layers=$(jq -r '.[0].Layers[]' "$fresh/saved/manifest.json") || fail "docker save gave no manifest"
files=""
for layer in $layers; do
  # Every entry that is not a folder (a folder's name ends with /).
  files="$files $(tar -tf "$fresh/saved/$layer" | grep -v '/$' | sed 's|^\./||' || true)"
done
files=$(printf '%s\n' $files | LC_ALL=C sort | tr '\n' ' ')
[ "$files" = "LICENSE usr/local/bin/agent-tale usr/local/bin/agent-tale-mcp " ] ||
  fail "$image holds '$files', not exactly agent-tale, agent-tale-mcp and LICENSE"
echo "try.sh: $image holds exactly /LICENSE, /usr/local/bin/agent-tale and /usr/local/bin/agent-tale-mcp"

# Every entry's time is the image's own (rust-08f): an entry at the build's time gives the same
# archive a new image id every build. Read from the saved layers, so it needs no second build.
command -v python3 > /dev/null || fail "python3 is needed, to read the times in the image's layers"
times=$(python3 -I - "$fresh/saved" << 'PY'
import datetime, json, os, sys, tarfile

saved = sys.argv[1]
image = json.load(open(os.path.join(saved, "manifest.json")))[0]
created = json.load(open(os.path.join(saved, image["Config"])))["created"]
want = datetime.datetime.fromisoformat(created.replace("Z", "+00:00"))
want_s = int(want.timestamp())
show = lambda t: datetime.datetime.fromtimestamp(t, datetime.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")
wrong, journal = [], None
for layer in image["Layers"]:
    with tarfile.open(os.path.join(saved, layer), "r:*") as tar:
        for entry in tar.getmembers():
            name = entry.name[2:] if entry.name.startswith("./") else entry.name
            name = "/" + name.rstrip("/")
            if int(entry.mtime) != want_s:
                wrong.append(f"{name} is at {show(entry.mtime)}, not the image's time {show(want_s)}")
            if name == "/journal":
                journal = (entry.isdir(), entry.uid, entry.gid, entry.mode & 0o7777)
print("created " + show(want_s))
print("journal " + ("none" if journal is None else f"{'dir' if journal[0] else 'not-dir'} {journal[1]}:{journal[2]} {journal[3]:o}"))
for line in wrong:
    print("wrong " + line)
PY
) || fail "could not read the times in $image's layers"
created=$(sed -n 's/^created //p' <<< "$times")
wrong=$(sed -n 's/^wrong //p' <<< "$times")
[ -z "$wrong" ] || fail "$image holds an entry not at the image's own time, so the same archive would not make the same image: $(tr '\n' ';' <<< "$wrong" | sed 's/;$//; s/;/; /g')"
echo "try.sh: every entry in $image's layers is at the image's own time, $created"
journal=$(sed -n 's/^journal //p' <<< "$times")
[ "$journal" = "dir 65532:65532 755" ] ||
  fail "$image's /journal is '$journal', not a folder owned by 65532:65532, mode 755"
echo "try.sh: /journal is a folder owned by 65532:65532, mode 755"

# ─── What it does ───

# The chip Docker runs containers on, not emulating another.
daemon=$(docker info --format '{{.Architecture}}')
[ "$daemon" = "$chip" ] || fail "an image for $arch is tried where Docker runs on $daemon: it must run on its own chip"

run() { docker run --rm --network none --read-only "$@"; }

help=$(run "$image" 2>&1) || fail "with no command, it did not exit 0"
case "$help" in
  "agent-tale: build a journal into a website"*Usage:*) ;;
  *) fail "with no command, it printed '$help', not agent-tale's help" ;;
esac
echo "try.sh: with no command it prints agent-tale's help and exits 0"

said=$(run "$image" agent-tale --version 2>&1) || fail "agent-tale --version failed"
[ "$said" = "agent-tale $version" ] || fail "agent-tale --version says '$said'"
echo "try.sh: $said"

# `agent-tale new`, then `agent-tale build`, in a folder mounted as a person mounts a journal.
# <who> says as whom; the rest are more `docker run` options. Sets $owner, the site's owner.
new_and_build() {
  local folder=$1 who=$2
  shift 2
  local mounted=(-v "$folder:/journal")
  run "${mounted[@]}" "$@" "$image" agent-tale new /journal/try > /dev/null 2> "$fresh/new.log" || {
    cat "$fresh/new.log" >&2
    fail "$who: agent-tale new /journal/try failed"
  }
  run "${mounted[@]}" "$@" "$image" agent-tale build /journal/try > /dev/null 2> "$fresh/build.log" || {
    cat "$fresh/build.log" >&2
    fail "$who: agent-tale build /journal/try failed"
  }
  local site="$folder/try/_site/index.html"
  [ -f "$site" ] && [ -f "$folder/try/_site/tales/welcome/index.html" ] ||
    fail "$who: agent-tale build made no site"
  if stat -c %u "$site" > /dev/null 2>&1; then owner=$(stat -c %u "$site"); else owner=$(stat -f %u "$site"); fi
  [ "$owner" != 0 ] || fail "$who: the site is owned by root"
  echo "try.sh: $who: agent-tale new and build in a mounted folder: $(tail -n 1 "$fresh/build.log" | sed 's/ in \/journal.*//'); the site is owned by user $owner"
}

chmod 755 "$fresh"
# As the image's own user: an empty folder that user may write in.
mkdir "$fresh/journal"
chmod 777 "$fresh/journal"
new_and_build "$fresh/journal" "as the image's user"
# As the docs tell a person to run it: as yourself, in a folder of your own.
me="$(id -u):$(id -g)"
mkdir "$fresh/as-me"
new_and_build "$fresh/as-me" "as --user $me" --user "$me"
[ "$owner" = "$(id -u)" ] || fail "as --user $me: the site is owned by user $owner, not $(id -u)"
mount=(-v "$fresh/journal:/journal")

initialize='{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-11-25","capabilities":{},"clientInfo":{"name":"try.sh","version":"1"}}}'
answer=$(printf '%s\n' "$initialize" | run -i "${mount[@]}" "$image" agent-tale-mcp /journal/try --as assistant 2> "$fresh/door.log" | head -n 1) || {
  cat "$fresh/door.log" >&2
  fail "agent-tale-mcp /journal/try --as assistant failed"
}
case "$answer" in
  *'"id":1'*'"result"'*'"serverInfo"'*'"name":"agent-tale"'*) ;;
  *)
    cat "$fresh/door.log" >&2
    fail "agent-tale-mcp did not answer initialize: '$answer'"
    ;;
esac
echo "try.sh: agent-tale-mcp /journal/try --as assistant answered initialize"
echo "try.sh: $image works on linux/$arch."
