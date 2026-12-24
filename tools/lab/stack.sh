#!/usr/bin/env bash
# usage: stack.sh [COUNT]   needs the SDK that unit.sh made
source "$(dirname -- "${BASH_SOURCE[0]}")/vm.sh"
bash "$root/tools/lab/push.sh" tree
guest "count=${1:-45}" <<'E'
set -eu
lab=$PWD d=$(mktemp -d); trap 'rm -rf -- "$d"' EXIT
cd "$d"
"$lab/ref/musl-prefix/bin/musl-gcc" -w -O1 -fno-builtin -c "$lab/tree/tools/lab/stack.c" -o s.o
"$lab/ref/musl-prefix/bin/musl-gcc" -static s.o -o musl
"$lab/sdk/bin/velc-cc" -static s.o -o velc
for x in musl velc; do timeout 60 "./$x" </dev/null >"$x.txt"; done
paste -d' ' musl.txt velc.txt | awk '{printf "%-18s %7d %7d %+7d\n", $1, $2, $4, $4 - $2}' | sort -k4 -n -r | head -n "$count"
E
