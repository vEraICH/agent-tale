#!/usr/bin/env bash
# Build the container image for one chip (rust-08d) from a release's own Linux archive. Run by
# .github/workflows/image.yml, on that chip's runner, and by its tests.
#
#   tools/image/build.sh <folder> <version> <arch> <image tag> <out file>
#
#   folder    holds agent-tale-<version>-<target>.tar.gz and the release's SHA256SUMS
#   arch      amd64 (x86_64-unknown-linux-musl) or arm64 (aarch64-unknown-linux-musl)
#   out file  where the built image is saved (`docker save`), to hand on
#
# Before anything is unpacked, the archive is checked against SHA256SUMS. The image is built
# FROM scratch with tools/image/Dockerfile and pulls nothing. Its labels name the version and the
# commit the archive's README says it was built from. Its time is the archive's own (the
# commit's, as pack.sh sets it), so the same archive makes the same image.
set -euo pipefail

fail() {
  echo "::error title=Image refused::$*"
  echo "build.sh: $*" >&2
  exit 1
}

if [ "$#" -ne 5 ]; then
  echo "usage: tools/image/build.sh <folder> <version> <arch> <image tag> <out file>" >&2
  exit 2
fi
folder=$1
version=$2
arch=$3
tag=$4
out=$5
here=$(cd "$(dirname "$0")" && pwd)

[[ "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] ||
  fail "the version must be three numbers with dots, such as 0.2.0, not '$version'"
case "$arch" in
  amd64) target=x86_64-unknown-linux-musl ;;
  arm64) target=aarch64-unknown-linux-musl ;;
  *) fail "the arch must be amd64 or arm64, not '$arch'" ;;
esac
[[ "$tag" =~ ^[a-z0-9./:_-]+$ ]] || fail "'$tag' is not an image tag"
name="agent-tale-$version-$target"
archive="$folder/$name.tar.gz"
[ -f "$archive" ] || fail "$archive is missing"
[ -f "$folder/SHA256SUMS" ] || fail "$folder/SHA256SUMS is missing"

# The checksum first: only the line for this archive, and it must be there.
line=$(grep -E "^[0-9a-f]{64}  $name\.tar\.gz$" "$folder/SHA256SUMS") ||
  fail "SHA256SUMS has no line for $name.tar.gz"
if command -v sha256sum > /dev/null; then
  (cd "$folder" && printf '%s\n' "$line" | sha256sum -c - > /dev/null) ||
    fail "$name.tar.gz does not match SHA256SUMS"
else
  (cd "$folder" && printf '%s\n' "$line" | shasum -a 256 -c - > /dev/null) ||
    fail "$name.tar.gz does not match SHA256SUMS"
fi
echo "build.sh: $name.tar.gz matches SHA256SUMS"

context=$(mktemp -d)
trap 'rm -rf "$context"' EXIT
tar -xzf "$archive" -C "$context"
listed=$(cd "$context" && find . -mindepth 1 | LC_ALL=C sort | tr '\n' ' ')
[ "$listed" = "./$name ./$name/LICENSE ./$name/README ./$name/agent-tale ./$name/agent-tale-mcp " ] ||
  fail "the archive holds '$listed', not the two programs, LICENSE and README"
revision=$(sed -n 's/^.* from commit \([0-9a-f]\{40\}\) of$/\1/p' "$context/$name/README")
[[ "$revision" =~ ^[0-9a-f]{40}$ ]] || fail "the archive's README names no commit"
if stat -c %Y "$context/$name/LICENSE" > /dev/null 2>&1; then
  epoch=$(stat -c %Y "$context/$name/LICENSE")
else
  epoch=$(stat -f %m "$context/$name/LICENSE")
fi
# The image's tree, every folder and file at the archive's time.
root="$context/image/rootfs"
mkdir -p "$root/usr/local/bin"
# The working folder, for a mounted journal: copied in as the image's user's, mode 755 (rust-08f).
mkdir -p "$context/image/journal/journal"
chmod 755 "$context/image/journal" "$context/image/journal/journal"
cp -p "$context/$name/agent-tale" "$context/$name/agent-tale-mcp" "$root/usr/local/bin/"
cp -p "$context/$name/LICENSE" "$root/LICENSE"
cp "$here/Dockerfile" "$context/image/"
if touch -h -d "@$epoch" "$root" 2> /dev/null; then
  find "$root" "$context/image/journal" -exec touch -h -d "@$epoch" {} +
else
  stamp=$(date -u -r "$epoch" +%Y-%m-%dT%H:%M:%SZ)
  find "$root" "$context/image/journal" -exec touch -h -d "$stamp" {} +
fi

echo "build.sh: building $tag for linux/$arch, version $version, commit $revision"
# No cache: the image comes from these files alone. No provenance or SBOM of BuildKit's own:
# they hold the build's time, and GitHub's attestation says where the image was built.
docker build --quiet --no-cache --provenance=false --sbom=false --network none --platform "linux/$arch" \
  --build-arg "VERSION=$version" --build-arg "REVISION=$revision" \
  --build-arg "SOURCE_DATE_EPOCH=$epoch" \
  -t "$tag" "$context/image" > /dev/null
mkdir -p "$(dirname "$out")"
docker save -o "$out" "$tag"
echo "build.sh: $tag is $(docker image inspect --format '{{.Id}}' "$tag"), saved as $out"
