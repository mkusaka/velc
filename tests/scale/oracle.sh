#!/usr/bin/env bash
set -euo pipefail
hashes=$(realpath "$1")
work=$(realpath -m "$2"); mkdir -p "$work"
core=$(realpath "$3")
ref=$(realpath "$4")
src=$(realpath "$5")
test "$(git -C "$src" rev-parse HEAD)" = 18e28496adee3d84fefdda6efcb9c5b8996a2398
(cd "$src"; sha256sum -c "$hashes") >"$work/source-check"
cc="$ref/bin/musl-gcc"
"$cc" -O2 -fno-builtin -fPIC -I"$src/src/common" -c "$src/src/common/mtest.c" -o "$work/mtest.o"
for fn in atan atan2; do
    "$cc" -O2 -fno-builtin -fPIC -I"$src/src/common" -c "$src/src/math/$fn.c" -o "$work/$fn.o"
    "$cc" -static -no-pie -o "$work/$fn-musl" "$work/$fn.o" "$work/mtest.o" -lm
    ld -static -z noexecstack -Map="$work/$fn.map" -o "$work/$fn-velc" "$core/crt1.o" "$work/$fn.o" "$work/mtest.o" "$core/libvelc.a"
    grep -Fq "$core/libvelc.a(velc_c-scalbn" "$work/$fn.map"
    grep -Fq "$core/libvelc.a(velc_c-$fn.o)" "$work/$fn.map"
    test -z "$(nm -u "$work/$fn-velc")"
    chosen="$work/chosen"
    "$cc" -pie "-Wl,--dynamic-linker,$chosen" -o "$work/$fn-pie" "$work/$fn.o" "$work/mtest.o" -lm
    readelf -lW "$work/$fn-pie" | grep -Fq "Requesting program interpreter: $chosen"
    for impl in musl velc;do
        provider="$ref/lib/libc.so"; if [[ $impl == velc ]];then provider="$core/libc.so";fi
        ln -sf "$provider" "$chosen"
        timeout 15 env -i "$work/$fn-$impl" >"$work/$fn-$impl-static.log" 2>&1
        timeout 15 env -i "$work/$fn-pie" >"$work/$fn-$impl-native.log" 2>&1
        test ! -s "$work/$fn-$impl-static.log"
        test ! -s "$work/$fn-$impl-native.log"
    done
done
echo 'PASS native atan oracle: both unmodified pinned libc-test drivers, static and owned interpreter'
