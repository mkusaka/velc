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
for f in high tags;do
 mkdir "$d/$f";cp crates/velc-mb/src/*.rs "$d/$f/"
 if [[ $f == high ]];then sed -i 's/Some((c as u32-0xd7c0)\*1024)/Some((c as u32-0xd7c0)*1023)/' "$d/$f/uchar.rs";src=uchar;else sed -i 's/if left==3 {0x030c0000} else if left==2 {0x03000000}/if left==3 {0x03000000} else if left==2 {0x03000000}/' "$d/$f/lib.rs";src=lib;fi
 if cmp -s "$d/$f/$src.rs" "crates/velc-mb/src/$src.rs";then exit 1;fi
 if verus --compile --crate-name velc_mb --crate-type lib --edition 2024 -Cpanic=abort --emit obj -o "$d/$f.o" "$d/$f/standalone.rs" >"$d/$f.log" 2>&1;then exit 1;fi
 test ! -e "$d/$f.o";grep -Fq 'postcondition not satisfied' "$d/$f.log"
done
echo "PASS uchar deliberate codec mutations: arithmetic and storage tags rejected without object"
