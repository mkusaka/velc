#!/usr/bin/env bash
set -euo pipefail
here=$(cd -- "$(dirname "$0")" && pwd)
source "$here/../../tools/env.sh"
core=$(realpath "${1:-$ROOT/target/velc}")
t=$(mktemp -d); trap 'rm -rf -- "$t"' EXIT
m="$MUSL_PREFIX/lib"
"$MUSL_PREFIX/bin/musl-gcc" -O2 -fno-builtin -std=c11 -fPIE -Wall -Wextra -Werror -c "$here/fixture.c" -o "$t/fixture.o"
ld -static -z noexecstack "$m/crt1.o" "$t/fixture.o" "$m/libc.a" -o "$t/ref"
ld -static -z noexecstack "$core/crt1.o" "$t/fixture.o" "$core/libvelc.a" -o "$t/native"
"$MUSL_PREFIX/bin/musl-gcc" -pie "-Wl,--dynamic-linker,$core/libc.so" "$t/fixture.o" -o "$t/owned"
for arm in ref native; do
    test -z "$(nm -u "$t/$arm")"
    if readelf -lW "$t/$arm" | grep -Eq 'INTERP|DYNAMIC'; then exit 1; fi
done
readelf -lW "$t/owned" | grep -F "[Requesting program interpreter: $core/libc.so]" >/dev/null
test "$(readelf -dW "$t/owned" | grep -c '(NEEDED).*\[libc.so\]')" = 1
for arm in ref native owned; do
    timeout --kill-after=1s 8s env -i LC_ALL=C "$t/$arm" >"$t/$arm.out"
    cmp "$t/ref.out" "$t/$arm.out"
done
cat "$t/native.out"
