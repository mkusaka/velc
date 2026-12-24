#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh"; cd "$ROOT"
core=$(realpath "$1"); m="$MUSL_PREFIX/lib"
d=$(mktemp -d); trap 'rm -rf -- "$d"' EXIT
for flags in '' -D_POSIX_C_SOURCE=200809L -D_GNU_SOURCE; do
    for includes in abi/musl/include "$MUSL_PREFIX/include"; do
        c++ -nostdinc -isystem "$includes" -std=c++17 -Wall -Wextra -Werror ${flags:+$flags} \
            -fsyntax-only tests/s92r-timex/sdk.cc
    done
done
cc -nostdinc -isystem abi/musl/include -std=c11 -fPIE -O2 -Wall -Wextra -Werror -c tests/s92r-timex/fixture.c -o "$d/app.o"
ld -static -z noexecstack "$m/crt1.o" "$d/app.o" "$m/libc.a" -o "$d/ref"
ld -static -z noexecstack "$core/crt1.o" "$d/app.o" "$core/libvelc.a" -o "$d/native"
ld -pie -z noexecstack --dynamic-linker "$core/libc.so" "$core/Scrt1.o" "$d/app.o" -L"$core" -lc -o "$d/pie"
[[ $(readelf -dW "$d/pie" | awk '$2=="(NEEDED)"{print $NF}') = '[libc.so]' ]]
for arm in ref native pie pinpie; do
    if [[ $arm == pinpie ]]; then
        timeout 5s "$m/libc.so" "$d/pie" >"$d/$arm.out" 2>"$d/$arm.err"
    else
        timeout 5s "$d/$arm" >"$d/$arm.out" 2>"$d/$arm.err"
    fi
    test ! -s "$d/$arm.err"
    cmp "$d/ref.out" "$d/$arm.out"
done
cat "$d/ref.out"
