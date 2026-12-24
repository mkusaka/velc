#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh"; cd "$ROOT"
core=$(realpath "${1:-target/velc}")
tmp=$(mktemp -d); trap 'rm -rf -- "$tmp"' EXIT
cc="$MUSL_PREFIX/bin/musl-gcc"
"$cc" -std=c11 -fPIC -O2 -Wall -Wextra -Werror -c tests/regex-bytes/fixture.c -o "$tmp/shared.o"
ld -static -z noexecstack "$MUSL_PREFIX/lib/crt1.o" "$tmp/shared.o" "$MUSL_PREFIX/lib/libc.a" -o "$tmp/musl"
ld -static -z noexecstack "$core/crt1.o" "$tmp/shared.o" "$core/libvelc.a" -o "$tmp/velc"
"$cc" -pie "-Wl,--dynamic-linker,$core/libc.so" "$tmp/shared.o" -o "$tmp/owned"
for arm in musl velc; do
    test -z "$(nm -u "$tmp/$arm")"
    if readelf -lW "$tmp/$arm" | grep -Eq 'INTERP|DYNAMIC'; then exit 1; fi
done
readelf -lW "$tmp/owned" | grep -F "[Requesting program interpreter: $core/libc.so]" >/dev/null
test "$(readelf -dW "$tmp/owned" | grep -c '(NEEDED).*\[libc.so\]')" = 1
for arm in musl velc owned; do
    timeout --kill-after=1s 8s env -i LC_ALL=C "$tmp/$arm" >"$tmp/$arm.out"
    cmp "$tmp/musl.out" "$tmp/$arm.out"
done
cat "$tmp/velc.out"
sha256sum "$tmp/shared.o"
