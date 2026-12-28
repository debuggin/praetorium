#!/bin/sh
# sh run.sh officina:TAG [VOLUME] on the Docker host
set -eu
IMAGE=${1:?give the image as build.sh named it}
VOLUME=${2:-officina-data}
PORT=${OFFICINA_PORT:-8790}
NAME=${OFFICINA_NAME:-officina}
ROOT=${OFFICINA_HOME:-$HOME}
case $VOLUME in *[!a-zA-Z0-9_.-]*) echo "Give a named volume" >&2; exit 2 ;; esac
case $PORT in *[!0-9]*|0*) exit 2 ;; esac
docker image inspect "$IMAGE" >/dev/null
set -- -d --name "$NAME" --restart unless-stopped -v "$VOLUME:/data" -e "OFFICINA_PORT=$PORT"

os=$(uname -s)
case $os in
  MINGW*|MSYS*) system=windows ;;
  Darwin)
    system=macos
    : "${OFFICINA_PUBLISH=$(ifconfig | awk '$1 == "inet" && $2 !~ /^127\./ {print $2}')}"
    ;;
  Linux)
    set -- "$@" --user "$(id -u):$(id -g)"
    case $(uname -r) in
      *microsoft*) system=windows ;;
      *) system=linux; set -- "$@" --pid=host ;;
    esac ;;
  *) exit 2 ;;
esac

# Engine can share the host's loopback, including the tools on it. On a bridge, forward loopback and the LAN
# to separate listeners so that only the former can change settings, even if Docker gives both the same source IP.
if [ "${OFFICINA_PUBLISH+set}" ]; then
  if [ "$os" != Darwin ]; then set -- "$@" --add-host host.docker.internal:host-gateway; fi
  set -- "$@" --add-host officina-host:host-gateway -e "OFFICINA_PUBLISH=$OFFICINA_PUBLISH" \
    -p "127.0.0.1:$PORT:$((PORT+1))"
  for ip in $OFFICINA_PUBLISH; do
    set -- "$@" -p "$ip:$PORT:$PORT"
  done
else
  set -- "$@" --network host
fi

for dir in "$ROOT"/.claude* "$ROOT"/.config/claude "$ROOT"/.codex* "$ROOT"/.gemini/antigravity*; do
  [ -d "$dir" ] && [ ! -L "$dir" ] || continue
  [ -d "$dir/projects" ] || [ -d "$dir/sessions" ] || [ -d "$dir/archived_sessions" ] ||
    [ -d "$dir/conversations" ] || [ -f "$dir/conversation_summaries.db" ] || continue
  source=$dir
  case $os in
    MINGW*|MSYS*) source=/mnt$(cygpath -u "$dir") ;;
  esac
  set -- "$@" --mount "type=bind,src=$source,dst=/records/${dir#"$ROOT"/},readonly"
done
MSYS_NO_PATHCONV=1 docker run "$@" -e "OFFICINA_CONTAINER=$system" "$IMAGE"
