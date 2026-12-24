#!/bin/bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh";cd "$ROOT";out=$(realpath "${1:-target/velc}")
d=$(mktemp -d);trap 'rm -rf -- "$d"' EXIT
cc="$MUSL_PREFIX/bin/musl-gcc";VELC_OUT="$out" bash tools/velc-cc --velc-dynamic -std=c11 -O2 -Wall -Wextra -Werror -c tests/realloc-pages/fixture.c -o "$d/app.o"
"$cc" -static -no-pie "$d/app.o" -o "$d/musl"
ld -static -z noexecstack -Map="$d/m" "$out/crt1.o" "$d/app.o" "$out/libvelc.a" -o "$d/velc";grep -Fq 'libvelc.a(allocator.o)' "$d/m"
"$cc" -pie "-Wl,--dynamic-linker,$d/owner" "$d/app.o" -o "$d/pie"
test "$(readelf -dW "$d/pie"|sed -n 's/.*NEEDED.*\[\(.*\)\].*/\1/p')" = libc.so
for a in musl velc;do so="$MUSL_SO";[[ $a == musl ]]||so="$out/libc.so";ln -sfn "$(realpath "$so")" "$d/owner";for f in "$a" pie;do
 timeout -k 1 12 "$d/$f" >"$d/$a-$f.data";cmp "$d/musl-musl.data" "$d/$a-$f.data"
 if [[ $a == velc ]];then timeout -k 1 10 "$d/$f" controlled;fi
 done;done
echo 'PASS page-backed realloc: common native prefix/allocation tests and forced move, denied remap fallback, double failure preserving allocation'
