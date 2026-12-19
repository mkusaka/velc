#!/usr/bin/env bash
# Only source acquisition uses HTTPS. The SQLite runtime gate is offline.
set -euo pipefail
source "$(dirname -- "${BASH_SOURCE[0]}")/env.sh"
version=3500400
mkdir -p "$VELC_REFS"
dir="$VELC_REFS/sqlite-amalgamation-$version"
check() {
 (cd "$1"; sha256sum -c --quiet <<'PINS'
e3f5d6901e7492af4a1fc8c4d745cae84c264942524c3fbfc02b82a5ca8818c8  sqlite3.c
abd1514e0351f79393d1be882830afdb40a8099e8257f311f0bfdf8486f11bea  sqlite3.h
PINS
 )
}
check_shell() {
 (cd "$1"; sha256sum -c --quiet <<'PINS'
c446ff8f3109335ce6d0731b6f7d65e57f1d1747c9bfc8b18b50db8f48cd253a  shell.c
9a91de0d5e5ccc04ec59041275c67972d6f8894f7543a10033e387b69987beb5  sqlite3ext.h
PINS
 )
}
if [[ -d $dir ]]; then
 check "$dir"
 if [[ -f $dir/shell.c && -f $dir/sqlite3ext.h ]]; then check_shell "$dir"; exit; fi
fi
tmp=$(mktemp -d "$VELC_REFS/sqlite-source.XXXXXXXX")
trap 'rm -rf -- "$tmp"' EXIT
curl -fsSL --retry 2 --connect-timeout 20 --max-time 120 "https://sqlite.org/2025/sqlite-amalgamation-$version.zip" >"$tmp/dist.zip"
(cd "$tmp"; printf '%s  dist.zip\n' 1d3049dd0f830a025a53105fc79fd2ab9431aea99e137809d064d8ee8356b032 | sha256sum -c --quiet; unzip -q dist.zip '*/sqlite3.c' '*/sqlite3.h' '*/shell.c' '*/sqlite3ext.h')
staged="$tmp/${dir##*/}"
check "$staged"
check_shell "$staged"
mkdir -p "$dir"
for f in sqlite3.c sqlite3.h shell.c sqlite3ext.h; do
 ln -- "$staged/$f" "$dir/$f" 2>/dev/null || cmp -s "$staged/$f" "$dir/$f"
done
