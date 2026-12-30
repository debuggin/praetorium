#!/bin/bash
# Prints one JSON as windows.ps1 does: the programs that run and who holds the conversations of Codex and Antigravity open.
# Written from Apple's descriptions of ps and lsof; it has run on Linux, whose ps and lsof know the same words, and on no
# Mac yet. With a folder it is what launchd starts: it answers there when praetorium in its container has asked since the
# last answer, and ends at once when not.
LC_ALL=C
export LC_ALL

# As in scan::root_of. Only the .git file of a worktree points elsewhere.
repository() {
  local dir=$1 link
  while [[ $dir == /* ]]; do
    dir=${dir%/}
    if [[ -d $dir/.git ]]; then
      printf '%s' "${dir:-/}"
      return
    elif [[ -f $dir/.git ]] && link=$(iconv -f UTF-8 -t UTF-8 < "$dir/.git" 2>/dev/null); then
      if [[ $link =~ ^gitdir:[[:space:]]*(.+)$ ]]; then
        link=${BASH_REMATCH[1]}/
        [[ $link == /* ]] || link=$dir/$link
        if [[ $link == */.git/* ]]; then dir=${link%/.git/*}; fi
      fi
      printf '%s' "${dir:-/}"
      return
    fi
    [[ -n $dir ]] || return
    dir=${dir%/*}
    dir=${dir:-/}
  done
}

if [ $# -gt 0 ]; then
  cd "$1" || exit 1
  if [ -e folders ]; then
    while IFS= read -r -d '' folder; do
      repository "$folder"
      printf '\0'
    done < folders > new.roots && rm folders && mv new.roots roots
  fi
  [ -e asked ] || exit 0
  if [ -e programs.json ] && [ ! asked -nt programs.json ]; then exit 0; fi
  # Whole under another name first, so that nobody reads half of it.
  "$0" > new.json && mv new.json programs.json
  exit
fi

now=$(date +%s)
threads=$(getconf _NPROCESSORS_ONLN)
{
  # In UTC the start is a date that awk can count from: "Mon Dec 28 21:50:06 2026".
  TZ=UTC0 ps -A -o pid= -o ppid= -o lstart= -o time= -o rss= -o comm=
  echo open
  find "$HOME"/.codex*/sessions "$HOME"/.gemini/antigravity*/conversations \
    -type f \( -name '*.jsonl' -o -name '*.db*' \) -mtime -3 -exec lsof -F pn -- {} + 2>/dev/null
} | awk -v now="$now" -v threads="$threads" '
  function text(of) { gsub(/[[:cntrl:]]/, " ", of); gsub(/["\\]/, "\\\\&", of); return "\"" of "\"" }
  # [[days-]hours:]minutes:seconds
  function seconds(of,  days, parts, n, i, sum) {
    if (split(of, days, "-") > 1) of = days[2]
    else days[1] = 0
    n = split(of, parts, ":")
    for (i = 1; i <= n; i++) sum = sum * 60 + parts[i]
    return days[1] * 86400 + sum
  }
  # Seconds since 1970. A year is counted from March, so that a leap day is its last.
  function began(month, day, clock, year,  parts) {
    month = (index("JanFebMarAprMayJunJulAugSepOctNovDec", month) + 2) / 3
    if (month < 3) { month += 12; year-- }
    day += 365 * year + int(year / 4) - int(year / 100) + int(year / 400) + int((153 * month - 457) / 5) - 719469
    split(clock, parts, ":")
    return ((day * 24 + parts[1]) * 60 + parts[2]) * 60 + parts[3]
  }
  BEGIN { printf "{\"at\":%.0f,\"programs\":[", now * 1000 }
  $0 == "open" && !open { open = 1; printf "],\"open\":["; next }
  !open {
    name = $0
    for (i = 1; i <= 9; i++) sub(/^ *[^ ]+ +/, "", name)
    sub(/ +$/, "", name); sub(/.*\//, "", name)
    printf "%s{\"id\":%d,\"parent\":%d,\"started\":%.0f,\"command\":%s,\"cpu\":%.0f,\"memory\":%.0f}", (some++ ? "," : ""), $1, $2, began($4, $5, $6, $7), text(name), seconds($8) * 1000, $9 * 1024
  }
  open && /^p/ { id = substr($0, 2) }
  open && /^n/ {
    # What is new in a database stands beside it.
    file = substr($0, 2); sub(/.*\//, "", file); sub(/-(wal|shm)$/, "", file)
    if (!seen[file, id]++) printf "%s{\"file\":%s,\"id\":%d}", (held++ ? "," : ""), text(file), id
  }
  END { printf "],\"machine\":{\"threads\":%d}}\n", threads }
'
