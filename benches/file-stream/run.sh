#!/bin/bash
set -euo pipefail
src=$(cd "$(dirname "$0")" && pwd);source "$src/../../tools/env.sh"
old=$(realpath "${1:?previous velc release directory}");new=$(realpath "${2:?candidate release directory}");out=$(realpath "${3:?empty results directory}")
test -d "$out";cd "$out";test -z "$(ls -A)"
"$MUSL_PREFIX/bin/musl-gcc" -std=c11 -O2 -Wall -Wextra -Werror -c "$src/bench.c" -o bench.o
ld -static -z noexecstack "$old/crt1.o" bench.o "$old/libvelc.a" -o before
ld -static -z noexecstack "$new/crt1.o" bench.o "$new/libvelc.a" -o after
cp after after-control
"$MUSL_PREFIX/bin/musl-gcc" -static -no-pie bench.o -o reference-musl
"${CC:-cc}" -static -no-pie bench.o -o reference-glibc
for f in before after after-control reference-musl reference-glibc;do ! readelf -lWd "$f"|grep -Eq 'INTERP|NEEDED';done
python3 "$src/run.py"
