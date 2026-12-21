#!/usr/bin/env bash
# Is this release complete? (rust-08e) Run by a person after everything on release day, as a
# stranger: no token and no sign-in for what the public reaches, only what anyone can download.
#
#   tools/release/verify-published.sh <version>
#
# It answers each line with `ok`, `MISSING` (and what), or `not checked` (and why; never ok), and
# exits 1 if anything is missing:
# - release v<version> is published, and its tag is on a commit of main;
# - the three archives and SHA256SUMS download, and each archive matches SHA256SUMS;
# - the archive for this machine, if there is one, unpacks and says the version;
# - the image answers without sign-in at <version>, both chips are in it, and, when this is the
#   highest published release, `latest` is the same image; where Docker is, it also runs
#   `agent-tale --version` in it, pulled anonymously, by digest;
# - GitHub's attestation for the archives and the image, when `gh` is signed in.
#
# It asks only https://github.com, https://api.github.com and https://ghcr.io, over HTTPS (a
# release's file is then served from GitHub's own download host, also over HTTPS), into a fresh
# folder, and checks a file against SHA256SUMS before it unpacks or runs anything.
#
# VERIFY_STAND_IN=<folder> makes a folder stand in for those three hosts, for its tests: the
# address https://<host>/<path>[?<query>] is the file <folder>/<host>/<path>[?<query>], with its
# HTTP status in <file>.status (200 if there is none; 404 if there is no file) and headers in
# <file>.headers. Then nothing is fetched, and Docker and gh are not used.
set -uo pipefail

if [ "$#" -ne 1 ]; then
  echo "usage: tools/release/verify-published.sh <version>" >&2
  exit 2
fi
version=$1
if ! [[ "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]]; then
  echo "verify-published.sh: the version must be three numbers with dots, such as 0.2.0, not '$version'" >&2
  exit 2
fi
command -v jq > /dev/null || {
  echo "verify-published.sh: needs jq" >&2
  exit 2
}
here=$(cd "$(dirname "$0")" && pwd)
repo=vEraICH/agent-tale
image=ghcr.io/veraich/agent-tale
targets="x86_64-unknown-linux-musl aarch64-unknown-linux-musl aarch64-apple-darwin"
stand_in=${VERIFY_STAND_IN-}

missing=0
unchecked=0
ok() { printf 'ok           %s\n' "$*"; }
miss() {
  printf 'MISSING      %s\n' "$*"
  missing=$((missing + 1))
}
not_checked() {
  printf 'not checked  %s\n' "$*"
  unchecked=$((unchecked + 1))
}

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

# fetch <url> <out> [curl options]: prints the HTTP status (000 if it could not ask); the body
# goes to <out>, the headers to <out>.headers.
fetch() {
  local url=$1 out=$2
  shift 2
  case "$url" in
    https://github.com/* | https://api.github.com/* | https://ghcr.io/*) ;;
    *)
      echo 000
      return
      ;;
  esac
  if [ -n "$stand_in" ]; then
    local path="$stand_in/${url#https://}"
    if [ -f "$path" ]; then
      cp "$path" "$out"
      if [ -f "$path.headers" ]; then cp "$path.headers" "$out.headers"; else : > "$out.headers"; fi
      if [ -f "$path.status" ]; then cat "$path.status"; else echo 200; fi
    else
      : > "$out"
      : > "$out.headers"
      echo 404
    fi
    return
  fi
  curl --silent --location --proto '=https' --proto-redir '=https' --max-time 120 \
    --output "$out" --dump-header "$out.headers" --write-out '%{http_code}' "$@" "$url" 2> /dev/null ||
    true
}

sha256() {
  if command -v sha256sum > /dev/null; then sha256sum "$1" | cut -d' ' -f1; else shasum -a 256 "$1" | cut -d' ' -f1; fi
}

echo "Is Agent-Tale $version complete, as a stranger sees it?"
echo

# ─── The release, and its tag on main ───

api=(--header "Accept: application/vnd.github+json")
code=$(fetch "https://api.github.com/repos/$repo/releases/tags/v$version" "$work/release.json" "${api[@]}")
case "$code" in
  200)
    if [ "$(jq -r .draft "$work/release.json")" = false ]; then
      ok "release v$version is published (pre-release: $(jq -r 'if .prerelease then "yes" else "no" end' "$work/release.json"))"
    else
      miss "release v$version is still a draft: publish it"
    fi
    ;;
  404) miss "release v$version is not published: there is no such release, or it is still a draft" ;;
  *) miss "release v$version: GitHub did not answer (HTTP $code)" ;;
esac

