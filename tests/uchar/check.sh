#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh";cd "$ROOT"
core=$(realpath "${1:-target/velc}");cc="$MUSL_PREFIX/bin/musl-gcc"
d=$(mktemp -d);trap 'rm -rf -- "$d"' EXIT
tools/velc-cc --velc-dynamic -std=c11 -O2 -Wall -Wextra -Werror -c tests/uchar/compare.c -o "$d/app.o"
"$cc" -static -no-pie "$d/app.o" -o "$d/musl"
ld -static -z noexecstack -Map="$d/map" "$core/crt1.o" "$d/app.o" "$core/libvelc.a" -o "$d/velc"
grep -Fq 'libvelc.a(mb.o)' "$d/map";test -z "$(nm -u "$d/velc")"
"$cc" -pie "-Wl,--dynamic-linker,$d/provider" "$d/app.o" -o "$d/pair"
test "$(readelf -dW "$d/pair"|sed -n 's/.*NEEDED.*\[\(.*\)\].*/\1/p')" = libc.so
for a in musl velc;do so="$MUSL_SO";if [[ $a = velc ]];then so="$core/libc.so";fi;ln -sfn "$(realpath "$so")" "$d/provider"
 for mode in static dynamic;do exe="$d/$a";if [[ $mode == dynamic ]];then exe="$d/pair";fi
  timeout 45 env -i LC_ALL=C "$exe" >"$d/$a.$mode";cmp "$d/musl.static" "$d/$a.$mode"
 done;done
grep -Fqx 'exact scalar/byte and restart-state records: 98de0ed39e0c8e03' "$d/musl.static"
echo "PASS uchar: 1112064 UTF-8 scalars/all splits, UTF-16/32 state/errno and 65536 byte pairs; static and same PIE matched musl"
