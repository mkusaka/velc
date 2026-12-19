#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh"; cd "$ROOT"
core=$(realpath "${1:-target/velc}")
t=$(mktemp -d); trap 'rm -rf -- "$t"' EXIT
"$MUSL_PREFIX/bin/musl-gcc" -std=c11 -O2 -Wall -Wextra -Werror -fPIC \
    -c tests/cancel-lease/fixture.c -o "$t/common.o"
ld -static -z noexecstack "$core/crt1.o" "$t/common.o" "$core/libvelc.a" -o "$t/static"
ld -pie --no-dynamic-linker -z now -z relro -z text -z noexecstack \
    "$core/rcrt1.o" "$t/common.o" "$core/libvelc.a" -o "$t/static-pie"
for file in static static-pie; do
    test -z "$(nm -u "$t/$file")"
    if readelf -lW "$t/$file" | grep -q INTERP; then exit 1; fi
    if readelf -dW "$t/$file" | grep -q NEEDED; then exit 1; fi
    timeout --kill-after=1s 8s env -i LC_ALL=C "$t/$file" >"$t/$file.out"
done
cmp "$t/static.out" "$t/static-pie.out"
for name in __velc_cancel_lease_self __velc_cancel_request_ticket __velc_cancel_lease_fork_child \
    pthread_cancel pthread_setcanceltype; do
    if nm -D "$core/libc.so" | awk -v n="$name" '$NF==n{k++}END{exit !k}'; then exit 1; fi
done
cat "$t/static.out"
sha256sum "$t/common.o"
