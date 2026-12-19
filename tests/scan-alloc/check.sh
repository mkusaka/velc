#!/usr/bin/env bash
set -euo pipefail
root=$(cd "$(dirname "$0")/../.." && pwd)
here="$root/tests/scan-alloc"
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
grep -Fq 'libvelc.a(scan.o)' own.map
test -z "$(nm -u own)"
readelf -lW dyn | grep -F "Requesting program interpreter: $VELC_OUT/libc.so]" >/dev/null
for p in ref own dyn; do timeout 10 "./$p" >"$p.out";done
cmp ref.out own.out;cmp ref.out dyn.out
bash "$sdk" --velc-dynamic "${flags[@]}" -c "$here/partial.c" -o partial.o
"$musl/bin/musl-gcc" -static -no-pie partial.o -o partial-ref
bash "$sdk" partial.o -o partial-own
bash "$sdk" --velc-dynamic partial.o -o partial-dyn
for named in partial-ref partial-own partial-dyn; do timeout 10 "./$named"; done
echo 'PASS allocated %mc short EOF: unchanged destination and sentinel, true EOF and one-byte FILE position'
bash "$sdk" "${flags[@]}" -Wl,--wrap=malloc,--wrap=realloc,--wrap=free "$here/fault.c" -o fault
timeout 10 ./fault
echo 'PASS narrow scanf allocation: native shared FILE/string paths, width and suppression, ownership and ENOMEM rollback'
