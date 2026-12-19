#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh"; cd "$ROOT"
core=$(realpath "$1"); m="$MUSL_PREFIX/lib";d=$(mktemp -d);trap 'rm -rf -- "$d"' EXIT
"$MUSL_PREFIX/bin/musl-gcc" -fPIC -O2 -Wall -Wextra -Werror -fno-builtin -c tests/sort/smoke.c -o "$d/sort.o"
ld -static -z noexecstack "$m/crt1.o" "$d/sort.o" "$m/libc.a" -o "$d/pinned"
ld -static -z noexecstack "$core/crt1.o" "$d/sort.o" "$core/libvelc.a" -o "$d/native"
ld -pie -z noexecstack --dynamic-linker "$core/libc.so" "$core/Scrt1.o" "$d/sort.o" -L"$core" -lc -o "$d/same"
test "$(readelf -dW "$d/same"|awk '$2=="(NEEDED)"{print $NF}')" = '[libc.so]'
"$d/pinned" >"$d/pinned.log";"$d/native" >"$d/native.log";"$d/same" >"$d/owned.log";"$m/libc.so" "$d/same" >"$d/pinned-pie.log"
for k in native owned pinned-pie;do cmp "$d/pinned.log" "$d/$k.log";done
grep -Fx 'qsort and bsearch: 1161905 sorted-record and queried-key checks' "$d/native.log"
echo 'PASS Floyd same-object native record, guard and key regression'
