#!/bin/sh
# sh build.sh COMMIT (all 40 characters). PRAETORIUM_REMOTE may also name a clone by its whole path.
set -eu
REMOTE=${PRAETORIUM_REMOTE:-https://github.com/debuggin/praetorium.git}
COMMIT=${1:?give the commit to build}
case $COMMIT in *[!0-9a-f]*) WHOLE=no ;; *) WHOLE=yes ;; esac
if [ "$WHOLE" = no ] || [ "${#COMMIT}" -ne 40 ]; then
  echo "build: give all 40 characters of the commit" >&2
  exit 2
fi
IMAGE=praetorium:$(printf '%s' "$COMMIT" | cut -c1-12)
if docker image inspect "$IMAGE" >/dev/null 2>&1; then
  echo "build: $IMAGE is there already" >&2
  exit 1
fi
SOURCE=$(mktemp -d)
trap 'rm -rf -- "$SOURCE"' EXIT
trap 'exit 1' INT TERM
git init -q --bare "$SOURCE"
git -C "$SOURCE" fetch -q --depth 2 "$REMOTE" "$COMMIT"
# The browser tests compare the pages with those of the first parent. Only the two trees go to Docker.
git -C "$SOURCE" read-tree "$COMMIT"
git -C "$SOURCE" --work-tree=. read-tree --prefix=before/ui/ "$COMMIT^:ui"
TREE=$(git -C "$SOURCE" write-tree)
git -C "$SOURCE" -c core.autocrlf=false -c core.eol=lf archive -o "$SOURCE/source.tar" "$TREE"
docker build --progress=plain -f deploy/Dockerfile --build-arg "PRAETORIUM_COMMIT=$COMMIT" -t "$IMAGE" - \
  < "$SOURCE/source.tar"
echo "build: $IMAGE"
