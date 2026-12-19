#!/usr/bin/env bash
set -euo pipefail
here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd); source "$here/../../tools/env.sh"
core=$(realpath "${1:-$ROOT/target/velc}");m="$MUSL_PREFIX/lib";t=$(mktemp -d);trap 'rm -rf -- "$t"' EXIT
cc -std=c11 -O2 -Wall -Wextra -Werror -nostdinc -isystem "$ROOT/abi/musl/include" -fno-builtin -fPIE -c "$here/matrix.c" -o "$t/input.o"
ld -static -z noexecstack "$m/crt1.o" "$t/input.o" "$m/libc.a" -o "$t/musl"
ld -static -z noexecstack "$core/crt1.o" "$t/input.o" "$core/libvelc.a" -o "$t/velc"
"$MUSL_PREFIX/bin/musl-gcc" -pie "-Wl,--dynamic-linker,$core/libc.so" "$t/input.o" -o "$t/pie";test "$(readelf -dW "$t/pie"|grep -c '(NEEDED).*\[libc.so\]')" = 1
"$t/musl" >"$t/r"; "$t/velc" >"$t/a"; "$t/pie" >"$t/b"; "$m/libc.so" "$t/pie" >"$t/c"
for arm in a b c;do cmp "$t/r" "$t/$arm";done
grep -Fx 'PASS six checked address adapters: 54966 native byte/wide rows; caller-owned path and environment' "$t/r"
