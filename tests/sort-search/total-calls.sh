#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh";cd "$ROOT"
core=$(realpath "$1");m="$MUSL_PREFIX/lib";d=$(mktemp -d);trap 'rm -rf -- "$d"' EXIT
cc -std=c11 -O2 -Wall -Wextra -Werror -fno-builtin -fPIE -nostdinc -isystem abi/musl/include -c tests/sort-search/total-calls.c -o "$d/app.o"
ld -static -z noexecstack "$m/crt1.o" "$d/app.o" "$m/libc.a" -o "$d/reference"
ld -static -z noexecstack "$core/crt1.o" "$d/app.o" "$core/libvelc.a" -o "$d/native"
ld -pie -z noexecstack --dynamic-linker "$core/libc.so" "$core/Scrt1.o" "$d/app.o" -L"$core" -lc -o "$d/same"
test "$(readelf -dW "$d/same"|awk '$2=="(NEEDED)"{print $NF}')" = '[libc.so]'
"$d/reference" >"$d/r"
"$m/libc.so" "$d/same" >"$d/p"
"$d/native" bounds >"$d/n"
"$d/same" bounds >"$d/o"
for x in p n o;do cmp "$d/r" "$d/$x";done
grep -Fxq '640 ordered whole-record results and callback pointer observations' "$d/r"
echo 'PASS bounded total qsort callbacks over 640 guarded native applications per linkage'
