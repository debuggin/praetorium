#!/bin/sh
# sh run.sh praetorium:TAG [VOLUME] on the Docker host; sh run.sh remove takes it away again, but for its data
set -eu
IMAGE=${1:?give the image as build.sh named it, or remove}
VOLUME=${2:-praetorium-data}
PORT=${PRAETORIUM_PORT:-8790}
NAME=${PRAETORIUM_NAME:-praetorium}
case $VOLUME in *[!a-zA-Z0-9_.-]*) echo "Give a named volume" >&2; exit 2 ;; esac
case $PORT in *[!0-9]*|0*) exit 2 ;; esac
os=$(uname -s)
# Run the same script as the WSL user whose Linux apps will answer. The Windows record root and the filter go as paths.
case $os in
  MINGW*|MSYS*)
    PRAETORIUM_HOME=$(cygpath -w "${PRAETORIUM_HOME:-$HOME}") PRAETORIUM_FILTER=$(cygpath -aw "$(dirname "$0")/seccomp.json") \
      WSLENV=PRAETORIUM_HOME/p:PRAETORIUM_FILTER/p \
      exec wsl.exe -e env "PRAETORIUM_NAME=$NAME" "PRAETORIUM_PORT=$PORT" \
      ${PRAETORIUM_PUBLISH+"PRAETORIUM_PUBLISH=$PRAETORIUM_PUBLISH"} sh -s -- "$IMAGE" "$VOLUME" < "$0" ;;
esac
# On a Mac no container sees the programs. There launchd starts a script of ours for this user every ten seconds, the
# shortest time it allows; the script answers in this folder when praetorium has asked, and else ends at once.
LABEL=local.$NAME
ANSWERS="$HOME/Library/Application Support/$NAME"
ENTRY=$HOME/Library/LaunchAgents/$LABEL.plist
if [ "$IMAGE" = remove ]; then
  docker rm -f "$NAME"
  if [ "$os" = Darwin ]; then
    launchctl bootout "gui/$(id -u)/$LABEL" 2>/dev/null || true
    rm -f -- "$ENTRY" "$ANSWERS/programs.sh" "$ANSWERS/programs.json" "$ANSWERS/new.json" "$ANSWERS/asked"
    rmdir -- "$ANSWERS" 2>/dev/null || true
    echo "The launchd entry $LABEL is gone, and what it wrote."
  fi
  echo "The container $NAME is gone. Its data stays in the volume $VOLUME."
  exit
fi
docker image inspect "$IMAGE" >/dev/null
set -- -d --name "$NAME" --restart unless-stopped -v "$VOLUME:/data" -e "PRAETORIUM_PORT=$PORT"
case $os in
  Darwin)
    system=macos
    mkdir -p "$ANSWERS" "${ENTRY%/*}"
    cp "$(dirname "$0")/../src/programs/macos.sh" "$ANSWERS/programs.sh"
    chmod 755 "$ANSWERS/programs.sh"
    cat > "$ENTRY" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
  <key>Label</key><string>$LABEL</string>
  <key>ProgramArguments</key><array><string>$ANSWERS/programs.sh</string><string>$ANSWERS</string></array>
  <key>StartInterval</key><integer>10</integer>
  <key>ProcessType</key><string>Background</string>
</dict></plist>
EOF
    launchctl bootout "gui/$(id -u)/$LABEL" 2>/dev/null || true
    launchctl bootstrap "gui/$(id -u)" "$ENTRY"
    echo "launchd starts $ANSWERS/programs.sh every ten seconds. sh deploy/run.sh remove takes it out again."
    set -- "$@" --mount "type=bind,src=$ANSWERS,dst=/programs"
    : "${PRAETORIUM_PUBLISH=$(ifconfig | awk '$1 == "inet" && $2 !~ /^127\./ {print $2}')}"
    ;;
  Linux)
    # sudo can reach Docker, but the apps must still renew sign-ins as the caller.
    user=$(id -u):$(id -g)
    if [ "$(id -u)" = 0 ]; then
      if [ -n "${SUDO_UID:-}" ]; then
        HOME=$(getent passwd "$SUDO_UID" | cut -d: -f6)
        : "${HOME:?No home for the user who ran sudo}"
        user=$SUDO_UID:$SUDO_GID
      else
        user=$(stat -c %u:%g "$HOME")
      fi
    fi
    engine=$(docker info --format '{{.OperatingSystem}} {{.SecurityOptions}}')
    # Where Docker runs without root rights, its containers' root is the caller, and every other number is a stranger.
    case $engine in *name=rootless*) user=0:0 ;; esac
    set -- "$@" --user "$user"
    case $(uname -r) in
      *microsoft*) system=windows ;;
      *)
        system=linux
        # The programs beside a container of Docker Desktop are those of its own machine. Without them the page says so.
        case $engine in "Docker Desktop"*) ;; *) set -- "$@" --pid=host ;; esac ;;
    esac ;;
  *) exit 2 ;;
esac

# Read the settings in the named volume as the same user. A bind of a single file would keep the old
# certificate after a renewal by rename, so mount its folder read-only, away from the image's own paths.
folders=
if docker volume inspect "$VOLUME" >/dev/null 2>&1; then
  read_settings=$(docker run -d --network none --name "$NAME-settings" --user "${user:-1000:1000}" \
    -v "$VOLUME:/data:ro" "$IMAGE" docker-https)
  result=$(docker wait "$read_settings")
  folders=$(docker logs "$read_settings")
  docker rm "$read_settings" >/dev/null
  [ "$result" = 0 ] || exit 2
