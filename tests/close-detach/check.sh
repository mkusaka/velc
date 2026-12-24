#!/usr/bin/env bash
set -euo pipefail
root=$(cd "$(dirname "$0")/../.." && pwd)
export VELC_OUT=$(realpath "$1")
musl=$(realpath "$2")
out=$(mktemp -d);trap 'rm -rf "$out"' EXIT
cd "$out"
sdk="$root/tools/velc-cc"
bash "$sdk" --velc-dynamic -std=c11 -O2 -Wall -Wextra -Werror -c "$root/tests/close-detach/fixture.c" -o pair.o
"$musl/bin/musl-gcc" -static -no-pie pair.o -o ref
bash "$sdk" pair.o -Wl,-Map=own.map -o own
bash "$sdk" --velc-dynamic pair.o -o dyn
grep -Fq 'libvelc.a(stdio.o)' own.map
test -z "$(nm -u own)"
readelf -lW dyn | grep -F "Requesting program interpreter: $VELC_OUT/libc.so]" >/dev/null
for p in ref own dyn; do timeout 10 "./$p" >"$p.out";done
cmp ref.out own.out;cmp ref.out dyn.out
cat own.out