code=$(fetch "https://api.github.com/repos/$repo/commits/v$version" "$work/commit.json" "${api[@]}")
commit=""
[ "$code" = 200 ] && commit=$(jq -r '.sha // empty' "$work/commit.json")
if [[ "$commit" =~ ^[0-9a-f]{40}$ ]]; then
  code=$(fetch "https://api.github.com/repos/$repo/compare/$commit...main" "$work/compare.json" "${api[@]}")
  status=""
  [ "$code" = 200 ] && status=$(jq -r '.status // empty' "$work/compare.json")
  case "$status" in
    identical | ahead) ok "its tag v$version is on commit $commit, which is on main" ;;
    behind | diverged) miss "its tag v$version is on commit $commit, which is not on main ($status)" ;;
    *) miss "its tag v$version is on commit $commit; GitHub did not say whether that is on main (HTTP $code)" ;;
  esac
else
  miss "the tag v$version: there is no such tag (HTTP $code)"
fi

# ─── The archives ───

download="https://github.com/$repo/releases/download/v$version"
mkdir "$work/files"
code=$(fetch "$download/SHA256SUMS" "$work/files/SHA256SUMS")
sums=no
if [ "$code" = 200 ]; then
  sums=yes
  lines=$(grep -cE '^[0-9a-f]{64}  agent-tale-' "$work/files/SHA256SUMS" || true)
  if [ "$lines" = 3 ]; then
    ok "SHA256SUMS downloads, with three lines"
  else
    miss "SHA256SUMS downloads, but has $lines line$([ "$lines" = 1 ] || echo s), not three"
  fi
else
  miss "SHA256SUMS does not download (HTTP $code)"
fi
good=""
for target in $targets; do
  name="agent-tale-$version-$target.tar.gz"
  code=$(fetch "$download/$name" "$work/files/$name")
  if [ "$code" != 200 ]; then
    miss "$name does not download (HTTP $code)"
    continue
  fi
  if [ "$sums" = no ]; then
    miss "$name downloads, but there is no SHA256SUMS to check it against"
    continue
  fi
  want=$(sed -n "s/^\([0-9a-f]\{64\}\)  $name\$/\1/p" "$work/files/SHA256SUMS")
  if [ -z "$want" ]; then
    miss "$name downloads, but SHA256SUMS has no line for it"
  elif [ "$(sha256 "$work/files/$name")" = "$want" ]; then
    ok "$name downloads and matches SHA256SUMS"
    good="$good $target"
  else
    miss "$name downloads, but does not match SHA256SUMS"
  fi
done

# The archive for this machine, if there is one: only one that matched.
case "$(uname -s) $(uname -m)" in
  "Darwin arm64") mine=aarch64-apple-darwin ;;
  "Linux x86_64") mine=x86_64-unknown-linux-musl ;;
  "Linux aarch64") mine=aarch64-unknown-linux-musl ;;
  *) mine="" ;;
esac
if [ -z "$mine" ]; then
  not_checked "this machine's archive: there is none for $(uname -s) $(uname -m)"
elif [[ " $good " != *" $mine "* ]]; then
  miss "this machine's archive (agent-tale-$version-$mine.tar.gz) could not be tried: it did not download and match"
else
  name="agent-tale-$version-$mine"
  mkdir "$work/unpacked"
  if tar -xzf "$work/files/$name.tar.gz" -C "$work/unpacked" 2> /dev/null &&
    said=$("$work/unpacked/$name/agent-tale" --version 2>&1) && [ "$said" = "agent-tale $version" ]; then
    ok "this machine's archive ($name.tar.gz) unpacks, and agent-tale says '$said'"
  else
    miss "this machine's archive ($name.tar.gz) did not unpack or say 'agent-tale $version' (it said '${said-}')"
  fi
fi

# ─── The image, without sign-in ───

digest=""
code=$(fetch "https://ghcr.io/token?scope=repository:veraich/agent-tale:pull&service=ghcr.io" "$work/token.json")
token=""
[ "$code" = 200 ] && token=$(jq -r '.token // empty' "$work/token.json" 2> /dev/null)
if [ -z "$token" ]; then
  case "$code" in
    401 | 403) miss "the image $image: the registry says denied (HTTP $code). Most likely the package is still private, or the image was never pushed: without sign-in GHCR says DENIED for both" ;;
    *) miss "the image $image: the registry did not answer (HTTP $code)" ;;
  esac