fi
while IFS= read -r dir; do
  [ -n "$dir" ] || continue
  [ "$os" = Linux ] || { echo "HTTPS files need a Linux Docker host." >&2; exit 2; }
  [ -d "$dir" ] || continue
  # stat calls virtiofs "fuse". Ask for the mount type so other FUSE folders still work.
  case $(findmnt -n -o FSTYPE -T "$dir") in
    v9fs|9p|drvfs|virtiofs|'') echo "Keep the certificate and key on the Linux filesystem." >&2; exit 2 ;;
  esac
  set -- "$@" --mount "type=bind,src=$dir,dst=/run/praetorium-https$dir,readonly,bind-recursive=disabled"
done <<EOF
$folders
EOF

# Engine can share the host's loopback, including the tools on it. On a bridge, forward loopback and the LAN
# to separate listeners so that only the former can change settings, even if Docker gives both the same source IP.
if [ "${PRAETORIUM_PUBLISH+set}" ]; then
  if [ "$os" != Darwin ]; then set -- "$@" --add-host host.docker.internal:host-gateway; fi
  set -- "$@" --add-host praetorium-host:host-gateway -e "PRAETORIUM_PUBLISH=$PRAETORIUM_PUBLISH" \
    -p "127.0.0.1:$PORT:$((PORT+1))"
  for ip in $PRAETORIUM_PUBLISH; do
    set -- "$@" -p "$ip:$PORT:$PORT"
  done
else
  set -- "$@" --network host
fi

ROOT=${PRAETORIUM_HOME:-$HOME}
if [ "$system" = windows ]; then
  # Who runs on Windows is asked by Windows' own PowerShell. WSL starts it from the container when that has the folder of the
  # programs, WSL's sockets, and leave to open one of their kind. What is missing here is said in the log and on the page.
  while read -r _ place _; do
    [ -f "$place/Windows/System32/WindowsPowerShell/v1.0/powershell.exe" ] || continue
    set -- "$@" --mount "type=bind,src=$place/Windows/System32,dst=/windows/System32,readonly"
    break
  done < /proc/mounts
  # WSL replaces its sockets and the links that map virtiofs tags to Windows paths on restart.
  for dir in /run/WSL /run/wsl/virtiofs; do
    if [ -d "$dir" ]; then set -- "$@" -v "$dir:$dir:ro"; fi
  done
  FILTER=${PRAETORIUM_FILTER:-$(dirname "$0")/seccomp.json}
  if [ -f "$FILTER" ]; then set -- "$@" --security-opt "seccomp=$FILTER"; fi
  set -- "$@" -e PRAETORIUM_APPS=/apps
  for dir in "$HOME"/.claude "$HOME"/.claude[0-9]* "$HOME"/.codex "$HOME"/.codex[0-9]* "$HOME"/.gemini; do
    [ -d "$dir" ] && [ ! -L "$dir" ] || continue
    set -- "$@" --mount "type=bind,src=$dir,dst=/apps/${dir##*/}"
  done
  # The default Claude account keeps the settings used by auth status beside its folder.
  if [ -f "$HOME/.claude.json" ] && [ ! -L "$HOME/.claude.json" ]; then
    set -- "$@" --mount "type=bind,src=$HOME/.claude.json,dst=/apps/.claude.json,readonly"
  fi
  for app in claude codex agy; do
    file=$HOME/.local/bin/$app
    [ -x "$file" ] || continue
    set -- "$@" --mount "type=bind,src=$file,dst=/usr/local/bin/$app,readonly"
  done
  # With only the WSL home, the app mounts above already contain the records.
  if [ "$ROOT" = "$HOME" ]; then ROOT=/nonexistent; fi
  if [ -f "$ROOT/.claude.json" ] && [ ! -L "$ROOT/.claude.json" ]; then
    set -- "$@" --mount "type=bind,src=$ROOT/.claude.json,dst=/records/.claude.json,readonly"
  fi
  # agy only answers for .gemini. Numbered folders supply records alone.
  for root in "$HOME" "$ROOT"; do
    if [ "$root" = "$HOME" ]; then dest=/apps; else dest=/records; fi
    for dir in "$root"/.gemini[0-9]*/antigravity*; do
      [ -d "$dir" ] && [ ! -L "$dir" ] && [ ! -L "${dir%/*}" ] || continue
      set -- "$@" --mount "type=bind,src=$dir,dst=$dest/${dir#"$root"/},readonly"
    done
  done
fi
for dir in "$ROOT"/.claude* "$ROOT"/.config/claude "$ROOT"/.codex* "$ROOT"/.gemini/antigravity*; do
  [ -d "$dir" ] && [ ! -L "$dir" ] || continue
  [ -d "$dir/projects" ] || [ -d "$dir/sessions" ] || [ -d "$dir/archived_sessions" ] ||
    [ -d "$dir/conversations" ] || [ -f "$dir/conversation_summaries.db" ] || continue
  set -- "$@" --mount "type=bind,src=$dir,dst=/records/${dir#"$ROOT"/},readonly"
done
docker run "$@" -e "PRAETORIUM_CONTAINER=$system" "$IMAGE"
while :; do
  status=$(docker inspect --format '{{if eq .State.Status "running"}}{{.State.Health.Status}}{{else}}{{.State.Status}}{{end}}' "$NAME")
  case $status in
    healthy) break ;;
    starting) sleep 5 ;;
    *) echo "$NAME is $status. See docker logs $NAME" >&2; exit 1 ;;
  esac
done
if [ -z "$folders" ]; then echo "Open http://127.0.0.1:$PORT"; fi
echo "Follow the log with docker logs -f $NAME"
