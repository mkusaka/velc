#!/usr/bin/env bash
set -euo pipefail
here=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
root=$(cd -- "$here/../.." && pwd)
core=$(realpath "${1:?candidate artifacts}"); musl=$(realpath "${2:?pinned musl}")
out=$(mktemp -d); trap 'rm -rf -- "$out"' EXIT
export VELC_OUT="$core"
cd "$out"
sdk="$root/tools/velc-cc"
flags=(-std=c11 -O2 -Wall -Wextra -Werror)
bash "$sdk" --velc-dynamic "${flags[@]}" -c "$here/fixture.c" -o pair.o
"$musl/bin/musl-gcc" -static -no-pie pair.o -o ref
bash "$sdk" -Wl,-Map=candidate.map pair.o -o static
bash "$sdk" --velc-dynamic pair.o -o owned
bash "$sdk" -static-pie pair.o -o pie
test -z "$(nm -u static)"
test -z "$(nm -u pie)"
grep -F 'libvelc.a(stdio.o)' candidate.map >/dev/null
readelf -lW owned | grep -F "Requesting program interpreter: $core/libc.so]" >/dev/null
for p in ref static owned pie;do timeout 10 env -i LC_ALL=C "./$p" >"$p.out";done
test "$(wc -l <ref.out)" = 7
for p in static owned pie;do cmp ref.out "$p.out";done
bash "$sdk" "${flags[@]}" -Wl,--wrap=write "$here/fault.c" -o fault
timeout 10 env -i LC_ALL=C ./fault
echo 'PASS native freopen(NULL): flags/cursor, pipe, stream lock, callback ownership and flush failure'
