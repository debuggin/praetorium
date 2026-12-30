#!/bin/bash
# Exercise run.sh with WSL's paths and inspect the arguments it would give Docker.
set -eu
HOME=/nonexistent
unset PRAETORIUM_HOME PRAETORIUM_PUBLISH PRAETORIUM_NAME PRAETORIUM_PORT
uname() { if [[ $1 == -s ]]; then echo Linux; else echo microsoft; fi; }
id() { echo 1000; }
function [ {
  case "$1 $2" in
    '-d /run/WSL'|'-d /certs') return 0 ;;
    '-d /run/wsl/virtiofs') [[ $drive == virtiofs ]] ;;
    '-f '*/Windows/System32/WindowsPowerShell/v1.0/powershell.exe) return 0 ;;
    *) builtin [ "$@" ;;
  esac
}
docker() {
  case $1 in
    inspect) echo "${health:-healthy}" ;;
    wait) echo 0 ;;
    logs) echo /certs ;;
    run) if [[ $3 == --network ]]; then echo settings; else printf '%s\n' "$@"; fi ;;
  esac
}
stat() { case $certs in virtiofs) echo fuse ;; 9p) echo v9fs ;; *) echo "$certs" ;; esac; }
findmnt() { [[ $* == '-n -o FSTYPE -T /certs' ]] && echo "$certs"; }
launch() ( drive=$1 certs=$2; . deploy/run.sh test-image )

for fs in 9p virtiofs; do
  args=$(launch "$fs" ext4)
  [[ $args == *'/run/WSL:/run/WSL:ro'* && $args == *'dst=/windows/System32,readonly'* && $args == *'src=/certs,'* ]]
  if [[ $fs == virtiofs ]]; then
    [[ $args == *'/run/wsl/virtiofs:/run/wsl/virtiofs:ro'* ]] || { echo "Missing read-only virtiofs mapping" >&2; exit 1; }
  else
    [[ $args != *'/run/wsl/virtiofs'* ]]
  fi
  if error=$(launch "$fs" "$fs" 2>&1); then
    echo "Allowed certificates on $fs" >&2
    exit 1
  fi
  [[ $error == 'Keep the certificate and key on the Linux filesystem.' ]]
  echo "$fs passed"
done

[[ $(launch virtiofs fuse) == *'src=/certs,'* ]]
if error=$(health=unhealthy launch virtiofs ext4 2>&1); then
  echo "Reported an unhealthy container as ready" >&2
  exit 1
fi
[[ $error == *'is unhealthy.'* && $error != *'Open http'* ]]
