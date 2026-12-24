#!/usr/bin/env bash
# Compare the fixture with musl, static and as one PIE under both interpreters.
set -euo pipefail
cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../.."; source tools/env.sh
core=$(realpath "${1:-target/velc}")
d=$(mktemp -d); trap 'rm -rf -- "$d"' EXIT
cc="$MUSL_PREFIX/bin/musl-gcc"
"$cc" -std=c11 -O2 -Wall -Wextra -Werror -fno-builtin -fPIC -c tests/flush-zero/fixture.c -o "$d/o"
"$cc" -static -no-pie "$d/o" -o "$d/musl"
ld -static -z noexecstack "$core/crt1.o" "$d/o" "$core/libvelc.a" -o "$d/velc"
"$cc" -pie -Wl,--dynamic-linker,"$d/libc.so" "$d/o" -o "$d/pie"
timeout 20 "$d/musl" >"$d/want"
timeout 20 "$d/velc" | cmp - "$d/want"
for so in "$MUSL_SO" "$core/libc.so"; do
    ln -sfn "$so" "$d/libc.so"
    timeout 20 "$d/pie" | cmp - "$d/want"
done
test "$(wc -l <"$d/want")" = 39200
echo 'PASS flush-zero: results and flags near zero, with and without flushing'
