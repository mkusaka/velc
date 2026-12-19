#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh"; cd "$ROOT"
core=$(realpath "${1:-target/velc}")
t=$(mktemp -d); trap 'rm -rf -- "$t"' EXIT
"$MUSL_PREFIX/bin/musl-gcc" -std=c11 -O2 -Wall -Wextra -Werror -fPIC \
    -c tests/cancel-tcb/fixture.c -o "$t/common.o"
ld -static -z noexecstack "$core/crt1.o" "$t/common.o" "$core/libvelc.a" -o "$t/static"
"$MUSL_PREFIX/bin/musl-gcc" -pie "-Wl,--dynamic-linker,$core/libc.so" "$t/common.o" -o "$t/owned-pie"
ld -pie --no-dynamic-linker -z now -z relro -z text -z noexecstack \
    "$core/rcrt1.o" "$t/common.o" "$core/libvelc.a" -o "$t/static-pie"
test -z "$(nm -u "$t/static")" && test -z "$(nm -u "$t/static-pie")"
! readelf -lW "$t/static-pie"|grep -q INTERP
! readelf -dW "$t/static-pie"|grep -q NEEDED
! readelf -lW "$t/static"|grep -Eq 'INTERP|DYNAMIC'
test "$(readelf -dW "$t/owned-pie"|grep -c '(NEEDED).*\[libc.so\]')" = 1
readelf -lW "$t/owned-pie"|grep -F "[Requesting program interpreter: $core/libc.so]" >/dev/null
for name in pthread_cancel pthread_setcanceltype; do
    for f in "$core/libvelc.a" "$core/libc.so"; do
        if nm -g --defined-only "$f"|awk -v n="$name" '$NF==n{k++}END{exit !k}'; then
            echo "unexpected public cancellation implementation: $name" >&2; exit 1
        fi
    done
done
env -i LC_ALL=C "$t/static" >"$t/static.out"
env -i LC_ALL=C "$t/owned-pie" >"$t/pie.out"
env -i LC_ALL=C "$t/static-pie" >"$t/static-pie.out"
cmp "$t/static.out" "$t/pie.out"
cmp "$t/static.out" "$t/static-pie.out"
cat "$t/static.out"
sha256sum "$t/common.o"
