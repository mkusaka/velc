#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh";cd "$ROOT"
core=$(realpath "${1:-target/velc}");cc="$MUSL_PREFIX/bin/musl-gcc"
d=$(mktemp -d);trap 'rm -rf -- "$d"' EXIT
tools/velc-cc --velc-dynamic -std=c11 -O2 -Wall -Wextra -Werror -c tests/alloc-surge/fixture.c -o "$d/app.o"
"$cc" -static -no-pie "$d/app.o" -o "$d/musl"
ld -static -z noexecstack -Map="$d/map" "$core/crt1.o" "$d/app.o" "$core/libvelc.a" -o "$d/velc"
grep -Fq 'libvelc.a(allocator.o)' "$d/map";test -z "$(nm -u "$d/velc")"
"$cc" -pie "-Wl,--dynamic-linker,$d/provider" "$d/app.o" -o "$d/pair"
test "$(readelf -dW "$d/pair"|sed -n 's/.*NEEDED.*\[\(.*\)\].*/\1/p')" = libc.so
for a in musl velc;do for m in static dynamic;do
 exe="$d/$a";if [[ $m = dynamic ]];then so="$MUSL_SO";[[ $a = musl ]]||so="$core/libc.so";ln -sfn "$(realpath "$so")" "$d/provider";exe="$d/pair";fi
 timeout 60 env -i LC_ALL=C "$exe" >"$d/$a.$m" 2>"$d/$a.$m.err";test ! -s "$d/$a.$m.err";cmp "$d/musl.static" "$d/$a.$m"
done;done
grep -Fxq '320020 live small allocations under 128 MiB, payload and fork snapshot retained' "$d/musl.static"
echo 'PASS small allocation surge: 320020 simultaneous objects, 128 MiB cap, full payload and ordinary fork, static and same PIE'
