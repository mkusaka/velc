#!/usr/bin/env bash
set -euo pipefail
root=$(cd "$(dirname "$0")/../.." && pwd)
export VELC_OUT=$(realpath "$1")
musl=$(realpath "$2")
d=$(mktemp -d);trap 'rm -rf "$d"' EXIT
cd "$d"
sdk="$root/tools/velc-cc"
bash "$sdk" --velc-dynamic -std=c11 -O2 -Wall -Wextra -Werror -c "$root/tests/scan-count/fixture.c" -o pair.o
"$musl/bin/musl-gcc" -static -no-pie pair.o -o ref
bash "$sdk" pair.o -Wl,-Map=own.map -o own
bash "$sdk" --velc-dynamic pair.o -o dyn
grep -Fq 'libvelc.a(stdio.o)' own.map
test -z "$(nm -u own)"
readelf -lW dyn | grep -F "Requesting program interpreter: $VELC_OUT/libc.so]" >/dev/null
for p in ref own dyn;do timeout 10 env -i LC_ALL=C "./$p" >"$p.out";done
printf '0:2,5,8,10\n1:2,5,8,10\n2:5,8,12,14\n'|cmp - ref.out
cmp ref.out own.out;cmp ref.out dyn.out
echo 'PASS scanf %n guarded field widths and UTF-8 source units'
