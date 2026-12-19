#!/usr/bin/env bash
set -euo pipefail
root=$(cd "$(dirname "$0")/../.." && pwd)
here="$root/tests/wide-scan-alloc"
export VELC_OUT=$(realpath "$1")
musl=$(realpath "$2")
out=$(mktemp -d);trap 'rm -rf "$out"' EXIT
cd "$out"
sdk="$root/tools/velc-cc"
flags=(-std=c11 -O2 -Wall -Wextra -Werror -Wno-format)
bash "$sdk" --velc-dynamic "${flags[@]}" -c "$here/fixture.c" -o pair.o
"$musl/bin/musl-gcc" -static -no-pie pair.o -o ref
bash "$sdk" pair.o -Wl,-Map=own.map -o own
bash "$sdk" --velc-dynamic pair.o -o dyn
grep -Fq 'libvelc.a(stdio.o)' own.map
test -z "$(nm -u own)"
readelf -lW dyn | grep -F "Requesting program interpreter: $VELC_OUT/libc.so]" >/dev/null
for p in ref own dyn; do timeout 10 "./$p" >"$p.out";done
cmp ref.out own.out;cmp ref.out dyn.out
bash "$sdk" "${flags[@]}" -Wl,--wrap=malloc,--wrap=realloc,--wrap=free "$here/fault.c" -o fault
timeout 10 ./fault
echo 'PASS native wide-format allocation for char and wchar destinations: native shared FILE/string paths, width and suppression, ownership and ENOMEM rollback'