else
  accept="application/vnd.oci.image.index.v1+json, application/vnd.docker.distribution.manifest.list.v2+json"
  # manifest <tag> <out>: the HTTP status; the digest in <out>.digest.
  manifest() {
    local c
    c=$(fetch "https://ghcr.io/v2/veraich/agent-tale/manifests/$1" "$2" \
      --header "Authorization: Bearer $token" --header "Accept: $accept")
    tr -d '\r' < "$2.headers" | sed -n 's/^[Dd]ocker-[Cc]ontent-[Dd]igest: *//p' | tail -n 1 > "$2.digest"
    echo "$c"
  }
  code=$(manifest "$version" "$work/version.json")
  if [ "$code" = 200 ]; then
    digest=$(cat "$work/version.json.digest")
    chips=$(jq -r '[.manifests[]?.platform | select(.os == "linux") | .architecture] | sort | join(" ")' "$work/version.json" 2> /dev/null)
    if [ "$chips" = "amd64 arm64" ]; then
      ok "the image $image:$version answers without sign-in, for both chips (linux/amd64, linux/arm64), digest $digest"
    else
      miss "the image $image:$version answers, but holds '${chips:-no image list}', not linux/amd64 and linux/arm64"
    fi
  else
    miss "the image $image:$version is not there (HTTP $code)"
  fi
  # latest: the same image when this is the highest published release.
  fetch "https://api.github.com/repos/$repo/releases?per_page=100" "$work/releases.json" "${api[@]}" > /dev/null
  decided=$(jq -r '.[]? | select(.draft | not) | .tag_name' "$work/releases.json" 2> /dev/null | "$here/../image/latest.sh" "$version")
  if [ "$decided" = move ]; then
    code=$(manifest latest "$work/latest.json")
    if [ "$code" != 200 ]; then
      miss "$image:latest is not there (HTTP $code); it should be $version, the highest published release"
    elif [ -n "$digest" ] && [ "$(cat "$work/latest.json.digest")" = "$digest" ]; then
      ok "$image:latest is the same image as $version, the highest published release"
    else
      miss "$image:latest is $(cat "$work/latest.json.digest"), not $version's image ($digest), though $version is the highest published release"
    fi
  else
    ok "$image:latest is left alone: $version is not the highest published release (${decided#keep })"
  fi
fi

# Run it, where Docker is: pulled anonymously (an empty Docker config), by the digest checked.
if [ -n "$stand_in" ]; then
  not_checked "the image's agent-tale --version: a stand-in has no image to run"
elif [ -z "$digest" ]; then
  not_checked "the image's agent-tale --version: there is no image to run"
elif ! command -v docker > /dev/null || ! docker info > /dev/null 2>&1; then
  not_checked "the image's agent-tale --version: Docker is not here"
else
  mkdir "$work/docker"
  if said=$(DOCKER_CONFIG="$work/docker" docker run --rm --network none "$image@$digest" agent-tale --version 2>&1) &&
    [ "$said" = "agent-tale $version" ]; then
    ok "the image runs, pulled without sign-in: agent-tale says '$said'"
  else
    miss "the image did not run agent-tale --version: '$said'"
  fi
fi

# ─── Attestations: only when gh is signed in ───

if [ -n "$stand_in" ]; then
  not_checked "GitHub's attestations: a stand-in has none"
elif ! command -v gh > /dev/null || ! gh auth status > /dev/null 2>&1; then
  not_checked "GitHub's attestations for the archives and the image: gh is not signed in"
else
  [ -n "$good" ] || not_checked "the archives' attestations: no archive downloaded and matched"
  for target in $good; do
    name="agent-tale-$version-$target.tar.gz"
    if gh attestation verify "$work/files/$name" --repo "$repo" \
      --signer-workflow "$repo/.github/workflows/release.yml" --source-ref refs/heads/main \
      --deny-self-hosted-runners > /dev/null 2>&1; then
      ok "$name: GitHub's attestation says the release workflow built it, from main"
    else
      miss "$name: no attestation by the release workflow, from main"
    fi
  done
  if [ -n "$digest" ]; then
    if gh attestation verify "oci://$image@$digest" --repo "$repo" \
      --signer-workflow "$repo/.github/workflows/image.yml" --source-ref refs/heads/main \
      --deny-self-hosted-runners > /dev/null 2>&1; then
      ok "the image: GitHub's attestation says the image workflow built it, from main"
    else
      miss "the image: no attestation by the image workflow, from main"
    fi
  else
    not_checked "the image's attestation: there is no image to check"
  fi
fi

echo
if [ "$missing" -gt 0 ]; then
  echo "Agent-Tale $version is not complete: $missing missing$([ "$unchecked" -gt 0 ] && echo ", $unchecked not checked")."
  exit 1
fi
if [ "$unchecked" -gt 0 ]; then
  echo "Agent-Tale $version: nothing missing, but $unchecked not checked (above): that is not the same as ok."
else
  echo "Agent-Tale $version is complete."
fi
